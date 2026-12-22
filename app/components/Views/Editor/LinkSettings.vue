<template>
  <PageTemplate :data-pending="pending && !settings" tab-title="Links & attachments">
    <template #title>Links &amp; attachments</template>
    <p v-if="error" role="alert" class="mb-3 text-sm text-destructive">{{ error }}</p>
    <fieldset v-if="settings" :disabled="pending" class="min-w-0 space-y-6 pb-10">
      <section>
        <div class="mb-2 flex items-center justify-between gap-2">
          <h2 class="font-semibold">Search for files in</h2>
          <Button size="sm" variant="outline" @click="save({ type: 'addFolder' })"
            ><FolderPlus /> Add folder</Button
          >
        </div>
        <div class="divide-y rounded-lg border">
          <div class="flex items-center gap-3 p-3">
            <Library class="size-4 shrink-0" />
            <div class="min-w-0">
              <div class="text-sm font-medium">Current library</div>
              <p class="break-all text-xs text-muted-foreground">{{ root }}</p>
            </div>
          </div>
          <div
            v-for="folder in settings.folders"
            :key="folder"
            class="flex items-center gap-3 px-3 py-2"
          >
            <Folder class="size-4 shrink-0" />
            <span class="min-w-0 flex-1 break-all text-sm">{{ folder }}</span>
            <Button
              size="icon"
              variant="ghost"
              title="Remove from search"
              :aria-label="'Remove ' + folder + ' from search'"
              @click="save({ type: 'removeFolder', path: folder })"
              ><X
            /></Button>
          </div>
        </div>
        <p class="mt-2 text-sm text-muted-foreground">
          Add a vault or a folder of attachments. asom searches subfolders without importing or
          editing those files. These settings apply to this library on this device.
        </p>
      </section>
      <section>
        <h2 class="mb-2 font-semibold">Open links with</h2>
        <div class="divide-y rounded-lg border">
          <div
            v-for="kind in kinds"
            :key="kind"
            class="flex items-center justify-between gap-4 p-3 text-sm"
          >
            <span>{{ kind === 'markdown' ? 'Markdown files' : 'Other attachments' }}</span>
            <DropdownMenu>
              <DropdownMenuTrigger as-child>
                <Button class="max-w-[65%]" variant="outline" size="sm"
                  ><span class="truncate">{{ appLabel(settings[kind]) }}</span
                  ><ChevronDown
                /></Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuItem
                  v-for="choice in apps(kind)"
                  :key="choice"
                  @select="save({ type: 'application', markdown: kind === 'markdown', choice })"
                  >{{ appNames[choice] }}</DropdownMenuItem
                >
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </div>
        <label v-for="key in behavior" :key="key" class="mt-3 flex items-center gap-2 text-sm">
          <Checkbox
            :model-value="settings.options[key]"
            @update:model-value="toggle(key, $event === true)"
          />{{ labels[key] }}
        </label>
      </section>
      <section>
        <h2 class="mb-2 font-semibold">Inline previews</h2>
        <div class="grid grid-cols-2 gap-3 rounded-lg border p-3">
          <label v-for="key in previews" :key="key" class="flex items-center gap-2 text-sm">
            <Checkbox
              :model-value="settings.options[key]"
              @update:model-value="toggle(key, $event === true)"
            />{{ labels[key] }}
          </label>
        </div>
        <p class="mt-2 text-sm text-muted-foreground">
          Markdown embeds open in the external Markdown app. Their contents stay out of the editor.
        </p>
      </section>
      <Button variant="outline" size="sm" @click="save({ type: 'refresh' })"
        ><RefreshCw /> Refresh file index</Button
      >
    </fieldset>
  </PageTemplate>
</template>

<script setup lang="ts">
import { ChevronDown, Folder, FolderPlus, Library, RefreshCw, X } from '@lucide/vue';
import { toast } from 'vue-sonner';
import {
  linkSettings,
  type LinkApplication,
  type LinkOptions,
  type LinkSettings,
} from '~/api/links';
import { useRootPathInjectSafe } from '~/composables/data/providers';
import PageTemplate from '../Schema/common/PageTemplate.vue';

const root = useRootPathInjectSafe();
const settings = shallowRef<LinkSettings>();
const pending = ref(false);
const error = ref('');
const kinds = ['markdown', 'attachments'] as const;
const behavior = ['inLibrary', 'suggest'] as const;
const previews = ['images', 'pdf', 'audio', 'video'] as const;
const labels: Record<keyof LinkOptions, string> = {
  inLibrary: 'Open library records in asom',
  suggest: 'Suggest notes and attachments when typing [[',
  images: 'Images',
  pdf: 'PDF documents',
  audio: 'Audio',
  video: 'Video',
};
const appNames = {
  system: 'System default',
  obsidian: 'Obsidian',
  vsCode: 'Visual Studio Code',
  pick: 'Choose application…',
};
const apps = (kind: (typeof kinds)[number]) =>
  kind === 'markdown'
    ? (['system', 'obsidian', 'vsCode', 'pick'] as const)
    : (['system', 'pick'] as const);
const appLabel = (app: LinkApplication) =>
  typeof app === 'string' ? appNames[app] : app.custom.split(/[/\\]/).pop();

function toggle(key: keyof LinkOptions, value: boolean) {
  if (settings.value)
    void save({ type: 'options', options: { ...settings.value.options, [key]: value } });
}

async function save(change?: Parameters<typeof linkSettings>[1]) {
  pending.value = true;
  error.value = '';
  try {
    settings.value = await linkSettings(root.value, change);
    if (change?.type === 'refresh') toast.success('Files will be rescanned on the next search.');
  } catch (e) {
    error.value = String(e);
  } finally {
    pending.value = false;
  }
}
onMounted(() => save());
</script>
