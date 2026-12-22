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
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Choose a file</DialogTitle>
            <DialogDescription>Several files match this link.</DialogDescription>
          </DialogHeader>
          <div class="max-h-80 overflow-y-auto space-y-1">
            <Button
              v-for="match in choices"
              :key="match.path"
              variant="outline"
              class="h-auto w-full justify-start whitespace-normal break-all text-left"
              @click="fileEditor.links.choose(match)"
              >{{ match.path }}</Button
            >
          </div>
        </DialogContent>
      </Dialog>
      <EditorCommands :editor="fileEditor.markdownEditor" class="mt-2 sticky top-11" />
      <div ref="editorWrapper" class="markdown-editor mt-3 min-h-64"></div>
    </div>
  </div>
</template>

<script lang="ts" setup>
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

const schema = computed(() => fileEditor.fileQ.data.value?.record.schema);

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
