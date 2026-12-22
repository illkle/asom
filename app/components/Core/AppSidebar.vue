<template>
  <Sidebar variant="sidebar" collapsible="offcanvas">
    <SidebarContent class="px-1 pt-1">
      <SidebarGroup v-if="!noSchemas" class="">
        <div class="flex justify-end gap-1 w-full mb-4" :class="{ 'pl-16': isMac }">
          <Button
            :disabled="!tabsStore.canGoBack"
            aria-label="Back"
            data-button-back
            variant="ghost"
            size="sm"
            class="size-7"
            @click="tabsStore.moveBack()"
          >
            <ArrowLeft :size="12" />
          </Button>
          <Button
            :disabled="!tabsStore.canGoForward"
            aria-label="Forward"
            data-button-forward
            variant="ghost"
            size="sm"
            class="size-7"
            @click="tabsStore.moveForward()"
          >
            <ArrowRight :size="12" />
          </Button>
        </div>

        <RecordAdder class="">
          <Button
            variant="ghost"
            size="sm"
            class="w-full justify-start text-action hover:text-action hover:bg-action/10"
          >
            <PlusIcon :size="12" /> Create
          </Button>
        </RecordAdder>
      </SidebarGroup>

      <SidebarGroup v-for="[path, schema] in schemasArray" :key="path" class="py-0">
        <SidebarGroupContent>
          <FileTree :schema-path="path" :schema-name="schema.name" />
        </SidebarGroupContent>
      </SidebarGroup>

      <SidebarGroup v-if="noSchemas" class="py-12">
        <SidebarGroupContent>
          <div class="text-muted-foreground text-sm text-center">Zero valid schemas found</div>
        </SidebarGroupContent>
      </SidebarGroup>
    </SidebarContent>

    <SidebarFooter
      class="gap-1 px-3 pb-3 text-sidebar-foreground/85 [&_[data-active=true]]:bg-action/10 [&_[data-active=true]]:text-action"
    >
      <Collapsible v-if="!noSchemas" class="group">
        <CollapsibleContent>
          <SidebarMenuButton
            @click="
              tabsStore.openNewThingFast({ _type: 'settings/apiCredentials', _path: '' }, 'last')
            "
          >
            <KeyIcon /> Api credentials
          </SidebarMenuButton>
          <SidebarMenuButton
            v-if="isDev"
            @click="tabsStore.openNewThingFast({ _type: 'innerPage/test', _path: '' }, 'last')"
          >
            <ImportIcon /> Test page
          </SidebarMenuButton>
          <SidebarMenuButton
            @click="
              tabsStore.openNewThingFast(
                { _type: 'innerPage/goodreadsImporter', _path: '' },
                'last',
              )
            "
          >
            <ImportIcon /> Goodreads importer
          </SidebarMenuButton>
        </CollapsibleContent>
        <CollapsibleTrigger asChild>
          <SidebarMenuButton>
            <WrenchIcon /> Tools
            <ChevronLeft
              class="ml-auto group-data-[state=open]:rotate-90 transition-transform duration-200"
              :size="12"
            />
          </SidebarMenuButton>
        </CollapsibleTrigger>
      </Collapsible>

      <SidebarMenuButton
        :is-active="tabsStore.openedItem?._type === 'settings'"
        @click="tabsStore.openNewThingFast({ _type: 'settings', _path: '' }, 'last')"
      >
        <CogIcon /> Root Path & Schemas
      </SidebarMenuButton>
      <SidebarMenuButton
        v-if="!noSchemas"
        :is-active="tabsStore.openedItem?._type === 'settings/links'"
        @click="tabsStore.openNewThingFast({ _type: 'settings/links', _path: '' }, 'last')"
      >
        <LinkIcon /> Links &amp; attachments
      </SidebarMenuButton>
      <div class="mt-2 flex items-center justify-between border-t pt-2">
        <ColorModeSelector />
        <CheckUpdates />
      </div>
    </SidebarFooter>
  </Sidebar>
</template>

<script setup lang="ts">
import {
  ArrowLeft,
  ArrowRight,
  ChevronLeft,
  CogIcon,
  ImportIcon,
  KeyIcon,
  LinkIcon,
  PlusIcon,
  WrenchIcon,
} from '@lucide/vue';
import RecordAdder from '~/components/Views/Add/RecordAdder.vue';
import { useNavigationBlock, useTabsStoreV2 } from '~/composables/stores/useTabsStoreV2';
import { useIsMac } from '~/composables/useTools';
import FileTree from '../FileTree/FileTree.vue';
import ColorModeSelector from '../Modules/ColorModeSelector.vue';
import CheckUpdates from './CheckUpdates.vue';

const { schemasArray } = useUsableSchemas();

const tabsStore = useTabsStoreV2();

const isMac = useIsMac();

const settingsDialogOpened = ref(false);
useNavigationBlock(settingsDialogOpened);

const noSchemas = computed(() => schemasArray.value.length === 0);

const isDev = import.meta.dev;
</script>
