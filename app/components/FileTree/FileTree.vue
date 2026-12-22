<template>
  <TreeRoot
    :model-value="openedItem"
    v-if="!query.isPending.value"
    v-slot="{ flattenItems }"
    :items="foldersAsTree ?? []"
    :default-expanded="allFolderIds"
    :multiple="false"
    :get-key="(opt) => opt.rawPath"
    class="flex flex-col gap-0.5"
  >
    <template v-for="item in flattenItems" :key="item._id">
      <FolderNodeSidebar :item="item" />
    </template>
  </TreeRoot>
</template>

<script lang="ts" setup>
import { TreeRoot } from 'reka-ui';
import { useTabsStoreV2 } from '~/composables/stores/useTabsStoreV2';
import FolderNodeSidebar from './FolderNodeSidebar.vue';
import type { FolderNode } from './filePathsToTree';

const props = defineProps<{
  schemaPath: string;
  schemaName: string;
}>();

const selectedFolder = ref<FolderNode | undefined>(undefined);

const s = useTabsStoreV2();

const openedItem = computed(() => {
  const item = s.openedItem;
  if (item?._type === 'folder') return { rawPath: item._path };
  if (item?._type === 'file') {
    const end = Math.max(item._path.lastIndexOf('/'), item._path.lastIndexOf('\\'));
    if (end > 0) return { rawPath: item._path.slice(0, end) };
  }
});

const handler = useFolderInvalidator();

const { foldersAsTree, query } = useFoldersBySchema(props.schemaPath);
const allFolderIds = computed(() => {
  return query.data.value?.folders.map((v) => v.path) ?? [];
});
</script>
