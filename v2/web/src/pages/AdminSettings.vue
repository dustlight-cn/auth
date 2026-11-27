<template>
  <q-page class="q-pa-md">
    <div class="text-h5">{{ t("settings.platformTitle") }}</div>
    <div class="text-caption text-grey-7 q-mb-md">{{ t("settings.platformSubtitle") }}</div>

    <q-card v-if="loaded" flat bordered style="max-width: 640px">
      <q-card-section class="q-gutter-md">
        <q-input v-model="form.site_name" :label="t('settings.siteName')" filled dense />
        <q-toggle v-model="form.allow_registration" :label="t('settings.allowRegistration')" />
        <q-toggle v-model="form.captcha_enabled" :label="t('settings.captchaEnabled')" />
        <q-input
          v-model.number="form.password_min_length"
          :label="t('settings.passwordMinLength')"
          type="number"
          filled
          dense
          :min="6"
          :max="72"
        />
      </q-card-section>
      <q-card-actions align="right">
        <q-btn color="primary" unelevated :label="t('common.save')" :loading="busy" @click="save" />
      </q-card-actions>
    </q-card>
    <div v-else class="row justify-center q-pa-lg"><q-spinner color="primary" size="32px" /></div>
  </q-page>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from "vue";
import { Notify } from "quasar";
import { get, patch } from "../api";
import { loadPublicConfig } from "../auth";
import { t } from "../i18n";

interface Settings {
  site_name: string;
  allow_registration: boolean;
  captcha_enabled: boolean;
  password_min_length: number;
}

const loaded = ref(false);
const busy = ref(false);
const form = reactive<Settings>({
  site_name: "",
  allow_registration: true,
  captcha_enabled: false,
  password_min_length: 8,
});

async function load() {
  try {
    const settings = await get<Settings>("/v2/admin/settings");
    Object.assign(form, settings);
    loaded.value = true;
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

async function save() {
  busy.value = true;
  try {
    await patch("/v2/admin/settings", { ...form });
    await loadPublicConfig();
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busy.value = false;
  }
}

onMounted(load);
</script>