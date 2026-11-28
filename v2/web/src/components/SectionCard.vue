<template>
  <section class="card" :class="{ 'card--danger': danger }">
    <header v-if="title || description || $slots.actions" class="card__head">
      <div class="grow">
        <h2 v-if="title" class="card__title">{{ title }}</h2>
        <p v-if="description" class="card__desc">{{ description }}</p>
      </div>
      <slot name="actions" />
    </header>
    <div class="card__body" :class="{ 'card__body--flush': flush }">
      <slot />
    </div>
    <footer v-if="$slots.footer" class="card__foot">
      <slot name="footer" />
    </footer>
  </section>
</template>

<script setup lang="ts">
defineProps<{ title?: string; description?: string; danger?: boolean; flush?: boolean }>();
</script>