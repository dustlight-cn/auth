<template>
  <div class="g-auth">
    <div class="g-auth__card">
      <div class="g-auth__brand">
        <img v-if="publicConfig.site_icon" :src="publicConfig.site_icon" class="auth-icon" alt="" />
        <Logo v-else :size="40" />
        <h1 class="g-auth__title">{{ t("login.title") }}</h1>
        <p class="g-auth__sub">{{ t("login.googleSub") }}</p>
      </div>

      <div v-if="expired" class="notice notice--warning">{{ t("err.expiredBanner") }}</div>

      <form class="g-auth__form" @submit.prevent="submit">
        <input v-model="account" class="input auth-input" autocomplete="username" :placeholder="t('login.accountPlaceholder')" />
        <input v-model="password" class="input auth-input" type="password" autocomplete="current-password" :placeholder="t('login.password')" />
        <div v-if="publicConfig.captcha_mode === 'recaptcha'" ref="recaptchaEl" class="recaptcha-box"></div>
        <div v-else-if="publicConfig.captcha_enabled" class="cluster">
          <img :src="captchaSvg" class="captcha-img" :title="t('captcha.refresh')" alt="" @click="refreshCaptcha" />
          <input v-model="captchaCode" class="input auth-input grow" :placeholder="t('captcha.label')" />
        </div>
        <div class="auth-actions">
          <router-link to="/forgot-password">{{ t("login.forgot") }}</router-link>
          <button class="btn btn--primary" :disabled="busy">
            {{ busy ? t("common.loading") : t("login.submit") }}
          </button>
        </div>
      </form>

      <div class="auth-links auth-links--start">
        <span>{{ t("login.noAccount") }}</span>
        <router-link to="/register">{{ t("login.register") }}</router-link>
      </div>
    </div>
    <div class="g-auth__foot">{{ t("auth.foot") }}</div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { Notify } from "quasar";
import { ApiError, get } from "../api";
import { login, loadPublicConfig, publicConfig } from "../auth";
import { t } from "../i18n";
import Logo from "../components/Logo.vue";
import { showError } from "../errors";
import { loadRecaptcha, recaptchaToken, renderRecaptcha, resetRecaptcha } from "../recaptcha";

const router = useRouter();
const route = useRoute();
const expired = computed(() => route.query.reason === "expired");
const account = ref("");
const password = ref("");
const busy = ref(false);
const captchaId = ref("");
const captchaSvg = ref("");
const captchaCode = ref("");
const recaptchaEl = ref<HTMLElement | null>(null);
let recaptchaWidget: number | null = null;

onMounted(async () => {
  if (publicConfig.captcha_mode !== "recaptcha") return;
  try {
    await loadRecaptcha();
    if (recaptchaEl.value) {
      recaptchaWidget = renderRecaptcha(recaptchaEl.value, publicConfig.recaptcha_site_key);
    }
  } catch (error) {
    showError(error);
  }
});

async function refreshCaptcha() {
  try {
    const captcha = await get<{ id: string; svg: string; code?: string }>("/v2/auth/captcha");
    captchaId.value = captcha.id;
    captchaSvg.value = `data:image/svg+xml;utf8,${encodeURIComponent(captcha.svg)}`;
    captchaCode.value = captcha.code ?? "";
  } catch {
    captchaSvg.value = "";
  }
}

async function submit() {
  if (!account.value || !password.value) {
    Notify.create({ type: "warning", message: t("login.fillAll") });
    return;
  }
  busy.value = true;
  try {
    const answer =
      publicConfig.captcha_mode === "recaptcha"
        ? { id: "", code: recaptchaToken(recaptchaWidget) }
        : publicConfig.captcha_enabled
          ? { id: captchaId.value, code: captchaCode.value }
          : undefined;
    if (answer && !answer.code) {
      Notify.create({ type: "warning", message: t("captcha.required") });
      busy.value = false;
      return;
    }
    await login(account.value.trim(), password.value, answer);
    const pending = sessionStorage.getItem("auth.v2.redirect");
    if (pending) {
      sessionStorage.removeItem("auth.v2.redirect");
      window.location.assign(pending);
      return;
    }
    router.push((route.query.redirect as string) || "/");
  } catch (error) {
    if (error instanceof ApiError && error.status === 401) {
      Notify.create({ type: "warning", message: t("login.badCredentials") });
    } else {
      showError(error);
    }
    if (publicConfig.captcha_mode === "recaptcha") resetRecaptcha(recaptchaWidget);
    else if (publicConfig.captcha_enabled) await refreshCaptcha();
  } finally {
    busy.value = false;
  }
}

onMounted(async () => {
  await loadPublicConfig();
  if (publicConfig.captcha_enabled) await refreshCaptcha();
});
</script>