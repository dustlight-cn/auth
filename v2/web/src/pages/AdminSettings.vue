<template>
  <AppPage :title="t('settings.platformTitle')" :subtitle="t('settings.platformSubtitle')">
    <SectionCard :title="t('settings.platformTitle')" :description="t('settings.platformHint')">
      <div v-if="!loaded" class="row justify-center q-pa-lg"><q-spinner color="primary" size="26px" /></div>
      <div v-else class="stack--tight">
        <div class="field">
          <label class="field__label">{{ t("settings.siteName") }}</label>
          <input v-model="form.site_name" class="input" />
        </div>
        <div class="field">
          <label class="field__label">{{ t("settings.passwordMinLength") }}</label>
          <input v-model.number="form.password_min_length" class="input input--short" type="number" min="6" max="72" />
        </div>
        <div class="split">
          <div class="grow">
            <div class="info-row__label">{{ t("settings.allowRegistration") }}</div>
            <div class="info-row__value">{{ t("settings.allowRegistrationHint") }}</div>
          </div>
          <q-toggle v-model="form.allow_registration" dense />
        </div>
        <div class="split">
          <div class="grow">
            <div class="info-row__label">{{ t("settings.captchaEnabled") }}</div>
            <div class="info-row__value">{{ t("settings.captchaHint") }}</div>
          </div>
          <q-toggle v-model="form.captcha_enabled" dense />
        </div>
      </div>
      <template #footer>
        <button class="btn btn--primary" :disabled="busy" @click="save">{{ t("common.save") }}</button>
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
import { onMounted, reactive, ref } from "vue";
import { Notify } from "quasar";
import { del, get, patch, upload } from "../api";
import { loadPublicConfig, publicConfig } from "../auth";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";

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

async function onIcon(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  try {
    await upload("/v2/admin/site-icon", file);
    await loadPublicConfig();
    iconVersion.value = Date.now();
    iconUrl.value = `${publicConfig.site_icon}?v=${iconVersion.value}`;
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

onMounted(load);
</script>