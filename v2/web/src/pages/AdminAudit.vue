<template>
  <q-page class="q-pa-md">
    <div class="row items-center q-mb-md">
      <div>
        <div class="text-h5">{{ t("audit.title") }}</div>
        <div class="text-caption text-grey-7">{{ t("audit.subtitle") }}</div>
      </div>
      <q-space />
      <q-btn flat no-caps icon="refresh" :label="t('audit.refresh')" @click="load" />
    </div>

    <q-card flat bordered>
      <q-list separator>
        <q-item v-if="loading"><q-item-section><q-spinner /></q-item-section></q-item>
        <q-item v-else-if="entries.length === 0"><q-item-section class="text-center text-grey-7">{{ t("audit.empty") }}</q-item-section></q-item>
        <q-item v-for="entry in entries" :key="entry.id">
          <q-item-section avatar>
            <q-icon :name="icon(entry.action)" color="primary" />
          </q-item-section>
          <q-item-section>
            <q-item-label>{{ entry.action }}</q-item-label>
            <q-item-label caption>
              {{ t("audit.actor") }}: {{ entry.actor_name || "—" }}
              <span v-if="entry.target_type"> · {{ entry.target_type }} {{ entry.target_id || "" }}</span>
              <span v-if="entry.group_id"> · group {{ entry.group_id }}</span>
            </q-item-label>
          </q-item-section>
          <q-item-section side class="text-caption text-grey-7">{{ format(entry.at) }}</q-item-section>
        </q-item>
      </q-list>
    </q-card>
  </q-page>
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
  return "history";
}

async function load() {
  loading.value = true;
  try {
    const result = await get<{ items: Entry[] }>("/v2/admin/audit-logs?limit=100");
    entries.value = result.items;
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    loading.value = false;
  }
}

onMounted(load);
</script>