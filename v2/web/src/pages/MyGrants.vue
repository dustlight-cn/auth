<template>
  <AppPage :title="t('grants.title')" :subtitle="t('grants.subtitle')">
    <template #actions>
      <button class="btn btn--secondary" :disabled="loading" @click="load">
        <q-icon name="refresh" size="18px" />{{ t("common.refresh") }}
      </button>
    </template>

    <SectionCard>
      <div v-if="loading" class="row justify-center q-pa-lg"><q-spinner color="primary" size="26px" /></div>
      <EmptyState v-else-if="!grants.length" icon="key" :title="t('grants.empty')" :text="t('grants.emptyHint')" />
      <div v-else class="rows">
        <div v-for="grant in grants" :key="grant.id" class="row">
          <div class="row__avatar">
            <img v-if="grant.aid" :src="`/v2/apps/${grant.aid}/logo`" alt="" @error="hideLogo(grant)" />
            <span v-else>{{ grant.app_name.slice(0, 1).toUpperCase() }}</span>
          </div>
          <div class="row__main">
            <div class="row__title">{{ grant.app_name }}</div>
            <div class="row__meta">
              {{ grant.client_id }}
              <span> · {{ t("grants.grantedAt") }} {{ formatDate(grant.created_at) }}</span>
              <span v-if="grant.last_used_at"> · {{ t("grants.lastUsed") }} {{ formatDate(grant.last_used_at) }}</span>
            </div>
            <div class="chip-select chip-select--tight">
              <span v-for="scope in visibleScopes(grant)" :key="scope" class="chip">{{ scope }}</span>
              <span v-if="grant.scopes.length > 3" class="chip chip--muted">+{{ grant.scopes.length - 3 }}</span>
            </div>
          </div>
          <div class="row__side">
            <button class="btn btn--text text-danger" @click="revoke(grant)">
              <q-icon name="link_off" size="16px" />{{ t("grants.revoke") }}
            </button>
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
import { showError } from "../errors";

interface Grant {
  id: string;
  aid?: string | null;
  app_name: string;
  client_id: string;
  scopes: string[];
  created_at?: string;
  last_used_at?: string | null;
  logo_hidden?: boolean;
}

const grants = ref<Grant[]>([]);
const loading = ref(false);

function formatDate(value?: string | null): string {
  return value ? new Date(value).toLocaleDateString() : "\u2014";
}

function visibleScopes(grant: Grant): string[] {
  return grant.scopes.slice(0, 3);
}

function hideLogo(grant: Grant) {
  grant.logo_hidden = true;
  grant.aid = null;
}

async function load() {
  loading.value = true;
  try {
    grants.value = await get<Grant[]>("/v2/me/grants");
  } catch (error) {
    showError(error);
  } finally {
    loading.value = false;
  }
}

function revoke(grant: Grant) {
  Dialog.create({
    title: t("grants.revoke"),
    message: t("grants.revokeConfirmNamed", { name: grant.app_name }),
    cancel: true,
    ok: t("grants.revoke"),
  }).onOk(async () => {
    try {
      await del(`/v2/me/grants/${grant.id}`);
      Notify.create({ type: "positive", message: t("grants.revoked") });
      await load();
    } catch (error) {
      showError(error);
    }
  });
}

onMounted(load);
</script>

