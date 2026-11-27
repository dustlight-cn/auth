<template>
  <div>
    <div class="page-head"><div class="page-head__main"><div class="page-head__sub">{{ t("settings.platformSubtitle") }}</div></div></div>

    <div class="card" style="max-width: 640px">
      <div class="card__head"><div><div class="card__title">{{ t("settings.platformTitle") }}</div><div class="card__desc">{{ t("settings.platformHint") }}</div></div></div>
      <div v-if="!loaded" class="q-pa-lg row justify-center"><q-spinner color="primary" size="26px" /></div>
      <div v-else class="card__body field__grid">
        <div class="field"><div class="field__label">{{ t("settings.siteName") }}</div><input v-model="form.site_name" class="input" /></div>
        <div class="field">
          <div class="row items-center" style="gap: 12px">
            <div style="flex: 1"><div class="row__title">{{ t("settings.allowRegistration") }}</div><div class="row__meta">{{ t("settings.allowRegistrationHint") }}</div></div>
            <q-toggle v-model="form.allow_registration" dense />
          </div>
        </div>
        <div class="field">
          <div class="row items-center" style="gap: 12px">
            <div style="flex: 1"><div class="row__title">{{ t("settings.captchaEnabled") }}</div><div class="row__meta">{{ t("settings.captchaHint") }}</div></div>
            <q-toggle v-model="form.captcha_enabled" dense />
          </div>
        </div>
        <div class="field" style="max-width: 220px"><div class="field__label">{{ t("settings.passwordMinLength") }}</div><input v-model.number="form.password_min_length" class="input" type="number" min="6" max="72" /></div>
      </div>
      <div class="card__foot"><button class="btn btn--primary" :disabled="busy" @click="save">{{ t("common.save") }}</button></div>
    </div>
  </div>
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
const form = reactive<Settings>({ site_name: "", allow_registration: true, captcha_enabled: false, password_min_length: 8 });

async function load() {
  try {
    Object.assign(form, await get<Settings>("/v2/admin/settings"));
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