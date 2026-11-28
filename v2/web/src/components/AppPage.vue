<template>
  <div class="page" :class="{ 'page--centered': centered }">
    <header v-if="title || subtitle || $slots.actions" class="page-head">
      <div class="page-head__text">
        <h1 v-if="title" class="page-title">{{ title }}</h1>
        <p v-if="subtitle" class="page-subtitle">{{ subtitle }}</p>
      </div>
      <div v-if="$slots.actions" class="page-head__actions">
        <slot name="actions" />
      </div>
    </header>
    <slot />
  </div>
</template>

<script setup lang="ts">
defineProps<{ title?: string; subtitle?: string; centered?: boolean }>();
</script>