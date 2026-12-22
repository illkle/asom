<template>
  <Popover>
    <PopoverTrigger as-child>
      <Button
        variant="ghost"
        size="sm"
        class="h-7 min-w-0 max-w-[60%] shrink has-[>svg]:px-1 text-xs text-muted-foreground"
        :title="currentVersion"
        aria-label="App updates"
      >
        <LoaderCircle v-if="installing" class="animate-spin" />
        <TriangleAlert v-else-if="error" />
        <ArrowDownCircle v-else-if="available" class="text-primary" />
        <span class="truncate">{{ currentVersion }}</span>
        <span class="text-muted-foreground capitalize">{{ channel }}</span>
        <ChevronUp class="size-3" />
      </Button>
    </PopoverTrigger>
    <PopoverContent side="top" align="start" class="space-y-3 text-sm">
      <div class="flex items-center justify-between">
        <span class="font-medium">Update channel</span>
        <Button
          variant="ghost"
          size="icon"
          class="size-6"
          aria-label="Check for updates"
          :disabled="checking || installing"
          @click="refresh"
        >
          <RefreshCw :class="{ 'animate-spin': checking }" />
        </Button>
      </div>
      <RadioGroupRoot
        v-model="channel"
        aria-label="Update channel"
        :disabled="installing"
        class="flex rounded-md border p-0.5"
      >
        <RadioGroupItem
          v-for="name in ['stable', 'canary']"
          :key="name"
          :value="name"
          class="flex-1 rounded py-1 capitalize data-[state=checked]:bg-accent data-[state=checked]:font-medium"
        >
          {{ name }}
        </RadioGroupItem>
      </RadioGroupRoot>
      <p class="text-muted-foreground text-xs">
        {{
          channel === 'canary'
            ? 'Early builds may contain bugs. You can switch back to Stable at any time.'
            : 'Regular releases. Switching back from Canary may install an older version.'
        }}
      </p>
      <div aria-live="polite" class="text-xs">
        <p v-if="error" class="text-destructive break-words">{{ error }}</p>
        <p v-else-if="checking">Checking for updates…</p>
        <p v-else-if="!available">You’re up to date.</p>
        <Button
          v-if="available"
          size="sm"
          class="mt-1 w-full"
          :disabled="installing"
          @click="install"
        >
          {{ installing ? 'Installing…' : `Install ${available.version} and restart` }}
        </Button>
      </div>
    </PopoverContent>
  </Popover>
</template>

<script lang="ts" setup>
import { ArrowDownCircle, ChevronUp, LoaderCircle, RefreshCw, TriangleAlert } from '@lucide/vue';
import { getVersion } from '@tauri-apps/api/app';
import { invoke } from '@tauri-apps/api/core';
import { relaunch } from '@tauri-apps/plugin-process';
import { Update } from '@tauri-apps/plugin-updater';
import { useLocalStorage } from '@vueuse/core';
import { RadioGroupItem, RadioGroupRoot } from 'reka-ui';
import { Button } from '~/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '~/components/ui/popover';

const currentVersion = await getVersion();
const channel = useLocalStorage(
  'asom-update-channel',
  currentVersion.includes('-canary.') ? 'canary' : 'stable',
);
const available = shallowRef<Update | null>(null);
const checking = ref(false);
const installing = ref(false);
const error = ref('');
const refreshId = ref(0);
const refresh = () => refreshId.value++;

watch(
  [channel, refreshId],
  async ([selected], _, onCleanup) => {
    let stale = false;
    onCleanup(() => {
      stale = true;
      void available.value?.close();
      available.value = null;
    });
    checking.value = true;
    error.value = '';
    try {
      const metadata = await invoke<ConstructorParameters<typeof Update>[0] | null>(
        'c_check_update',
        {
          channel: selected,
        },
      );
      if (!metadata) return;
      const update = new Update(metadata);
      if (stale) await update.close();
      else available.value = update;
    } catch (e) {
      if (!stale) error.value = `Could not check for updates. ${e}`;
    } finally {
      if (!stale) checking.value = false;
    }
  },
  { immediate: true },
);

async function install() {
  if (!available.value || installing.value) return;
  installing.value = true;
  error.value = '';
  try {
    await available.value.downloadAndInstall();
    await relaunch();
  } catch (e) {
    error.value = `Could not install update. ${e}`;
    installing.value = false;
  }
}
</script>
