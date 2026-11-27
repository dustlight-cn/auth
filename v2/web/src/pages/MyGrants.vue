<template>
  <q-page class="q-pa-md">
    <div class="text-h5">{{ t("grants.title") }}</div>
    <div class="text-caption text-grey-7 q-mb-md">{{ t("grants.subtitle") }}</div>

    <q-card flat bordered style="max-width: 760px">
      <q-list separator>
        <q-item v-if="loading"><q-item-section><q-spinner /></q-item-section></q-item>
        <q-item v-else-if="grants.length === 0"><q-item-section class="text-grey-7 text-center">{{ t("grants.empty") }}</q-item-section></q-item>
        <q-item v-for="grant in grants" :key="grant.id">
          <q-item-section avatar><q-avatar rounded color="grey-2" text-color="primary" icon="apps" /></q-item-section>
          <q-item-section>
            <q-item-label>{{ grant.app_name }}</q-item-label>
            <q-item-label caption>{{ grant.client_id }} · {{ grant.scopes.join(" ") }}</q-item-label>
            <q-item-label caption>{{ t("grants.grantedAt") }}: {{ formatDate(grant.created_at) }}</q-item-label>
          </q-item-section>
          <q-item-section side>
            <q-btn flat dense color="negative" no-caps :label="t('grants.revoke')" @click="revoke(grant)" />
          </q-item-section>
        </q-item>
      </q-list>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { Dialog, Notify } from "quasar";
import { del, get } from "../api";
import { t } from "../i18n";

interface Grant {
  id: string;
  app_name: string;
  client_id: string;
  scopes: string[];
  created_at?: string;
}

const grants = ref<Grant[]>([]);
const loading = ref(false);

function formatDate(value?: string): string {
  return value ? new Date(value).toLocaleString() : "-";
}

async function load() {
  loading.value = true;
  try {
    grants.value = await get<Grant[]>("/v2/me/grants");
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    loading.value = false;
  }
}

function revoke(grant: Grant) {
  Dialog.create({ title: t("grants.revoke"), message: t("grants.revokeConfirm"), cancel: true, ok: t("grants.revoke") }).onOk(async () => {
    try {
      await del(`/v2/me/grants/${grant.id}`);
      await load();
    } catch (error) {
      Notify.create({ type: "negative", message: (error as Error).message });
    }
  });
}

onMounted(load);
</script>