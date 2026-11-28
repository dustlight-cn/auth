<template>
  <AppPage :title="t('audit.title')" :subtitle="t('audit.subtitle')">
    <template #actions>
      <button class="btn btn--secondary" @click="load">{{ t("audit.refresh") }}</button>
    </template>

    <SectionCard>
      <div v-if="loading" class="row justify-center q-pa-lg"><q-spinner color="primary" size="26px" /></div>
      <EmptyState v-else-if="!entries.length" icon="receipt_long" :title="t('audit.empty')" />
      <div v-else class="rows">
        <div v-for="entry in entries" :key="entry.id" class="row">
          <div class="row__avatar">
            <q-icon :name="icon(entry.action)" size="18px" />
          </div>
          <div class="row__main">
            <div class="row__title">{{ entry.action }}</div>
            <div class="row__meta">
              {{ t("audit.actor") }}: {{ entry.actor_name || "—" }}
              <span v-if="entry.target_type"> · {{ entry.target_type }} {{ entry.target_id || "" }}</span>
              <span v-if="entry.group_id"> · group {{ entry.group_id }}</span>
            </div>
          </div>
          <div class="row__side">
            <span class="row__meta">{{ format(entry.at) }}</span>
          </div>
        </div>
      </div>
    </SectionCard>
  </AppPage>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { Notify } from "quasar";
import { get } from "../api";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import EmptyState from "../components/EmptyState.vue";

interface Entry {
  id: string;
  at: string;
  actor_name?: string | null;
  action: string;
  target_type?: string | null;
  target_id?: string | null;
  group_id?: string | null;
}

const entries = ref<Entry[]>([]);
const loading = ref(false);

function format(value: string): string {
  return new Date(value).toLocaleString();
}

function icon(action: string): string {
  if (action.startsWith("user.login")) return "login";
  if (action.startsWith("user.")) return "person";
  if (action.startsWith("group.")) return "workspaces";
  if (action.startsWith("app.")) return "apps";
  if (action.startsWith("settings.")) return "settings";
  return "history";
}

async function load() {
  loading.value = true;
  try {
    entries.value = (await get<{ items: Entry[] }>("/v2/admin/audit-logs?limit=100")).items;
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    loading.value = false;
  }
}

onMounted(load);
</script>