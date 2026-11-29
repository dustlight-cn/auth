<template>
  <AppPage>
    <OrgHeader :gid="gid" tab="settings" />

    <div v-if="!canManage" class="notice notice--info">{{ t("settings.onlyOwner") }}</div>

    <SectionCard v-if="canManage" :title="t('group.logo')" :description="t('group.logoHint')">
      <div class="edit-logo">
        <div class="edit-logo__preview">
          <img v-if="logoUrl" :src="logoUrl" alt="" />
          <q-icon v-else name="image" size="22px" />
        </div>
        <div class="edit-logo__actions">
          <div class="cluster">
            <button class="btn btn--secondary" @click="logoFile?.click()">{{ t("group.uploadLogo") }}</button>
            <button v-if="logoUrl" class="btn btn--ghost" @click="removeLogo">{{ t("group.removeLogo") }}</button>
          </div>
          <input ref="logoFile" type="file" accept="image/png,image/jpeg,image/webp" hidden @change="onLogo" />
        </div>
      </div>
    </SectionCard>

    <SectionCard v-if="canManage" :title="t('settings.general')" :description="t('settings.generalHint')">
      <div class="field__grid">
        <div class="field">
          <label class="field__label">{{ t("group.name") }}</label>
          <input v-model="form.name" class="input" />
        </div>
        <div class="field">
          <label class="field__label">{{ t("group.description") }}</label>
          <input v-model="form.description" class="input" />
        </div>
      </div>
      <q-toggle v-model="form.is_public" :label="t('settings.public')" dense />
      <template #footer>
        <button class="btn btn--primary" :disabled="busy" @click="save">{{ t("common.save") }}</button>
      </template>
    </SectionCard>

    <SectionCard v-if="canManage" danger :title="t('settings.danger')" :description="t('settings.dangerHint')">
      <InfoRow icon="delete_forever" :label="t('settings.deleteGroup')" :value="t('settings.deleteHint')">
        <template #action>
          <button class="btn btn--danger" @click="removeGroup">{{ t("common.delete") }}</button>
        </template>
      </InfoRow>
    </SectionCard>
  </AppPage>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { Dialog, Notify } from "quasar";
import { del, get, patch, upload } from "../api";
import { refreshMe, selectGroup, session } from "../auth";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import InfoRow from "../components/InfoRow.vue";
import OrgHeader from "../components/OrgHeader.vue";
import { showError } from "../errors";

interface GroupDetail {
  name: string;
  description?: string | null;
  is_public: boolean;
  logo?: string | null;
}

const route = useRoute();
const router = useRouter();
const gid = computed(() => String(route.params.gid));
const busy = ref(false);
const form = reactive({ name: "", description: "", is_public: false });
const logoFile = ref<HTMLInputElement | null>(null);
const groupDetail = ref<GroupDetail | null>(null);

async function loadDetail() {
  try {
    const detail = await get<GroupDetail>(`/v2/groups/${gid.value}`);
    groupDetail.value = detail;
    form.name = detail.name;
    form.description = detail.description ?? "";
    form.is_public = detail.is_public;
  } catch {
    // keep what we have
  }
}
const logoVersion = ref(Date.now());
const logoUrl = computed(() => {
  const base = groupDetail.value?.logo;
  return base ? `${base}?v=${logoVersion.value}` : "";
});

async function onLogo(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  try {
    await upload(`/v2/groups/${gid.value}/logo`, file);
    logoVersion.value = Date.now();
    await loadDetail();
    await refreshMe();
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    showError(error);
  }
}

async function removeLogo() {
  try {
    await del(`/v2/groups/${gid.value}/logo`);
    logoVersion.value = Date.now();
    await loadDetail();
    await refreshMe();
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    showError(error);
  }
}

const canManage = computed(() => session.currentGroup?.role === "owner" || session.user?.is_platform_admin === true);

onMounted(async () => {
  const group = session.user?.groups?.find((item) => item.gid === gid.value);
  if (group && session.currentGroup?.gid !== gid.value) selectGroup(group);
  form.name = session.currentGroup?.name ?? "";
  await loadDetail();
});

async function save() {
  busy.value = true;
  try {
    await patch(`/v2/groups/${gid.value}`, {
      name: form.name.trim(),
      description: form.description.trim(),
      is_public: form.is_public,
    });
    await refreshMe();
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    showError(error);
  } finally {
    busy.value = false;
  }
}

function removeGroup() {
  Dialog.create({ title: t("settings.deleteGroup"), message: t("settings.deleteConfirm"), cancel: true, ok: t("common.delete") }).onOk(async () => {
    try {
      await del(`/v2/groups/${gid.value}`);
      await refreshMe();
      Notify.create({ type: "positive", message: t("msg.deleted") });
      router.push("/organizations");
    } catch (error) {
      showError(error);
    }
  });
}
</script>