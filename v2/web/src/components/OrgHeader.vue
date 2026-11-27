<template>
  <div style="padding: 8px 0 24px">
    <button class="btn btn--ghost" style="height: 28px; padding: 0 4px; margin-left: -4px" @click="router.push('/organizations')">
      <q-icon name="arrow_back" size="16px" />{{ t("org.backToList") }}
    </button>
    <div class="row items-center no-wrap" style="gap: 14px; margin-top: 10px">
      <div class="org-item__logo">{{ (group?.name || "?").slice(0, 1).toUpperCase() }}</div>
      <div style="flex: 1; min-width: 0">
        <div style="font-size: 24px; font-weight: 400">{{ group?.name }}</div>
        <div style="font-size: 13px; color: var(--ink-2)">{{ group?.slug }} · {{ group?.role === "owner" ? t("home.roleOwner") : t("home.roleMember") }}</div>
      </div>
    </div>
    <div style="display: flex; align-items: center; gap: 12px; margin-top: 18px">
      <div class="segmented">
        <button class="segmented__item" :class="{ 'is-active': tab === 'apps' }" @click="router.push(`/organizations/${gid}/apps`)">{{ t("nav.apps") }}</button>
        <button class="segmented__item" :class="{ 'is-active': tab === 'members' }" @click="router.push(`/organizations/${gid}/members`)">{{ t("nav.members") }}</button>
        <button v-if="canManage" class="segmented__item" :class="{ 'is-active': tab === 'settings' }" @click="router.push(`/organizations/${gid}/settings`)">{{ t("nav.settings") }}</button>
      </div>
      <div style="flex: 1" />
      <slot name="actions" />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { useRouter } from "vue-router";
import { session } from "../auth";
import { t } from "../i18n";

const props = defineProps<{ gid: string; tab: "apps" | "members" | "settings" }>();
const router = useRouter();
const group = computed(() => session.currentGroup);
const canManage = computed(() => group.value?.role === "owner" || session.user?.is_platform_admin === true);
</script>