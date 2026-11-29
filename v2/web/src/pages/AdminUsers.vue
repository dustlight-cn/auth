<template>
  <AppPage :title="t('admin.users.title')" :subtitle="t('admin.users.subtitle')">
    <template #actions>
      <div class="search">
        <q-icon name="search" size="18px" />
        <input v-model="query" class="search__input" :placeholder="t('admin.users.search')" @keyup.enter="load" />
      </div>
    </template>

    <SectionCard :title="t('admin.users.list')" :description="`${filtered.length} / ${users.length} ${t('admin.users.count')}`">
      <div class="chip-select filter-row">
        <button
          v-for="option in filters"
          :key="option.key"
          type="button"
          class="chip chip--toggle"
          :class="filter === option.key ? 'chip--brand' : ''"
          @click="filter = option.key"
        >{{ t(option.label) }} <span class="filter-count">{{ option.count }}</span></button>
      </div>

      <div v-if="loading" class="row justify-center q-pa-lg"><q-spinner color="primary" size="26px" /></div>
      <EmptyState v-else-if="!filtered.length" icon="person_search" :title="t('admin.users.empty')" :text="t('admin.users.emptyHint')" />
      <div v-else class="rows">
        <div v-for="user in filtered" :key="user.uid" class="row">
          <div class="row__avatar">
            <img v-if="user.avatar" :src="user.avatar" alt="" />
            <span v-else>{{ (user.display_name || user.username).slice(0, 1).toUpperCase() }}</span>
          </div>
          <div class="row__main">
            <div class="row__title">
              {{ user.display_name }}
              <span class="row__meta">@{{ user.username }}</span>
              <span v-if="user.is_platform_admin" class="chip chip--brand">{{ t("admin.users.admin") }}</span>
            </div>
            <div class="row__meta">
              {{ user.email || "—" }} · {{ t("admin.users.joined") }} {{ formatDate(user.created_at) }} · uid {{ user.uid }}
            </div>
          </div>
          <div class="row__side">
            <span class="chip" :class="user.status === 0 ? 'chip--success' : ''">
              <span class="chip__dot" />{{ t(user.status === 0 ? "admin.users.active" : "admin.users.disabled") }}
            </span>
            <button class="btn btn--text" @click="toggle(user)">{{ t(user.status === 0 ? "admin.users.ban" : "admin.users.unban") }}</button>
            <q-btn flat dense round icon="delete_outline" size="sm" @click="remove(user)" />
          </div>
        </div>
      </div>
      <div v-if="hasMore" class="notice notice--info">{{ t("admin.users.more") }}</div>
    </SectionCard>
  </AppPage>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { Dialog, Notify } from "quasar";
import { del, get, patch } from "../api";
import { session } from "../auth";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import EmptyState from "../components/EmptyState.vue";
import { showError } from "../errors";

interface AdminUser {
  uid: string;
  username: string;
  display_name: string;
  email?: string | null;
  avatar?: string | null;
  status: number;
  is_platform_admin: boolean;
  created_at?: string;
}

const users = ref<AdminUser[]>([]);
const query = ref("");
const loading = ref(false);
const hasMore = ref(false);
const filter = ref<"all" | "active" | "disabled" | "admin">("all");

const filtered = computed(() => {
  switch (filter.value) {
    case "active":
      return users.value.filter((user) => user.status === 0);
    case "disabled":
      return users.value.filter((user) => user.status !== 0);
    case "admin":
      return users.value.filter((user) => user.is_platform_admin);
    default:
      return users.value;
  }
});

const filters = computed(() => [
  { key: "all", label: "admin.users.filterAll", count: users.value.length },
  { key: "active", label: "admin.users.filterActive", count: users.value.filter((u) => u.status === 0).length },
  { key: "disabled", label: "admin.users.filterDisabled", count: users.value.filter((u) => u.status !== 0).length },
  { key: "admin", label: "admin.users.filterAdmin", count: users.value.filter((u) => u.is_platform_admin).length },
]);

function formatDate(value?: string | null): string {
  return value ? new Date(value).toLocaleDateString() : "\u2014";
}

async function load() {
  loading.value = true;
  try {
    const params = query.value.trim() ? `?q=${encodeURIComponent(query.value.trim())}` : "";
    const payload = await get<{ items: AdminUser[]; has_more: boolean }>(`/v2/admin/users${params}`);
    users.value = payload.items;
    hasMore.value = payload.has_more === true;
  } catch (error) {
    showError(error);
  } finally {
    loading.value = false;
  }
}

function toggle(user: AdminUser) {
  if (user.status === 0 && user.uid === session.user?.uid) {
    Notify.create({ type: "warning", message: t("admin.users.selfBan") });
    return;
  }
  const next = user.status === 0 ? "disabled" : "active";
  const run = async () => {
    try {
      await patch(`/v2/admin/users/${user.uid}`, { status: next });
      await load();
    } catch (error) {
      showError(error);
    }
  };
  if (next === "disabled") {
    Dialog.create({ title: t("admin.users.ban"), message: t("admin.users.banConfirm"), cancel: true, ok: t("admin.users.ban") }).onOk(run);
  } else {
    run();
  }
}

function remove(user: AdminUser) {
  Dialog.create({ title: t("common.delete"), message: t("admin.users.deleteConfirm"), cancel: true, ok: t("common.delete") }).onOk(async () => {
    try {
      await del(`/v2/admin/users/${user.uid}`);
      await load();
    } catch (error) {
      showError(error);
    }
  });
}

onMounted(load);
</script>