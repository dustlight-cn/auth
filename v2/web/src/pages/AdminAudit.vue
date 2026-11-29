<template>
  <AppPage :title="t('audit.title')" :subtitle="t('audit.subtitle')">
    <template #actions>
      <div class="search">
        <q-icon name="filter_alt" size="18px" />
        <input
          v-model="actionFilter"
          class="search__input"
          :placeholder="t('audit.filterPlaceholder')"
          @keyup.enter="load"
        />
      </div>
      <button class="btn btn--secondary" :disabled="loading" @click="load">{{ t("audit.refresh") }}</button>
    </template>

    <SectionCard>
      <div v-if="loading" class="row justify-center q-pa-lg"><q-spinner color="primary" size="26px" /></div>
      <EmptyState v-else-if="!entries.length" icon="receipt_long" :title="t('audit.empty')" />
      <div v-else class="rows">
        <template v-for="day in days" :key="day.key">
          <div class="audit-day">{{ day.label }}</div>
          <div v-for="entry in day.entries" :key="entry.id" class="row">
            <div class="row__avatar" :class="isFailure(entry.action) ? 'row__avatar--danger' : ''">
              <q-icon :name="icon(entry.action)" size="18px" />
            </div>
            <div class="row__main">
              <div class="row__title">
                {{ entry.action }}
                <span v-if="isFailure(entry.action)" class="chip chip--danger">{{ t("audit.failed") }}</span>
              </div>
              <div class="row__meta">
                {{ t("audit.actor") }}: {{ entry.actor_name || "—" }}
                <span v-if="entry.target_type"> · {{ entry.target_type }} {{ entry.target_id || "" }}</span>
                <span v-if="entry.group_id"> · group {{ entry.group_id }}</span>
                <span v-if="entry.data?.ip"> · {{ entry.data.ip }}</span>
                <span v-if="entry.data?.ua" class="ellipsis"> · {{ entry.data.ua }}</span>
              </div>
            </div>
            <div class="row__side">
              <span class="row__meta" :title="format(entry.at)">{{ relative(entry.at) }}</span>
            </div>
          </div>
        </template>
        <div v-if="more" class="row justify-center q-mt-md">
          <button class="btn btn--secondary" :disabled="loadingMore" @click="loadMore">
            {{ t("audit.more") }}
          </button>
        </div>
      </div>
    </SectionCard>
  </AppPage>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { Notify } from "quasar";
import { get } from "../api";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import EmptyState from "../components/EmptyState.vue";
import { showError } from "../errors";

interface Entry {
  id: string;
  at: string;
  actor_name?: string | null;
  action: string;
  target_type?: string | null;
  target_id?: string | null;
  group_id?: string | null;
  data?: { ip?: string | null; ua?: string | null } | null;
}

const entries = ref<Entry[]>([]);
const loading = ref(false);
const actionFilter = ref("");

function format(value: string): string {
  return new Date(value).toLocaleString();
}

function relative(value: string): string {
  const diff = Date.now() - new Date(value).getTime();
  const minute = 60_000;
  const hour = 60 * minute;
  const day = 24 * hour;
  if (diff < minute) return t("audit.justNow");
  if (diff < hour) return `${Math.floor(diff / minute)} ${t("audit.minutesAgo")}`;
  if (diff < day) return `${Math.floor(diff / hour)} ${t("audit.hoursAgo")}`;
  if (diff < 7 * day) return `${Math.floor(diff / day)} ${t("audit.daysAgo")}`;
  return new Date(value).toLocaleDateString();
}

function isFailure(action: string): boolean {
  return action.endsWith("_failed") || action.includes("failed") || action.includes("revoked");
}

const days = computed(() => {
  const groups: Array<{ key: string; label: string; entries: Entry[] }> = [];
  const today = new Date();
  const yesterday = new Date(today.getTime() - 86_400_000);
  const label = (date: Date) => {
    if (date.toDateString() === today.toDateString()) return t("audit.today");
    if (date.toDateString() === yesterday.toDateString()) return t("audit.yesterday");
    return date.toLocaleDateString();
  };
  const sorted = [...entries.value].sort((a, b) => new Date(b.at).getTime() - new Date(a.at).getTime());
  for (const entry of sorted) {
    const date = new Date(entry.at);
    const key = `${date.getFullYear()}-${date.getMonth()}-${date.getDate()}`;
    const last = groups[groups.length - 1];
    if (last && last.key === key) {
      last.entries.push(entry);
    } else {
      groups.push({ key, label: label(date), entries: [entry] });
    }
  }
  return groups;
});

function icon(action: string): string {
  if (action.startsWith("user.login")) return "login";
  if (action.startsWith("user.")) return "person";
  if (action.startsWith("group.")) return "workspaces";
  if (action.startsWith("app.")) return "apps";
  if (action.startsWith("settings.")) return "settings";
  return "history";
}

const PAGE = 100;
const more = ref(false);
const loadingMore = ref(false);

function endpoint(before?: string): string {
  const params = new URLSearchParams({ limit: String(PAGE) });
  if (before) params.set("before_id", before);
  const action = actionFilter.value.trim();
  if (action) params.set("action", action);
  return `/v2/admin/audit-logs?${params.toString()}`;
}

async function load() {
  loading.value = true;
  try {
    entries.value = (await get<{ items: Entry[] }>(endpoint())).items;
    more.value = entries.value.length === PAGE;
  } catch (error) {
    showError(error);
  } finally {
    loading.value = false;
  }
}

async function loadMore() {
  if (!entries.value.length) return;
  loadingMore.value = true;
  try {
    const last = entries.value[entries.value.length - 1].id;
    const page = (await get<{ items: Entry[] }>(endpoint(last))).items;
    entries.value = [...entries.value, ...page];
    more.value = page.length === PAGE;
  } catch (error) {
    showError(error);
  } finally {
    loadingMore.value = false;
  }
}

onMounted(load);
</script>