<template>
  <div
    class="flex items-center py-2 gap-2 px-2 w-full pr-4 bg-background h-12 z-2"
    :class="$attrs.class"
  >
    <Input v-model="searchQuery" />

    <ListViewTopControls
      :columns="table.getAllColumns()"
      @update-order="viewSettingsUpdater('columnOrder', $event)"
    />
  </div>
  <div
    ref="scrollElementRef"
    class="w-full overflow-auto bg-background overscroll-none h-full scrollbarMod gutter-stable"
  >
    <div
      v-if="selectionMode"
      class="absolute bottom-6 bg-foreground text-primary-foreground shadow-xl rounded-md overflow-hidden min-w-sm left-1/2 -translate-x-1/2 z-10 flex items-center justify-between"
    >
      <div class="flex items-center gap-2">
        <Button
          class="rounded-none border-r hover:bg-muted/10"
          @click="
            () => {
              table.resetRowSelection();
              selectionMode = false;
            }
          "
        >
          <XIcon class="text-primary-foreground" />
        </Button>
        <span class="text-sm block"
          >Selected: {{ table.getFilteredSelectedRowModel().rows.length }}</span
        >
      </div>

      <Button
        class="rounded-none border-l hover:bg-muted/10"
        :disabled="deleting"
        @click="deleteSelected"
      >
        <TrashIcon class="text-primary-foreground" />
      </Button>
    </div>
    <table class="text-sm grid">
      <!-- Table Header -->
      <thead class="grid sticky top-0 z-1">
        <tr
          v-for="headerGroup in table.getHeaderGroups()"
          :key="headerGroup.id"
          class="group pb-2 bg-gradient-to-b from-background to-transparent from-[calc(100%-8px)] flex w-full"
        >
          <TableHeader
            v-for="header in headerGroup.headers"
            :key="header.id"
            :colspan="header.colSpan"
            class="flex items-center gap-1 justify-start relative px-2 hover:bg-muted/10 py-2"
            :class="{
              'cursor-pointer select-none': header.column.getCanSort(),
            }"
            :style="{
              width: `${header.column.getSize()}px`,
            }"
            @mousedown="() => header.column.toggleSorting()"
          >
            <ArrowDown :size="16" v-if="header.column.getIsSorted() === 'desc'" class="shrink-0" />
            <ArrowUp
              :size="16"
              v-else-if="header.column.getIsSorted() === 'asc'"
              class="shrink-0"
            />

            <div
              v-if="!header.isPlaceholder"
              class="overflow-hidden truncate flex gap-2 items-center"
            >
              <FlexRender :render="header.column.columnDef.header" :props="header.getContext()" />
            </div>

            <span
              @click.stop
              @mousedown.stop="
                (e) => {
                  header.getResizeHandler()(e);
                }
              "
              class="bg-accent w-1 rounded-xl h-3/4 opacity-20 group-hover:opacity-100 transition-all absolute right-0 cursor-col-resize z-10"
            >
            </span>
          </TableHeader>
        </tr>
      </thead>
      <ContextMenu v-model:open="dropdownOpened">
        <ContextMenuTrigger @pointerdown.capture="contextPath = undefined">
          <!-- Table Body -->
          <tbody
            data-slot="table-body"
            class="[&_tr:last-child]:border-0 flex relative"
            :style="{
              height: `${totalSize}px`,
            }"
          >
            <tr
              v-for="vRow in virtualRows"
              :key="rows[vRow.index]?.id"
              class="hover:bg-muted/50 data-[state=selected]:bg-muted border-b flex absolute w-full"
              :class="{
                'bg-muted hover:bg-muted/80': rows[vRow.index]?.getIsSelected(),
              }"
              :style="{
                transform: `translateY(${vRow.start}px)`,
              }"
            >
              <td
                data-slot="table-cell"
                v-for="cell in rows[vRow.index]?.getVisibleCells()"
                :key="cell.id"
                class="h-9 px-2 whitespace-nowrap flex shrink-0"
                :style="{ width: `${cell.column.getSize()}px` }"
                @pointerdown="handlePointerDownOnRow(vRow.index, $event)"
              >
                <FlexRender :render="cell.column.columnDef.cell" :props="cell.getContext()" />
              </td>
            </tr>
          </tbody>
        </ContextMenuTrigger>
        <ContextMenuContent>
          <!-- Right Click Menu-->
          <ListViewContextMenu
            v-if="contextRow"
            :selection-mode="selectionMode"
            @open-in-new-tab="openContextRow"
            @select="selectContextRow"
            @delete="deleteContextRow"
          />
        </ContextMenuContent>
      </ContextMenu>
    </table>
  </div>
</template>

