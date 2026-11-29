<template>
  <AppPage :title="t('settings.platformTitle')" :subtitle="t('settings.platformSubtitle')">
    <SectionCard :title="t('settings.sectionSite')" :description="t('settings.platformHint')">
      <div v-if="!loaded" class="row justify-center q-pa-lg"><q-spinner color="primary" size="26px" /></div>
      <div v-else class="stack--tight">
        <div class="field">
          <label class="field__label">{{ t("settings.siteName") }}</label>
          <input v-model="form.site_name" class="input" />
        </div>
        <div class="field">
          <label class="field__label">{{ t("settings.passwordMinLength") }}</label>
          <input v-model.number="form.password_min_length" class="input input--short" type="number" min="6" max="72" />
          <span class="field__hint">{{ t("settings.passwordMinLengthHint") }}</span>
        </div>

        <div class="setting-row">
          <div class="grow">
            <div class="info-row__label">{{ t("settings.captchaMode") }}</div>
            <div class="info-row__value">{{ captchaModeLabel }}</div>
          </div>
          <span class="chip">{{ publicConfig.captcha_mode === "recaptcha" ? "reCAPTCHA" : "builtin" }}</span>
        </div>
        <div class="setting-row">
          <div class="grow">
            <div class="info-row__label">{{ t("settings.allowRegistration") }}</div>
            <div class="info-row__value">{{ t("settings.allowRegistrationHint") }}</div>
          </div>
          <q-toggle v-model="form.allow_registration" dense />
        </div>
        <div class="setting-row">
          <div class="grow">
            <div class="info-row__label">{{ t("settings.captchaEnabled") }}</div>
            <div class="info-row__value">{{ t("settings.captchaHint") }}</div>
          </div>
          <q-toggle v-model="form.captcha_enabled" dense />
        </div>
      </div>
      <template #footer>
        <span v-if="dirty" class="field__hint grow">{{ t("settings.unsaved") }}</span>
        <button class="btn btn--ghost" :disabled="busy || !dirty" @click="reset">{{ t("settings.reset") }}</button>
        <button class="btn btn--primary" :disabled="busy || !dirty" @click="save">{{ t("common.save") }}</button>
      </template>
    </SectionCard>

    <SectionCard :title="t('settings.siteIcon')" :description="t('settings.siteIconHint')">
      <div class="cluster">
        <div class="row__avatar">
          <img v-if="iconUrl" :src="iconUrl" alt="" />
          <q-icon v-else name="image" size="18px" />
        </div>
        <button class="btn btn--secondary" @click="iconInput?.click()">{{ t("account.upload") }}</button>
        <button v-if="iconUrl" class="btn btn--ghost" @click="removeIcon">{{ t("account.remove") }}</button>
        <input ref="iconInput" type="file" accept="image/png,image/jpeg,image/webp" hidden @change="onIcon" />
      </div>
    </SectionCard>
  </AppPage>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { Notify } from "quasar";
import { del, get, patch, upload } from "../api";
import { loadPublicConfig, publicConfig } from "../auth";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import { showError } from "../errors";

interface Settings {
  site_name: string;
  allow_registration: boolean;
  captcha_enabled: boolean;
  password_min_length: number;
}

const loaded = ref(false);
const busy = ref(false);
const iconInput = ref<HTMLInputElement | null>(null);
const iconVersion = ref(Date.now());
const iconUrl = ref("");
const form = reactive<Settings>({ site_name: "", allow_registration: true, captcha_enabled: false, password_min_length: 8 });
const original = ref<Settings | null>(null);

const dirty = computed(() => {
  if (!original.value) return false;
  return (
    form.site_name !== original.value.site_name ||
    form.allow_registration !== original.value.allow_registration ||
    form.captcha_enabled !== original.value.captcha_enabled ||
    Number(form.password_min_length) !== Number(original.value.password_min_length)
  );
});

const captchaModeLabel = computed(() =>
  publicConfig.captcha_mode === "recaptcha"
    ? t("settings.captchaModeRecaptcha")
    : publicConfig.captcha_mode === "builtin"
      ? t("settings.captchaModeBuiltin")
      : t("settings.captchaModeOff"),
);

function reset() {
  if (original.value) Object.assign(form, original.value);
}

async function load() {
  try {
    const payload = await get<Settings>("/v2/admin/settings");
    Object.assign(form, payload);
    original.value = { ...payload };
    await loadPublicConfig();
    iconUrl.value = publicConfig.site_icon;
    loaded.value = true;
  } catch (error) {
    showError(error);
  }
}

async function save() {
  busy.value = true;
  try {
    await patch("/v2/admin/settings", { ...form });
    original.value = { ...form };
    await loadPublicConfig();
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    showError(error);
  } finally {
    busy.value = false;
  }
}

async function onIcon(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  try {
    await upload("/v2/admin/site-icon", file);
    await loadPublicConfig(true);
    iconUrl.value = publicConfig.site_icon;
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    showError(error);
  }
}

async function removeIcon() {
  try {
    await del("/v2/admin/site-icon");
    iconUrl.value = "";
    await loadPublicConfig(true);
  } catch (error) {
    showError(error);
  }
}

onMounted(load);
</script>