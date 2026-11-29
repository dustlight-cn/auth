<template>
  <header class="page-head">
    <div class="page-head__text">
      <button class="btn btn--ghost btn--sm" @click="router.push('/organizations')">
        <q-icon name="arrow_back" size="16px" />{{ t("org.backToList") }}
      </button>
      <div class="cluster org-head">
        <div class="org-item__logo">
          <img v-if="group?.logo" :src="group.logo" alt="" />
          <template v-else>{{ (group?.name || "?").slice(0, 1).toUpperCase() }}</template>
        </div>
        <div class="grow">
          <h1 class="page-title">{{ group?.name }}</h1>
          <p class="page-subtitle">{{ roleLabel }}</p>
        </div>
      </div>
    </div>
    <div class="page-head__actions">
      <slot name="actions" />
    </div>
  </header>
  <SegmentedControl :items="tabs" :model-value="tab" @update:model-value="onTab" />
</template>

<script setup lang="ts">
import { computed } from "vue";
import { useRouter } from "vue-router";
import { session } from "../auth";
import { t } from "../i18n";
import SegmentedControl from "./SegmentedControl.vue";

const props = defineProps<{ gid: string; tab: "apps" | "members" | "settings" }>();
const router = useRouter();
const group = computed(() => session.currentGroup);
const canManage = computed(() => group.value?.role === "owner" || session.user?.is_platform_admin === true);
const roleLabel = computed(() => (group.value?.role === "owner" ? t("home.roleOwner") : t("home.roleMember")));
const tabs = computed(() => {
  const items = [
    { value: "apps", label: t("nav.apps") },
    { value: "members", label: t("nav.members") },
  ];
  if (canManage.value) items.push({ value: "settings", label: t("nav.settings") });
  return items;
});

function onTab(value: string) {
  router.push(`/organizations/${props.gid}/${value}`);
}
</script>