<script setup lang="ts">
import type { Input } from '#components';
import { ArrowDown, ArrowUp, TrashIcon, XIcon } from '@lucide/vue';
import {
  FlexRender,
  useTable,
  type ColumnDef,
  type RowSelectionState,
  type Updater,
} from '@tanstack/vue-table';
import { useVirtualizer } from '@tanstack/vue-virtual';
import { onKeyStroke } from '@vueuse/core';
import type { AttrValue, RecordFromDb, SchemaResult } from 'types/index';
import { type ShallowRef } from 'vue';
import { c_delete_to_trash } from '~/api/tauriActions';
import ContextMenuTrigger from '~/components/ui/context-menu/ContextMenuTrigger.vue';
import ListViewContextMenu from '~/components/Views/List/ListViewContextMenu.vue';
import ListViewTopControls from '~/components/Views/List/ListViewTopControls.vue';
import { useRootPathInjectSafe } from '~/composables/data/providers';

import { rankItem } from '@tanstack/match-sorter-utils';
import { cloneDeep, debounce } from 'lodash-es';
import type { IViewSettings } from '~/composables/data/useViewSettings';
import {
  useScrollRestorationOnMount,
  useScrollWatcher,
  useTabsStoreV2,
  type IOpened,
} from '~/composables/stores/useTabsStoreV2';
import { baseSizeByType, getSortFunction, listFeatures, recordRowId } from './helpers';
import ListItemDisplay from './ListItemDisplay.vue';
import { useFilesListV2 } from './useFileList';

const props = defineProps({
  opened: {
    type: Object as PropType<IOpened>,
    required: true,
  },
  viewSettings: {
    type: Object as PropType<IViewSettings | undefined>,
    required: true,
  },
  schema: {
    type: Object as PropType<ShallowRef<SchemaResult | null | undefined>>,
    required: true,
  },
  files: {
    type: Object as PropType<ReturnType<typeof useFilesListV2>>,
    required: true,
  },
});

const emits = defineEmits<{
  (e: 'update:viewSettings:p', value: Partial<IViewSettings>): void;
}>();

/**
 * Schema is included in files query below, however since files query depends on searchQuery
 * it's better to keep stable schema separately to avoid visual flickering on search change.
 */

const searchQuery = ref(props.opened.details.searchQuery);

watch(
  searchQuery,
  debounce(() => {
    props.opened.details.searchQuery = searchQuery.value ?? '';
  }, 100),
);

const visibleSchemaItems = computed(
  () => props.schema.value?.schema.items.filter((v) => v.value.type !== 'Image') ?? [],
);

const mapIdToSchemaItem = computed(() => {
  return new Map(visibleSchemaItems.value.map((v) => [v.name, v.value]));
});

const getDisplayName = (id: string) => {
  return mapIdToSchemaItem.value.get(id)?.settings.displayName ?? id;
};

const cols = computed<ColumnDef<typeof listFeatures, RecordFromDb>[]>(() =>
  visibleSchemaItems.value.map((v) => ({
    enableResizing: true,
    id: v.name,
    accessorKey: `attrs.${v.name}.value`,
    header: getDisplayName(v.name),
    size: baseSizeByType(v.value.type),
    meta: {
      type: v.value.type,
    },
    enableColumnFilter: v.value.type === 'Text' || v.value.type === 'Number',
    sortFn: getSortFunction(v.value.type),
    cell: ({ row }) => {
      return h(ListItemDisplay, {
        value: row.original.attrs[v.name] as AttrValue,
        type: v.value,
      });
    },
  })),
);

const viewSettingsUpdater = <T extends keyof IViewSettings>(
  key: T,
  newValue: Updater<IViewSettings[T]>,
) => {
  const src = props.viewSettings?.[key];
  if (!src) return;

  emits('update:viewSettings:p', {
    [key]: typeof newValue === 'function' ? newValue(cloneDeep(src)) : newValue,
  });
};

const rowSelection = ref<RowSelectionState>({});
const rowSelectionUpdater = (updaterOrValue: Updater<typeof rowSelection.value>) => {
  if (typeof updaterOrValue === 'function') {
    rowSelection.value = updaterOrValue(rowSelection.value);
  } else {
    rowSelection.value = updaterOrValue;
  }
};

const table = useTable<typeof listFeatures, RecordFromDb>({
  features: listFeatures,
  getRowId: recordRowId,
  get data() {
    return props.files.files.data.value?.records ?? [];
  },
  columns: cols,

  globalFilterFn: (row, columnId, value, addMeta) => {
    const rowValue = row.getValue(columnId);
    const itemRank = rankItem(rowValue, value);
    addMeta?.({ itemRank });

    return itemRank.passed;
  },

  onSortingChange: (updaterOrValue) => viewSettingsUpdater('sorting', updaterOrValue),
  onColumnVisibilityChange: (updaterOrValue) =>
    viewSettingsUpdater('columnVisibility', updaterOrValue),
  onColumnOrderChange: (updaterOrValue) => viewSettingsUpdater('columnOrder', updaterOrValue),
  onRowSelectionChange: (updaterOrValue) => rowSelectionUpdater(updaterOrValue),
  onColumnSizingChange: (updaterOrValue) => viewSettingsUpdater('columnSizing', updaterOrValue),

  columnResizeMode: 'onChange',

  onGlobalFilterChange: (updaterOrValue) => {
    searchQuery.value =
      typeof updaterOrValue === 'function' ? updaterOrValue(searchQuery.value) : updaterOrValue;
  },
  state: {
    get globalFilter() {
      return searchQuery.value ?? '';
    },

    get columnSizing() {
      return props.viewSettings?.columnSizing ?? {};
    },

    get sorting() {
      return props.viewSettings?.sorting ?? [];
    },

    get columnVisibility() {
      return props.viewSettings?.columnVisibility ?? {};
    },

    get columnOrder() {
      return props.viewSettings?.columnOrder ?? [];
    },
    get rowSelection() {
      return rowSelection.value ?? {};
    },
  },
});

