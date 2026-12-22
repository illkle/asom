<template>
  <PageTemplate
    :data-pending="pending && !settings"
    tab-title="Links & attachments"
    class="link-settings"
  >
    <template #title>Links &amp; attachments</template>
    <p v-if="error" role="alert" class="mb-3 text-sm text-destructive">{{ error }}</p>
    <fieldset v-if="settings" :disabled="pending" class="@container min-w-0 pb-8 text-sm">
      <p class="text-muted-foreground">These settings apply to this library on this device.</p>

      <section>
        <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
          <h2>Search folders</h2>
          <div class="flex items-center gap-1">
            <Button
              size="icon"
              variant="ghost"
              class="size-8 text-muted-foreground"
              title="Refresh file index"
              aria-label="Refresh file index"
              @click="save({ type: 'refresh' })"
              ><RefreshCw
            /></Button>
            <Button
              size="sm"
              variant="ghost"
              class="text-action hover:bg-action/10 hover:text-action"
              @click="save({ type: 'addFolder' })"
              ><Plus /> Add folder</Button
            >
          </div>
        </div>
        <div
          v-for="folder in [root, ...settings.folders]"
          :key="folder"
          class="flex items-center gap-3 py-2"
        >
          <component
            :is="folder === root ? Library : Folder"
            class="size-[19px] shrink-0 text-muted-foreground"
          />
          <div class="min-w-0 flex-1">
            <div class="flex items-baseline gap-2">
              <span class="truncate font-medium">{{ folderName(folder) }}</span>
              <span v-if="folder === root" class="shrink-0 text-xs text-muted-foreground"
                >Current library</span
              >
            </div>
            <p class="break-all text-[13px] text-muted-foreground" dir="auto">{{ folder }}</p>
          </div>
          <Button
            v-if="folder !== root"
            size="icon"
            variant="ghost"
            class="size-8 text-muted-foreground hover:text-destructive"
            title="Remove from search"
            :aria-label="'Remove ' + folder + ' from search'"
            @click="save({ type: 'removeFolder', path: folder })"
            ><X
          /></Button>
        </div>
        <p class="mt-2 text-[13px] text-muted-foreground">
          Includes subfolders. External files stay in place and are read-only in asom.
        </p>
      </section>

      <section>
        <h2 class="mb-2">Open links with</h2>
        <div
          v-for="kind in kinds"
          :key="kind"
          class="flex min-h-10 items-center justify-between gap-3"
        >
          <span :id="kind">{{ kind === 'markdown' ? 'Markdown files' : 'Other attachments' }}</span>
          <DropdownMenu>
            <DropdownMenuTrigger as-child>
              <Button
                :id="kind + '-app'"
                :aria-labelledby="kind + ' ' + kind + '-app'"
                variant="ghost"
                size="sm"
                class="max-w-[60%] text-action hover:text-action hover:bg-action/10 data-[state=open]:bg-action/10"
              >
                <span class="truncate">{{ appLabel(settings[kind]) }}</span>
                <ChevronsUpDown class="size-3.5" />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" class="w-56 rounded-xl p-1.5 shadow-xl">
              <template v-for="choice in apps(kind)" :key="choice">
                <DropdownMenuSeparator v-if="choice === 'pick'" />
                <DropdownMenuItem
                  class="min-h-8 gap-2"
                  @select="save({ type: 'application', markdown: kind === 'markdown', choice })"
                >
                  <Check
                    class="text-action"
                    :class="{
                      invisible:
                        choice !== settings[kind] &&
                        !(choice === 'pick' && typeof settings[kind] === 'object'),
                    }"
                  />
                  {{ appNames[choice] }}
                </DropdownMenuItem>
              </template>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
        <label
          v-for="key in behavior"
          :key="key"
          class="flex min-h-10 items-center justify-between gap-3"
        >
          <span>{{ labels[key] }}</span>
          <SwitchRoot
            :model-value="settings.options[key]"
            :disabled="pending"
            :aria-label="labels[key]"
            class="inline-flex h-5 w-[34px] shrink-0 items-center rounded-full bg-muted-foreground/50 p-0.5 outline-offset-2 transition-colors data-[state=checked]:bg-action dark:data-[state=checked]:bg-[#7867dc]"
            @update:model-value="toggle(key, $event)"
          >
            <SwitchThumb
              class="size-4 rounded-full bg-white shadow-sm transition-transform data-[state=checked]:translate-x-[14px]"
            />
          </SwitchRoot>
        </label>
      </section>

      <section>
        <h2>Inline previews</h2>
        <div class="mt-3 grid grid-cols-2 @md:grid-cols-4 gap-3">
          <label v-for="key in previews" :key="key" class="flex min-h-7 items-center gap-2">
            <Checkbox
              class="data-[state=checked]:bg-action data-[state=checked]:border-action data-[state=checked]:text-background"
              :model-value="settings.options[key]"
              @update:model-value="toggle(key, $event === true)"
            />
            {{ labels[key] }}
          </label>
        </div>
        <p class="mt-2 text-[13px] text-muted-foreground">
          Markdown embeds open in your external Markdown app.
        </p>
      </section>
    </fieldset>
  </PageTemplate>
</template>

<style scoped>
.link-settings {
  padding-inline: 1.5rem;
}
.link-settings :deep(> div) {
  max-width: 42rem;
  padding-top: 2rem;
}
.link-settings :deep(h1) {
  font-family: inherit;
  font-size: clamp(1.25rem, 3vw, 1.75rem);
  font-weight: 650;
  letter-spacing: -0.035em;
  white-space: normal;
}
section {
  margin-top: 1.5rem;
}
section + section {
  padding-top: 1.5rem;
  border-top: 1px solid var(--border);
}
h2 {
  font-size: 1rem;
  font-weight: 600;
  letter-spacing: -0.015em;
}
</style>

<script setup lang="ts">
import { Check, ChevronsUpDown, Folder, Library, Plus, RefreshCw, X } from '@lucide/vue';
import { SwitchRoot, SwitchThumb } from 'reka-ui';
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
const folderName = (path: string) => path.split(/[/\\]/).filter(Boolean).pop() || path;
const settings = shallowRef<LinkSettings>();
const pending = ref(false);
const error = ref('');
const kinds = ['markdown', 'attachments'] as const;
const behavior = ['inLibrary', 'suggest'] as const;
const previews = ['images', 'pdf', 'audio', 'video'] as const;
const labels: Record<keyof LinkOptions, string> = {
  inLibrary: 'Open library records in asom',
  suggest: 'Suggest files when typing [[',
  images: 'Images',
  pdf: 'PDFs',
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
  typeof app === 'string' ? appNames[app] : folderName(app.custom).replace(/\.app$/i, '');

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
