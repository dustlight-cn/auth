<template>
  <q-page class="q-pa-md">
    <div class="text-h5">{{ t("settings.title") }}</div>
    <div class="text-caption text-grey-7 q-mb-md">{{ session.currentGroup?.name }} · {{ t("settings.subtitle") }}</div>

    <q-card v-if="canManage" flat bordered style="max-width: 640px">
      <q-card-section class="q-gutter-md">
        <q-input v-model="form.name" :label="t('group.name')" filled dense />
        <q-input v-model="form.description" :label="t('group.description')" filled dense />
        <q-toggle v-model="form.is_public" :label="t('settings.public')" />
      </q-card-section>
      <q-card-actions align="right">
        <q-btn color="primary" unelevated :label="t('common.save')" :loading="busy" @click="save" />
      </q-card-actions>
      <q-separator />
      <q-card-section>
        <div class="text-subtitle2 text-negative q-mb-sm">{{ t("settings.danger") }}</div>
        <q-btn outline color="negative" no-caps :label="t('settings.deleteGroup')" @click="removeGroup" />
      </q-card-section>
    </q-card>
    <q-banner v-else class="bg-orange-1 text-orange-9">{{ t("settings.onlyOwner") }}</q-banner>
  </q-page>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { useRouter } from "vue-router";
import { Dialog, Notify } from "quasar";
import { del, patch } from "../api";
import { refreshMe, session, signOut } from "../auth";
import { t } from "../i18n";

const router = useRouter();
const busy = ref(false);
const form = reactive({ name: "", description: "", is_public: false });
const canManage = computed(() => session.currentGroup?.role === "owner" || session.user?.is_platform_admin === true);

onMounted(() => {
  form.name = session.currentGroup?.name ?? "";
  form.description = "";
  form.is_public = false;
});

async function save() {
  if (!session.currentGroup) return;
  busy.value = true;
  try {
    await patch(`/v2/groups/${session.currentGroup.gid}`, {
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
  if (!session.currentGroup) return;
  Dialog.create({ title: t("settings.deleteGroup"), message: t("settings.deleteConfirm"), cancel: true, ok: t("common.delete") }).onOk(async () => {
    try {
      await del(`/v2/groups/${session.currentGroup!.gid}`);
      await refreshMe();
      Notify.create({ type: "positive", message: t("msg.deleted") });
      router.push("/");
    } catch (error) {
      Notify.create({ type: "negative", message: (error as Error).message });
    }
  });
}
</script>