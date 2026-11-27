<template>
  <svg :width="size" :height="size" viewBox="0 0 32 32" fill="none" xmlns="http://www.w3.org/2000/svg">
    <rect width="32" height="32" rx="9" :fill="background" />
    <path
      d="M16 7.2l6.4 2.4v5.1c0 3.9-2.6 7.1-6.4 8.5-3.8-1.4-6.4-4.6-6.4-8.5V9.6L16 7.2z"
      :stroke="color"
      stroke-width="1.8"
      stroke-linejoin="round"
    />
    <path d="M13.2 15.9l2.1 2.1 3.7-4.1" :stroke="color" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />
  </svg>
</template>

<script setup lang="ts">
withDefaults(defineProps<{ size?: number; color?: string; background?: string }>(), {
  size: 32,
  color: "#2563eb",
  background: "#eff6ff",
});
</script>