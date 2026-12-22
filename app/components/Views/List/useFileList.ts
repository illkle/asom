import { c_get_files_by_path } from '~/api/tauriActions';
import type { IOpened } from '~/composables/stores/useTabsStoreV2';
import { useListenToEvent } from '~/composables/useListenToEvent';
import { useThrottledEvents } from '~/composables/useTrottledEvents';
import type {
  FileEventDataExisting,
  FileEventDataRemoved,
  FolderEventData,
  FolderEventDataExisting,
  RecordListGetResult,
  SchemaLocation,
} from '~/types';

import { useRootPathInjectSafe } from '~/composables/data/providers';
import { KEY_DEPENDENT_ON_ROOT } from '~/composables/data/queries';
import { isWithinPath } from '~/utils/libraryPath';

export const useFilesListV2 = ({ opened }: { opened: IOpened }) => {
  const root = useRootPathInjectSafe().value;
  const key = [...KEY_DEPENDENT_ON_ROOT(root), 'files', opened._type, opened._path];
  const files = useQuery({
    key,
    query: async () => {
      const res = await c_get_files_by_path(opened._path);
      return res;
    },
    refetchOnMount: true,
    refetchOnWindowFocus: true,
    refetchOnReconnect: true,
  });

  const qc = useQueryCache();

  //
  // Update event handling
  //

  const invalidateFiles = () => {
    qc.invalidateQueries({
      key,
    });
  };

  const processEvents = (e: FileListEvent[]) => {
    const paths = new Set<string>();

    for (const event of e) {
      if (paths.has(event.data.path)) {
        console.warn('useFileList: duplicate path event', event.data.path);
        // Events can be out of order, so we just invalidate everything on duplicate paths. This should happen rarely.
        invalidateFiles();
        return;
      }
      paths.add(event.data.path);
    }

    const existingData = qc.getQueryData<RecordListGetResult>(key);

    if (!existingData) {
      invalidateFiles();
      console.warn('useFileList: trying to process events without existing data');
      return;
    }

    // Atomic replacements can arrive as either add or update.
    const records = new Map(existingData.records.map((record) => [record.path, record]));
    for (const event of e) {
      if (event.event === 'remove') records.delete(event.data.path);
      else records.set(event.data.path, event.data.record);
    }
    qc.setQueryData(key, { ...existingData, records: Array.from(records.values()) });
  };

  const { onEvent, processQueue } = useThrottledEvents(
    processEvents,
    () => invalidateFiles(),
    250,
    15,
  );

  useListenToEvent(
    'FileAdd',
    (v) => onEvent({ event: 'add', data: v.c }),
    (e) =>
      isExistingEventRelevant({
        currentPath: opened._path,
        currentSchema: files.data.value?.schema.location,
        event: e.c,
      }),
  );
  useListenToEvent(
    'FileUpdate',
    (v) => onEvent({ event: 'update', data: v.c }),
    (e) =>
      isExistingEventRelevant({
        currentPath: opened._path,
        currentSchema: files.data.value?.schema.location,
        event: e.c,
      }),
  );
  useListenToEvent(
    'FileRemove',
    (v) => onEvent({ event: 'remove', data: v.c }),
    (e) =>
      isExistingEventRelevant({
        currentPath: opened._path,
        currentSchema: files.data.value?.schema.location,
        event: e.c,
      }),
  );

  // For folder events we just reload everything because it can modify a lot of sub-files\sub-dirs
  useListenToEvent(
    'FolderAdd',
    () => processQueue(true),
    (e) =>
      isExistingEventRelevant({
        currentPath: opened._path,
        currentSchema: files.data.value?.schema.location,
        event: e.c,
      }),
  );
  useListenToEvent(
    'FolderRemove',
    () => processQueue(true),
    (e) =>
      isExistingEventRelevant({
        currentPath: opened._path,
        currentSchema: files.data.value?.schema.location,
        event: e.c,
      }),
  );

  return { files };
};

const isExistingEventRelevant = async ({
  currentPath,
  currentSchema,
  event,
}: {
  currentPath: string;
  currentSchema?: SchemaLocation;
  event: FolderEventData | FileEventDataExisting | FolderEventDataExisting;
}) => {
  return Boolean(
    currentSchema &&
    event.schema?.schema_path === currentSchema.schema_path &&
    isWithinPath(event.path, currentPath),
  );
};

type FileListEvent =
  | {
      event: 'add';
      data: FileEventDataExisting;
    }
  | {
      event: 'update';
      data: FileEventDataExisting;
    }
  | {
      event: 'remove';
      data: FileEventDataRemoved;
    };
