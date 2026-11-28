<template>
  <AppPage>
    <OrgHeader :gid="gid" tab="settings" />

    <div v-if="!canManage" class="notice notice--info">{{ t("settings.onlyOwner") }}</div>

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
import { del, get, patch } from "../api";
import { refreshMe, selectGroup, session } from "../auth";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import InfoRow from "../components/InfoRow.vue";
import OrgHeader from "../components/OrgHeader.vue";

interface GroupDetail {
  name: string;
  description?: string | null;
  is_public: boolean;
}

const route = useRoute();
const router = useRouter();
const gid = computed(() => String(route.params.gid));
const busy = ref(false);
const form = reactive({ name: "", description: "", is_public: false });
const canManage = computed(() => session.currentGroup?.role === "owner" || session.user?.is_platform_admin === true);

onMounted(async () => {
  const group = session.user?.groups?.find((item) => item.gid === gid.value);
  if (group && session.currentGroup?.gid !== gid.value) selectGroup(group);
  form.name = session.currentGroup?.name ?? "";
  try {
    const detail = await get<GroupDetail>(`/v2/groups/${gid.value}`);
    form.name = detail.name;
    form.description = detail.description ?? "";
    form.is_public = detail.is_public;
  } catch {
    // keep what we have
  }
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
    Notify.create({ type: "negative", message: (error as Error).message });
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
      Notify.create({ type: "negative", message: (error as Error).message });
    }
  });
}
</script>