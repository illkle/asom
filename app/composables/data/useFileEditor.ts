import type { UseQueryReturn } from '@pinia/colada';
import { cloneDeep, isEqual, throttle } from 'lodash-es';
import type { ShallowRef } from 'vue';
import { handleMaybeOurError, isOurError } from '~/components/Core/Errors/errors';
import type { IPCReadFileByPathResult } from '~~/src-tauri/bindings/IPCReadFileByPathResult';
import { KEY_DEPENDENT_ON_ROOT } from './queries';

import { c_read_file_by_path, c_rename_file, c_save_file } from '~/api/tauriActions';
import { useRootPathInjectSafe } from '~/composables/data/providers';
import { useTabsStoreV2, type IOpened } from '~/composables/stores/useTabsStoreV2';
import { useMarkdownEditor } from '~/composables/useMarkdownEditor';
import { useFileLinks } from './fileLinks';

// Keep failed drafts available when navigating away and reopening the same note.
const drafts = new Map<string, IPCReadFileByPathResult>();

export const useSyncedValue = <T, UpdaterConfig>({
  remoteValue,
  getTimestamp,
  setTimestamp,
  getKey,
  updater,
  changesTracker,
  onExternalUpdate,
  schemaChanged,
}: {
  remoteValue: UseQueryReturn<T, Error, T | undefined>;
  getKey: (v: T) => string;
  getTimestamp: (v: T | undefined) => Date;
  setTimestamp: (v: T, ts: Date) => void;
  updater: (v: T, args?: UpdaterConfig) => Promise<Date>;
  onExternalUpdate: (v: T) => void;
  schemaChanged?: (current: T, remote: T) => boolean;
  changesTracker: Ref<number>;
}) => {
  const editableProxy = ref<T | null>(null);
  const lastSyncedTimestamp = ref<Date | null>(null);

  const saveError = shallowRef<unknown>();
  let active: Promise<boolean> | undefined;
  watch(
    () => {
      const value = editableProxy.value;
      return value ? { value, key: getKey(value), modified: getTimestamp(value).getTime() } : null;
    },
    (current, previous) => {
      if (
        !current ||
        !previous ||
        current.value !== previous.value ||
        current.key !== previous.key ||
        current.modified !== previous.modified
      )
        return;
      changesTracker.value++;
    },
    { deep: true, flush: 'sync' },
  );

  const load = (remote: T) => {
    editableProxy.value = cloneDeep(remote);
    lastSyncedTimestamp.value = getTimestamp(remote);
    onExternalUpdate(remote);
  };

  watch(
    remoteValue.data,
    (remote) => {
      // Never rebase local edits silently. Rust checks the last confirmed revision on save.
      if (!remote || changesTracker.value > 0) return;
      const timestamp = getTimestamp(remote);
      if (
        !lastSyncedTimestamp.value ||
        timestamp > lastSyncedTimestamp.value ||
        (timestamp.getTime() === lastSyncedTimestamp.value.getTime() &&
          editableProxy.value &&
          schemaChanged?.(editableProxy.value, remote))
      ) {
        load(remote);
      }
    },
    { immediate: true },
  );

  const save = async (args?: UpdaterConfig) => {
    try {
      while (changesTracker.value > 0 && editableProxy.value) {
        const snapshot = cloneDeep(editableProxy.value);
        if (lastSyncedTimestamp.value) setTimestamp(snapshot, lastSyncedTimestamp.value);
        const pending = changesTracker.value;
        lastSyncedTimestamp.value = await updater(snapshot, args);
        args = undefined; // Only the explicitly confirmed write may override a conflict.
        changesTracker.value -= pending;
      }
      saveError.value = undefined;
      return true;
    } catch (e) {
      saveError.value = e;
      return false;
    }
  };

  const performUpdate = (args?: UpdaterConfig) => {
    active ??= save(args).finally(() => {
      active = undefined;
    });
    return active;
  };

  return { editableProxy, performUpdate, lastSyncedTimestamp, saveError, load };
};

