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

        <div class="field">
          <label class="field__label">{{ t("settings.captchaMode") }}</label>
          <SegmentedControl v-model="form.captcha_mode" :items="captchaModeOptions" />
          <span class="field__hint">{{ t("settings.captchaModeHint") }}</span>
        </div>
        <template v-if="form.captcha_mode === 'recaptcha'">
          <div class="field">
            <label class="field__label">{{ t("settings.recaptchaSiteKey") }}</label>
            <input v-model="form.recaptcha_site_key" class="input" autocomplete="off" spellcheck="false" placeholder="6Lc..." />
          </div>
          <div class="field">
            <label class="field__label">{{ t("settings.recaptchaSecret") }}</label>
            <input
              v-model="form.recaptcha_secret"
              class="input"
              type="password"
              autocomplete="new-password"
              :placeholder="secretPlaceholder"
            />
            <span class="field__hint">{{ t("settings.recaptchaHint") }}</span>
          </div>
        </template>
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


    <SectionCard :title="t('settings.sectionMail')" :description="t('settings.mailHint')">
      <div class="stack--tight">
        <div class="field">
          <label class="field__label">{{ t("settings.mailMode") }}</label>
          <SegmentedControl v-model="form.mail_mode" :items="mailModeOptions" />
        </div>
        <template v-if="form.mail_mode === 'smtp'">
          <div class="field">
            <label class="field__label">{{ t("settings.mailFrom") }}</label>
            <input v-model="form.mail_from" class="input" placeholder="Dustlight <noreply@example.com>" />
          </div>
          <div class="field__grid">
            <div class="field">
              <label class="field__label">{{ t("settings.smtpHost") }}</label>
              <input v-model="form.smtp_host" class="input" placeholder="smtp.exmail.qq.com" />
            </div>
            <div class="field">
              <label class="field__label">{{ t("settings.smtpPort") }}</label>
              <input v-model.number="form.smtp_port" class="input input--short" type="number" min="1" max="65535" />
            </div>
          </div>
          <div class="field">
            <label class="field__label">{{ t("settings.smtpSecurity") }}</label>
            <SegmentedControl v-model="form.smtp_security" :items="smtpSecurityOptions" />
          </div>
          <div class="field">
            <label class="field__label">{{ t("settings.smtpUser") }}</label>
            <input v-model="form.smtp_username" class="input" autocomplete="off" spellcheck="false" />
          </div>
          <div class="field">
            <label class="field__label">{{ t("settings.smtpPassword") }}</label>
            <input
              v-model="form.smtp_password"
              class="input"
              type="password"
              autocomplete="new-password"
              :placeholder="smtpPlaceholder"
            />
          </div>
        </template>
        <div class="cluster">
          <div class="field grow">
            <label class="field__label">{{ t("settings.testMailTo") }}</label>
            <input v-model="testTo" class="input" placeholder="you@example.com" autocomplete="off" />
          </div>
          <button class="btn btn--secondary" :disabled="testing" @click="sendTestMail">{{ t("settings.testMail") }}</button>
        </div>
      </div>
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
import { del, get, patch, post, upload } from "../api";
import { loadPublicConfig, publicConfig } from "../auth";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import SegmentedControl from "../components/SegmentedControl.vue";
import { showError } from "../errors";

interface Settings {
  site_name: string;
  allow_registration: boolean;
  captcha_enabled: boolean;
  captcha_mode: string;
  mail_mode: "log" | "smtp";
  mail_from: string;
  smtp_host: string;
  smtp_port: number;
  smtp_security: "tls" | "starttls" | "none";
  smtp_username: string;
  smtp_password: string;
  smtp_password_set: boolean;
  recaptcha_site_key: string;
  recaptcha_secret: string;
  recaptcha_secret_set: boolean;
  password_min_length: number;
}

const loaded = ref(false);
const busy = ref(false);
const iconInput = ref<HTMLInputElement | null>(null);
const iconVersion = ref(Date.now());
const iconUrl = ref("");
const form = reactive<Settings>({
  site_name: "",
  allow_registration: true,
  captcha_enabled: false,
  captcha_mode: "builtin",
  mail_mode: "log",
  mail_from: "",
  smtp_host: "",
  smtp_port: 465,
  smtp_security: "tls",
  smtp_username: "",
  smtp_password: "",
  smtp_password_set: false,
  recaptcha_site_key: "",
  recaptcha_secret: "",
  recaptcha_secret_set: false,
  password_min_length: 8,
});
const original = ref<Settings | null>(null);

const dirty = computed(() => {
  if (!original.value) return false;
  return (
    form.site_name !== original.value.site_name ||
    form.allow_registration !== original.value.allow_registration ||
    form.captcha_enabled !== original.value.captcha_enabled ||
    form.captcha_mode !== original.value.captcha_mode ||
    form.recaptcha_site_key !== original.value.recaptcha_site_key ||
    form.recaptcha_secret !== "" ||
    form.mail_mode !== original.value.mail_mode ||
    form.mail_from !== original.value.mail_from ||
    form.smtp_host !== original.value.smtp_host ||
    Number(form.smtp_port) !== Number(original.value.smtp_port) ||
    form.smtp_security !== original.value.smtp_security ||
    form.smtp_username !== original.value.smtp_username ||
    form.smtp_password !== "" ||
    Number(form.password_min_length) !== Number(original.value.password_min_length)
  );
});

const captchaModeOptions = computed(() => [
  { value: "builtin", label: t("settings.captchaModeBuiltin") },
  { value: "recaptcha", label: "Google reCAPTCHA" },
]);

const mailModeOptions = computed(() => [
  { value: "log", label: t("settings.mailModeLog") },
  { value: "smtp", label: "SMTP" },
]);

const smtpSecurityOptions = [
  { value: "tls", label: "TLS (465)" },
  { value: "starttls", label: "STARTTLS (587)" },
  { value: "none", label: "None" },
];

const smtpPlaceholder = computed(() =>
  form.smtp_password_set ? t("settings.smtpPasswordSet") : t("settings.smtpPasswordEmpty"),
);

const secretPlaceholder = computed(() =>
  form.recaptcha_secret_set ? t("settings.recaptchaSecretSet") : t("settings.recaptchaSecretEmpty"),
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
    const payload: Record<string, unknown> = { ...form };
    if (form.recaptcha_secret === "") delete payload.recaptcha_secret;
    if (form.smtp_password === "") delete payload.smtp_password;
    delete payload.recaptcha_secret_set;
    delete payload.smtp_password_set;
    delete payload.mail_mode_saved;
    await patch("/v2/admin/settings", payload);
    await load();
    await loadPublicConfig();
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    showError(error);
  } finally {
    busy.value = false;
  }
}

const testTo = ref("");
const testing = ref(false);

async function sendTestMail() {
  const to = testTo.value.trim();
  if (!to) return;
  testing.value = true;
  try {
    await post("/v2/admin/mail/test", { to });
    Notify.create({ type: "positive", message: t("settings.testMailSent") });
  } catch (error) {
    showError(error);
  } finally {
    testing.value = false;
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