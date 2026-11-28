<template>
  <component :is="clickable ? 'button' : 'div'" class="info-row" :class="{ 'info-row--link': clickable }" :type="clickable ? 'button' : undefined" @click="clickable && $emit('click')">
    <span v-if="icon" class="info-row__icon"><q-icon :name="icon" size="20px" /></span>
    <span class="info-row__main">
      <span class="info-row__label">{{ label }}</span>
      <span v-if="value" class="info-row__value">{{ value }}</span>
    </span>
    <span class="info-row__side">
      <slot name="action">
        <q-icon v-if="clickable" name="chevron_right" size="20px" />
      </slot>
    </span>
  </component>
</template>

<script setup lang="ts">
defineProps<{ icon?: string; label: string; value?: string; clickable?: boolean }>();
defineEmits<{ (event: "click"): void }>();
</script>