export const useFileEditorV2 = (
  opened: IOpened,
  editorTemplateRef: Readonly<ShallowRef<HTMLDivElement | null>>,
) => {
  const root = useRootPathInjectSafe().value;
  const path = opened._path;
  const key = [...KEY_DEPENDENT_ON_ROOT(root), 'files', opened._type, path];
  const draftKey = JSON.stringify(key);
  const fileQ = useQuery({
    key,
    query: async () => {
      const res = await c_read_file_by_path(path);
      return res;
    },
  });

  for (const event of ['FileAdd', 'FileUpdate'] as const) {
    useListenToEvent(event, async (v) => {
      if (v.c.path === path) await fileQ.refetch();
    });
  }

  const schemaPath = computed(
    () => fileQ.data.value?.record.schema.location.schema_owner_folder ?? '',
  );

  const {
    q: viewSettingsQ,
    m: viewSettingsM,
    partialUpdater: viewSettingsUpdaterPartial,
  } = useViewSettings(schemaPath);

  const {
    q: viewLayoutQ,
    m: viewLayoutM,
    partialUpdater: updateViewLayoutPartial,
  } = useViewLayout(schemaPath);

  const changesTracker = ref(0);

  const ts = useTabsStoreV2();
  const links = useFileLinks(root, path, (file, fragment) => {
    ts.openNewTab({
      _type: 'file',
      _path: file,
      scrollPositionX: 0,
      scrollPositionY: 0,
      details: fragment ? { linkFragment: fragment } : {},
    });
  });
  const markdownEditor = useMarkdownEditor(
    editorTemplateRef,
    () => {
      changesTracker.value++;
    },
    links.features(),
  );

  const { editableProxy, performUpdate, lastSyncedTimestamp, saveError, load } = useSyncedValue({
    changesTracker,
    remoteValue: fileQ,
    getTimestamp: (v) => new Date(v?.record.record.modified ?? 0),
    setTimestamp: (v, ts) => {
      v.record.record.modified = ts.getTime();
    },
    onExternalUpdate: (v) => {
      markdownEditor.load(v?.record.record.markdown ?? '');
    },
    schemaChanged: (current, remote) => !isEqual(current.record.schema, remote.record.schema),
    getKey: (v) => v.record.record.path ?? '',
    updater: async (v, args?: { forced?: boolean }) => {
      if (!v) throw new Error('No value to save');

      const data = v.record;
      data.record.markdown = markdownEditor.read() ?? data.record.markdown;
      const res = await c_save_file({ root, record: data.record, forced: args?.forced });
      return new Date(Number(res.modified));
    },
  });

  const draft = drafts.get(draftKey);
  if (draft) {
    load(draft);
    changesTracker.value = 1;
    saveError.value = new Error('Unsaved draft');
  }
  const conflict = computed(
    () => isOurError(saveError.value) && saveError.value.actionCode === 'FileSaveRetryForced',
  );
  const snapshot = () => {
    const value = cloneDeep(editableProxy.value!);
    value.record.record.markdown = markdownEditor.read() ?? value.record.record.markdown;
    value.record.record.modified = lastSyncedTimestamp.value!.getTime();
    return value;
  };
  const copying = ref(false);
  const saveCopy = async () => {
    if (copying.value) return;
    copying.value = true;
    const pending = changesTracker.value;
    const record = snapshot().record.record;
    try {
      const result = await c_save_file({ root, record, createNew: true });
      if (changesTracker.value === pending) {
        changesTracker.value = 0;
        saveError.value = undefined;
        drafts.delete(draftKey);
        ts.openNewThingFast({ _type: 'file', _path: result.path }, 'here');
      }
    } catch {
      /* The IPC wrapper displays the error. */
    } finally {
      copying.value = false;
    }
  };

  const throttledUpdate = throttle(() => {
    if (!saveError.value) void performUpdate();
  }, 2000);

  watch(changesTracker, (v) => {
    if (v > 0) throttledUpdate();
    else drafts.delete(draftKey);
  });

  onBeforeUnmount(async () => {
    throttledUpdate.cancel();
    if (!changesTracker.value) return;
    const draft = snapshot();
    drafts.set(draftKey, draft);
    if (!saveError.value && (await performUpdate()) && drafts.get(draftKey) === draft) {
      drafts.delete(draftKey);
    }
  });

  const renaming = ref(false);
  const onRename = async (newName: string) => {
    if (renaming.value || saveError.value) return false;
    renaming.value = true;
    ts._markPathAsIgnoredForDeletion(path);
    try {
      throttledUpdate.cancel();
      if (!(await performUpdate())) return false;
      const newPath = await c_rename_file(root, path, newName);
      ts._handlePathRename(path, newPath);
      return true;
    } catch (e) {
      handleMaybeOurError({ e });
      return false;
    } finally {
      ts._unmarkPathAsIgnoredForDeletion(path);
      renaming.value = false;
    }
  };

  const somethingPending = computed(() => {
    return fileQ.isPending.value || viewLayoutQ.isPending.value || viewSettingsQ.isPending.value;
  });

  return {
    fileQ,
    editableProxy,
    performUpdate,
    viewSettingsQ,
    viewSettingsM,
    viewSettingsUpdaterPartial,
    viewLayoutQ,
    viewLayoutM,
    updateViewLayoutPartial,
    changesTracker,
    lastSyncedTimestamp,
    onRename,
    renaming,
    saveError,
    conflict,
    saveCopy,
    copying,
    somethingPending,
    markdownEditor,
    links,
  };
};
