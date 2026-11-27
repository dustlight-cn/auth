<template>
  <div>
    <div class="page-head"><div class="page-head__main"><div class="page-head__sub">{{ t("grants.subtitle") }}</div></div></div>
    <div class="card">
      <div v-if="loading" class="q-pa-lg row justify-center"><q-spinner color="primary" size="26px" /></div>
      <div v-else-if="!grants.length" class="empty">
        <div class="empty__icon"><q-icon name="key" size="26px" /></div>
        <div class="empty__title">{{ t("grants.empty") }}</div>
        <div class="empty__text">{{ t("grants.emptyHint") }}</div>
      </div>
      <div v-else class="rows">
        <div v-for="grant in grants" :key="grant.id" class="row">
          <div class="row__avatar">{{ grant.app_name.slice(0, 1).toUpperCase() }}</div>
          <div class="row__main">
            <div class="row__title">{{ grant.app_name }}</div>
            <div class="row__meta">{{ grant.client_id }} · {{ t("grants.grantedAt") }} {{ formatDate(grant.created_at) }}</div>
          </div>
          <div class="row__side">
            <span v-for="scope in grant.scopes" :key="scope" class="chip">{{ scope }}</span>
            <button class="btn btn--ghost" style="color: var(--danger)" @click="revoke(grant)">{{ t("grants.revoke") }}</button>
          </div>
        </div>
      </div>
    </div>
  </div>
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
  return value ? new Date(value).toLocaleDateString() : "-";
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