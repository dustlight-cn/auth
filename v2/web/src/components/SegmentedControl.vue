<template>
  <div class="segmented" role="tablist">
    <button
      v-for="item in items"
      :key="item.value"
      class="segmented__item"
      :class="{ 'is-active': item.value === modelValue }"
      role="tab"
      :aria-selected="item.value === modelValue"
      type="button"
      @click="$emit('update:modelValue', item.value)"
    >
      {{ item.label }}
    </button>
  </div>
</template>

<script setup lang="ts">
defineProps<{ items: Array<{ value: string; label: string }>; modelValue: string }>();
defineEmits<{ (event: "update:modelValue", value: string): void }>();
</script>