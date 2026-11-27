<template>
  <div>
    <OrgHeader :gid="gid" tab="settings" />

    <div v-if="canManage" class="card q-mb-lg" style="max-width: 720px">
      <div class="card__head"><div><div class="card__title">{{ t("settings.general") }}</div><div class="card__desc">{{ t("settings.generalHint") }}</div></div></div>
      <div class="card__body field__grid">
        <div class="field"><div class="field__label">{{ t("group.name") }}</div><input v-model="form.name" class="input" /></div>
        <div class="field"><div class="field__label">{{ t("group.description") }}</div><input v-model="form.description" class="input" /></div>
        <q-toggle v-model="form.is_public" :label="t('settings.public')" dense />
      </div>
      <div class="card__foot"><button class="btn btn--primary" :disabled="busy" @click="save">{{ t("common.save") }}</button></div>
    </div>
    <div v-else class="notice notice--info" style="max-width: 720px">{{ t("settings.onlyOwner") }}</div>

    <div v-if="canManage" class="card card--danger" style="max-width: 720px">
      <div class="card__head"><div><div class="card__title">{{ t("settings.danger") }}</div><div class="card__desc">{{ t("settings.dangerHint") }}</div></div></div>
      <div class="card__body row items-center" style="gap: 16px">
        <div style="flex: 1">
          <div class="row__title">{{ t("settings.deleteGroup") }}</div>
          <div class="row__meta">{{ t("settings.deleteHint") }}</div>
        </div>
        <button class="btn btn--danger" @click="removeGroup">{{ t("common.delete") }}</button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { useRouter } from "vue-router";
import { Dialog, Notify } from "quasar";
import { del, get, patch } from "../api";
import { useRoute } from "vue-router";
import { refreshMe, selectGroup, session } from "../auth";
import OrgHeader from "../components/OrgHeader.vue";
import { t } from "../i18n";

interface GroupDetail {
  name: string;
  description?: string | null;
  is_public: boolean;
}

const router = useRouter();
const route = useRoute();
const gid = computed(() => String(route.params.gid));
const busy = ref(false);
const form = reactive({ name: "", description: "", is_public: false });
const canManage = computed(() => session.currentGroup?.role === "owner" || session.user?.is_platform_admin === true);

onMounted(async () => {
  const group = session.user?.groups?.find((g) => g.gid === gid.value);
  if (group && session.currentGroup?.gid !== gid.value) selectGroup(group);
  form.name = session.currentGroup?.name ?? "";
  try {
    const detail = await get<GroupDetail>(`/v2/groups/${gid.value}`);
    form.name = detail.name;
    form.description = detail.description ?? "";
    form.is_public = detail.is_public;
  } catch {
    // keep the values we already have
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