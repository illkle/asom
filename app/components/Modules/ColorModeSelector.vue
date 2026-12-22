<template>
  <RadioGroupRoot
    v-model="colorMode.preference"
    class="flex text-muted-foreground"
    aria-label="Appearance"
  >
    <RadioGroupItem
      value="light"
      aria-label="Light theme"
      title="Light theme"
      class="data-[state=checked]:bg-background data-[state=checked]:text-action data-[state=checked]:shadow-xs size-7 flex items-center justify-center rounded-md hover:text-foreground"
    >
      <SunIcon :size="16" />
    </RadioGroupItem>
    <RadioGroupItem
      value="system"
      aria-label="System theme"
      title="System theme"
      class="data-[state=checked]:bg-background data-[state=checked]:text-action data-[state=checked]:shadow-xs size-7 flex items-center justify-center rounded-md hover:text-foreground"
    >
      <SunMoonIcon :size="16" />
    </RadioGroupItem>
    <RadioGroupItem
      value="dark"
      aria-label="Dark theme"
      title="Dark theme"
      class="data-[state=checked]:bg-background data-[state=checked]:text-action data-[state=checked]:shadow-xs size-7 flex items-center justify-center rounded-md hover:text-foreground"
    >
      <MoonIcon :size="16" />
    </RadioGroupItem>
  </RadioGroupRoot>
</template>

<script setup lang="ts">
import { MoonIcon, SunIcon, SunMoonIcon } from '@lucide/vue';
import { RadioGroupItem, RadioGroupRoot } from 'reka-ui';

const colorMode = useColorMode();
</script>
