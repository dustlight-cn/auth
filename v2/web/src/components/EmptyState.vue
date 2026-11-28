<template>
  <div class="empty">
    <div v-if="icon" class="empty__icon"><q-icon :name="icon" size="28px" /></div>
    <div class="empty__title">{{ title }}</div>
    <div v-if="text" class="empty__text">{{ text }}</div>
    <div v-if="$slots.action" class="empty__action"><slot name="action" /></div>
  </div>
</template>

<script setup lang="ts">
defineProps<{ icon?: string; title: string; text?: string }>();
</script>