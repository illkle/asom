<template>
  <div
    ref="scrollElement"
    class="h-full flex flex-col w-full pb-4 bg-background overflow-y-auto scrollbarMod gutter-stable px-4"
  >
    <LoaderForPage v-if="fileEditor.somethingPending.value" />
    <div v-else class="max-w-3xl mx-auto w-full">
      <FileControls
        v-if="fileEditor.editableProxy.value"
        :opened="opened"
        :file-editor="fileEditor"
      />

      <div
        v-if="fileEditor.saveError.value"
        role="alert"
        class="sticky top-12 z-10 flex flex-wrap items-center gap-2 rounded-md border bg-background p-3 text-sm"
      >
        <span class="grow">{{
          fileEditor.conflict.value
            ? 'File changed on disk. Your edits are unsaved.'
            : 'Unsaved edits. Autosave paused.'
        }}</span>
        <Button
          size="sm"
          variant="outline"
          :disabled="fileEditor.copying.value"
          @click="fileEditor.performUpdate({ forced: fileEditor.conflict.value })"
        >
          {{ fileEditor.conflict.value ? 'Overwrite' : 'Retry' }}
        </Button>
        <Button size="sm" :disabled="fileEditor.copying.value" @click="fileEditor.saveCopy"
          >Save a copy</Button
        >
      </div>
      <LayoutWarning
        v-if="fileEditor.editableProxy.value"
        :file-editor="fileEditor"
        @open-edit-mode="openEditMode"
      />

      <MetaEditor
        v-if="fileEditor.editableProxy.value && schema && fileEditor.viewLayoutQ.data.value"
        v-model:opened-file="fileEditor.editableProxy.value.record.record"
        :view-layout="fileEditor.viewLayoutQ.data.value"
        :hide-labels="fileEditor.viewSettingsQ.data.value?.labelsHidden"
        :schema="schema.schema"
        @open-edit-mode="openEditMode"
        class="py-2"
      />

      <Dialog :open="!!choices.length" @update:open="!$event && fileEditor.links.dismiss()">
        <DialogContent class="gap-3 p-3 sm:max-w-md">
          <DialogHeader class="gap-1 px-3 pt-2 pr-7">
            <DialogTitle class="break-all leading-snug">{{ choiceName }}</DialogTitle>
            <DialogDescription>Choose which file to open.</DialogDescription>
          </DialogHeader>
          <div class="max-h-80 overflow-y-auto">
            <button
              type="button"
              v-for="{ match, folder, relative } in choiceRows"
              :key="match.path"
              :title="match.path"
              :aria-label="match.path"
              class="group flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left text-sm hover:bg-accent focus-visible:bg-accent focus-visible:outline-none focus-visible:ring-inset focus-visible:ring-2 focus-visible:ring-ring"
              @click="fileEditor.links.choose(match)"
            >
              <Folder class="size-5 shrink-0 text-foreground" />
              <span class="min-w-0 flex-1">
                <span class="block truncate font-medium">{{ folder }}</span>
                <span class="block break-all text-[13px] text-muted-foreground">{{
                  relative
                }}</span>
              </span>
              <ChevronRight
                class="size-4 shrink-0 text-muted-foreground group-focus-visible:text-foreground"
              />
            </button>
          </div>
        </DialogContent>
      </Dialog>
      <EditorCommands :editor="fileEditor.markdownEditor" class="mt-2 sticky top-11" />
      <div ref="editorWrapper" class="markdown-editor mt-3 min-h-64"></div>
    </div>
  </div>
</template>

<script lang="ts" setup>
import { ChevronRight, Folder } from '@lucide/vue';
import { findReference, parseReference } from 'pickaxe-md/internal';
import type { PropType } from 'vue';
import { toast } from 'vue-sonner';

import { path } from '@tauri-apps/api';
import { computedAsync } from '@vueuse/core';
import LoaderForPage from '~/components/Modules/LoaderForPage.vue';
import EditorCommands from '~/components/Views/Editor/EditorCommands.vue';
import { useFileEditorV2 } from '~/composables/data/useFileEditor';
import {
  useScrollRestorationOnMount,
  useScrollWatcher,
  useTabsStoreV2,
  useUpdateCurrentTabTitleFrom,
  type IOpened,
} from '~/composables/stores/useTabsStoreV2';
import FileControls from './FileControls.vue';
import LayoutWarning from './LayoutWarning.vue';
import MetaEditor from './Meta/MetaEditor.vue';

const props = defineProps({
  opened: {
    type: Object as PropType<IOpened>,
    required: true,
  },
});

const title = computedAsync(async () => {
  return await path.basename(props.opened._path, '.md');
});

useUpdateCurrentTabTitleFrom({
  target: title,
});

const editorWrapper = useTemplateRef('editorWrapper');

const fileEditor = useFileEditorV2(props.opened, editorWrapper);

const { choices } = fileEditor.links;
const choiceName = computed(() => choices.value[0]?.path.split(/[/\\]/).pop());
// Keep one shared parent for context. The full path remains available on hover.
const choiceRows = computed(() => {
  const paths = choices.value.map((match) => match.path.split(/[/\\]/));
  const first = paths[0];
  if (!first) return [];
  let common = 0;
  while (common < first.length - 1 && paths.every((parts) => parts[common] === first[common]))
    common++;
  return choices.value.map((match, index) => {
    const parts = paths[index]!;
    return {
      match,
      folder: parts.at(-2) || '/',
      relative: parts.slice(Math.max(0, common - 1)).join('/'),
    };
  });
});

watch(fileEditor.markdownEditor.view, (view) => {
  const fragment = props.opened.details.linkFragment;
  if (!view || !fragment) return;
  delete props.opened.details.linkFragment;
  const anchor = findReference(view.state, parseReference(fragment));
  if (anchor == null) {
    toast.error('Heading or block not found.');
    return;
  }
  requestAnimationFrame(() => {
    if (fileEditor.markdownEditor.view.value !== view) return;
    view.dispatch({ selection: { anchor }, scrollIntoView: true });
    view.focus();
  });
});

const schema = computed(() => fileEditor.editableProxy.value?.record.schema);

const scrollElement = useTemplateRef('scrollElement');
useScrollWatcher(scrollElement);
useScrollRestorationOnMount(
  scrollElement,
  computed(() => !!fileEditor.markdownEditor.view.value),
);

const ts = useTabsStoreV2();

const openEditMode = () => {
  if (!schema.value?.location.schema_owner_folder) return;
  ts.openNewThingFast(
    { _type: 'settings/layout', _path: schema.value.location.schema_owner_folder },
    'last',
  );
};
</script>

<style>
.customTopGrid {
  grid-template-columns: minmax(min-content, max-content) 3fr 1fr;
}
</style>
