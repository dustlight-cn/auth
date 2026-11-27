<template>
  <div>
    <div class="page-head">
      <div class="page-head__main"><div class="page-head__sub">{{ t("audit.subtitle") }}</div></div>
      <div class="page-head__actions">
        <button class="btn btn--secondary" @click="load">{{ t("audit.refresh") }}</button>
      </div>
    </div>

    <div class="card">
      <div v-if="loading" class="q-pa-lg row justify-center"><q-spinner color="primary" size="26px" /></div>
      <div v-else-if="!entries.length" class="empty">
        <div class="empty__icon"><q-icon name="receipt_long" size="26px" /></div>
        <div class="empty__title">{{ t("audit.empty") }}</div>
      </div>
      <div v-else class="rows">
        <div v-for="entry in entries" :key="entry.id" class="row">
          <div class="row__avatar" style="background: #f3f4f6; color: var(--ink-500)">
            <q-icon :name="icon(entry.action)" size="17px" />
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
    </div>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { Notify } from "quasar";
import { get } from "../api";
import { t } from "../i18n";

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