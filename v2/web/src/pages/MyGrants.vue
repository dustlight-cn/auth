<template>
  <AppPage :title="t('grants.title')" :subtitle="t('grants.subtitle')">
    <SectionCard>
      <div v-if="loading" class="row justify-center q-pa-lg"><q-spinner color="primary" size="26px" /></div>
      <EmptyState v-else-if="!grants.length" icon="key" :title="t('grants.empty')" :text="t('grants.emptyHint')" />
      <div v-else class="rows">
        <div v-for="grant in grants" :key="grant.id" class="row">
          <div class="row__avatar">{{ grant.app_name.slice(0, 1).toUpperCase() }}</div>
          <div class="row__main">
            <div class="row__title">{{ grant.app_name }}</div>
            <div class="row__meta">{{ grant.client_id }} · {{ t("grants.grantedAt") }} {{ formatDate(grant.created_at) }}</div>
          </div>
          <div class="row__side">
            <span v-for="scope in grant.scopes" :key="scope" class="chip">{{ scope }}</span>
            <button class="btn btn--text text-danger" @click="revoke(grant)">{{ t("grants.revoke") }}</button>
          </div>
        </div>
      </div>
    </SectionCard>
  </AppPage>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { Dialog, Notify } from "quasar";
import { del, get } from "../api";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import EmptyState from "../components/EmptyState.vue";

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