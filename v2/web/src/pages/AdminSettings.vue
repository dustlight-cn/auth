<template>
  <div>
    <div class="page-head"><div class="page-head__main"><div class="page-head__sub">{{ t("settings.platformSubtitle") }}</div></div></div>

    <div class="card" style="max-width: 640px">
      <div class="card__head"><div><div class="card__title">{{ t("settings.platformTitle") }}</div><div class="card__desc">{{ t("settings.platformHint") }}</div></div></div>
      <div v-if="!loaded" class="q-pa-lg row justify-center"><q-spinner color="primary" size="26px" /></div>
      <div v-else class="card__body field__grid">
        <div class="field"><div class="field__label">{{ t("settings.siteName") }}</div><input v-model="form.site_name" class="input" /></div>
        <div class="field">
          <div class="field__label">{{ t("settings.siteIcon") }}</div>
          <div class="row items-center" style="gap: 12px">
            <div class="row__avatar" style="border-radius: 10px; background: #fff; border: 1px solid var(--border)">
              <img v-if="iconUrl" :src="iconUrl" />
              <q-icon v-else name="image" size="18px" />
            </div>
            <button class="btn btn--secondary" @click="iconInput?.click()">{{ t("account.upload") }}</button>
            <button v-if="iconUrl" class="btn btn--ghost" @click="removeIcon">{{ t("account.remove") }}</button>
            <input ref="iconInput" type="file" accept="image/png,image/jpeg,image/webp" style="display: none" @change="onIcon" />
          </div>
          <div class="field__hint">{{ t("settings.siteIconHint") }}</div>
        </div>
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
import { del, get, patch, upload } from "../api";
import { loadPublicConfig, publicConfig } from "../auth";
import { t } from "../i18n";

interface Settings {
  site_name: string;
  allow_registration: boolean;
  captcha_enabled: boolean;
  password_min_length: number;
}

const loaded = ref(false);
const iconInput = ref<HTMLInputElement | null>(null);
const iconVersion = ref(Date.now());
const iconUrl = ref("");
const busy = ref(false);
const form = reactive<Settings>({ site_name: "", allow_registration: true, captcha_enabled: false, password_min_length: 8 });

async function load() {
  try {
    Object.assign(form, await get<Settings>("/v2/admin/settings"));
    await loadPublicConfig();
    iconUrl.value = publicConfig.site_icon ? `${publicConfig.site_icon}?v=${iconVersion.value}` : "";
    loaded.value = true;
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

async function onIcon(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  try {
    await upload("/v2/admin/site-icon", file);
    await loadPublicConfig();
    iconVersion.value = Date.now();
    iconUrl.value = `/v2/site/icon?v=${iconVersion.value}`;
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

async function removeIcon() {
  try {
    await del("/v2/admin/site-icon");
    iconUrl.value = "";
    await loadPublicConfig();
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