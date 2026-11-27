<template>
  <div>
    <div class="page-head">
      <div class="page-head__main">
        <div class="page-head__sub">{{ t("home.subtitle") }}</div>
      </div>
      <div class="page-head__actions">
        <button class="btn btn--primary" @click="ui.createGroupOpen = true">
          <q-icon name="add" size="16px" />{{ t("group.new") }}
        </button>
      </div>
    </div>

    <div v-if="!groups.length" class="card">
      <div class="empty">
        <div class="empty__icon"><q-icon name="workspaces" size="26px" /></div>
        <div class="empty__title">{{ t("home.noGroups") }}</div>
        <div class="empty__text">{{ t("home.noGroupsHint") }}</div>
        <div class="empty__action">
          <button class="btn btn--primary" @click="ui.createGroupOpen = true">{{ t("group.new") }}</button>
        </div>
      </div>
    </div>

    <div v-else class="grid-cards">
      <div v-for="group in groups" :key="group.gid" class="card" style="padding: 18px">
        <div class="row items-center no-wrap" style="gap: 12px">
          <div class="row__avatar" style="width: 42px; height: 42px; flex-basis: 42px; font-size: 15px">
            {{ (group.name || "?").slice(0, 1).toUpperCase() }}
          </div>
          <div style="flex: 1; min-width: 0">
            <div class="row__title ellipsis">{{ group.name }}</div>
            <div class="row__meta">{{ group.slug }}</div>
          </div>
          <span class="chip" :class="group.role === 'owner' ? 'chip--brand' : ''">
            <span class="chip__dot" />{{ roleLabel(group.role) }}
          </span>
        </div>

        <div class="row" style="border: 0; padding: 16px 0 0; gap: 24px">
          <div>
            <div style="font-size: 15px; font-weight: 650">{{ group.member_count ?? "—" }}</div>
            <div class="row__meta">{{ t("home.members") }}</div>
          </div>
          <div>
            <div style="font-size: 15px; font-weight: 650">{{ group.app_count ?? "—" }}</div>
            <div class="row__meta">{{ t("home.apps") }}</div>
          </div>
          <div style="flex: 1" />
          <button class="btn btn--secondary" @click="open(group)">
            {{ t("home.open") }}<q-icon name="arrow_forward" size="15px" />
          </button>
        </div>
      </div>
    </div>

    <div class="card q-mt-lg" style="display: flex; align-items: center; gap: 16px; padding: 18px 20px">
      <div class="row__avatar" style="background: #f3f4f6; color: var(--ink-500)">
        <q-icon name="person_outline" size="18px" />
      </div>
      <div style="flex: 1; min-width: 0">
        <div class="row__title">{{ t("home.personal") }}</div>
        <div class="row__meta">{{ t("home.personalHint") }}</div>
      </div>
      <button class="btn btn--secondary" @click="router.push('/apps?owner=me')">
        {{ t("home.open") }}<q-icon name="arrow_forward" size="15px" />
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import { Notify } from "quasar";
import { get } from "../api";
import { selectGroup, session, ui, type GroupRef } from "../auth";
import { t } from "../i18n";

interface GroupCard extends GroupRef {
  member_count?: number;
  app_count?: number;
}

const router = useRouter();
const groups = ref<GroupCard[]>([]);

function roleLabel(role?: string) {
  return role === "owner" ? t("home.roleOwner") : t("home.roleMember");
}

function open(group: GroupRef) {
  selectGroup(group);
  router.push("/apps");
}

onMounted(async () => {
  groups.value = (session.user?.groups ?? []) as GroupCard[];
  try {
    const detailed = await get<{ items: GroupCard[] }>("/v2/me/groups");
    groups.value = detailed.items;
  } catch (error) {
    if ((error as { code?: number }).code !== 401) {
      Notify.create({ type: "negative", message: (error as Error).message });
    }
  }
});
</script>