const rows = computed(() => table.getRowModel().rows);

const scrollElementRef = ref<HTMLDivElement | null>(null);
useScrollWatcher(scrollElementRef);
useScrollRestorationOnMount(
  scrollElementRef,
  computed(() => !!scrollElementRef.value && !!props.files.files.data.value?.records),
);

/**
 * Virtual
 */

const virtualizerOptions = computed(() => ({
  count: rows.value.length,
  estimateSize: () => 37,
  getScrollElement: () => scrollElementRef.value as HTMLDivElement,
  overscan: 10,
}));

const rowVirtualizer = useVirtualizer(virtualizerOptions);

const virtualRows = computed(() => rowVirtualizer.value.getVirtualItems());
const totalSize = computed(() => rowVirtualizer.value.getTotalSize());

/** Dropdown */

const root = useRootPathInjectSafe().value;
const contextPath = ref<string>();
const contextRow = computed(() =>
  rows.value.find((row) => row.original.path === contextPath.value),
);
const openContextRow = () => {
  const path = contextRow.value?.original.path;
  if (path) ts.openNewThingFast({ _type: 'file', _path: path }, 'lastUnfocused');
};
const selectContextRow = () => {
  const row = contextRow.value;
  if (!row?.original.path) return;
  selectionMode.value = true;
  lastSelectedPath.value = row.original.path;
  row.toggleSelected();
};
const deleteContextRow = async () => {
  const path = contextRow.value?.original.path;
  if (path) await c_delete_to_trash(root, path);
};

const dropdownOpened = ref(false);

const lastSelectedPath = ref<string>();

/** Selection */

const selectionMode = ref<boolean>(false);

onKeyStroke('Escape', () => {
  if (selectionMode.value) {
    selectionMode.value = false;
    rowSelection.value = {};
  }
});

const selectedRows = computed(() => table.getFilteredSelectedRowModel().rows);
watch(selectedRows, (v) => {
  if (v.length === 0) {
    selectionMode.value = false;
    lastSelectedPath.value = undefined;
  }
});

/** --- */

const ts = useTabsStoreV2();

const isMacOS = useIsMac();

const handlePointerDownOnRow = (index: number, e: PointerEvent) => {
  e.preventDefault();

  if (dropdownOpened.value) return;

  contextPath.value = undefined;
  const row = rows.value[index];
  if (!row) return;

  const path = row.original.path;
  if (!path) return;

  const LMB = e.button === 0;
  const RMB = e.button === 2;

  if (RMB) {
    contextPath.value = path;
    return;
  }

  const wantSelection = isMacOS.value ? e.metaKey : e.ctrlKey;

  /* Opening cases */
  if (!selectionMode.value && !wantSelection) {
    const openNewTabKeyboard = e.altKey && LMB;
    const middleClick = e.button === 1;

    if (openNewTabKeyboard || middleClick) {
      ts.openNewThingFast({ _type: 'file', _path: path }, e.shiftKey ? 'last' : 'lastUnfocused');
    } else if (LMB) {
      ts.openNewThingFast({ _type: 'file', _path: path }, 'here');
    }
    return;
  }

  if (!LMB) return;

  if (!selectionMode.value) {
    selectionMode.value = true;
  }

  /* Selection mode */
  const anchor = e.shiftKey
    ? rows.value.findIndex((r) => r.original.path === lastSelectedPath.value)
    : -1;
  if (anchor >= 0) {
    for (let i = Math.min(anchor, index); i <= Math.max(anchor, index); i++) {
      rows.value[i]?.toggleSelected(true);
    }
  } else {
    row.toggleSelected();
  }
  lastSelectedPath.value = path;
};

const deleting = ref(false);
const deleteSelected = async () => {
  if (deleting.value) return;
  deleting.value = true;
  try {
    const paths = selectedRows.value.flatMap((row) =>
      row.original.path ? [row.original.path] : [],
    );
    const results = await Promise.allSettled(paths.map((path) => c_delete_to_trash(root, path)));
    const remaining = { ...rowSelection.value };
    results.forEach((result, i) => {
      if (result.status === 'fulfilled') delete remaining[paths[i]!];
    });
    rowSelection.value = remaining;
  } finally {
    deleting.value = false;
  }
};
</script>
