<template>
  <div class="g-auth">
    <div class="g-auth__card">
      <div class="g-auth__brand">
        <img v-if="publicConfig.site_icon" :src="publicConfig.site_icon" class="auth-icon" alt="" />
        <Logo v-else :size="40" />
        <h1 class="g-auth__title">{{ t("register.title") }}</h1>
        <p class="g-auth__sub">{{ t("register.googleSub") }}</p>
      </div>

      <form class="g-auth__form" @submit.prevent="submit">
        <input v-model="username" class="input auth-input" autocomplete="username" :placeholder="t('register.username')" />
        <input v-model="email" class="input auth-input" type="email" :placeholder="t('register.email')" />
        <input v-model="password" class="input auth-input" type="password" autocomplete="new-password" :placeholder="t('register.password')" />
        <div v-if="publicConfig.captcha_enabled" class="cluster">
          <img :src="captchaSvg" class="captcha-img" :title="t('captcha.refresh')" alt="" @click="refreshCaptcha" />
          <input v-model="captchaCode" class="input auth-input grow" :placeholder="t('captcha.label')" />
        </div>
        <div class="auth-actions">
          <router-link to="/login">{{ t("register.signIn") }}</router-link>
          <button class="btn btn--primary" :disabled="busy">
            {{ busy ? t("common.loading") : t("register.submit") }}
          </button>
        </div>
      </form>
    </div>
    <div class="g-auth__foot">{{ t("auth.foot") }}</div>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import { Notify } from "quasar";
import { get, post } from "../api";
import { login, loadPublicConfig, publicConfig } from "../auth";
import { t } from "../i18n";
import Logo from "../components/Logo.vue";

const router = useRouter();
const username = ref("");
const email = ref("");
const password = ref("");
const busy = ref(false);
const captchaId = ref("");
const captchaSvg = ref("");
const captchaCode = ref("");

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
  if (!username.value || !password.value) {
    Notify.create({ type: "warning", message: t("login.fillAll") });
    return;
  }
  busy.value = true;
  try {
    await post("/v2/auth/register", {
      username: username.value.trim(),
      password: password.value,
      email: email.value.trim() || null,
      display_name: username.value.trim(),
      captcha_id: publicConfig.captcha_enabled ? captchaId.value : undefined,
      captcha_code: publicConfig.captcha_enabled ? captchaCode.value : undefined,
    });
    await login(username.value.trim(), password.value);
    router.push("/");
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
    if (publicConfig.captcha_enabled) await refreshCaptcha();
  } finally {
    busy.value = false;
  }
}

onMounted(async () => {
  await loadPublicConfig();
  if (publicConfig.captcha_enabled) await refreshCaptcha();
});
</script>