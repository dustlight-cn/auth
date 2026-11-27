<template>
  <div class="auth">
    <aside class="auth__aside">
      <div class="auth__brand">
        <Logo :size="30" color="#ffffff" background="rgba(255,255,255,0.16)" />
        <span style="font-size: 15px; font-weight: 700">Dustlight Auth</span>
      </div>
      <h1 class="auth__headline">{{ t("login.headline") }}</h1>
      <p class="auth__lead">{{ t("login.lead") }}</p>
      <div class="auth__points">
        <div class="auth__point"><q-icon name="verified_user" /><span>{{ t("login.point1") }}</span></div>
        <div class="auth__point"><q-icon name="groups" /><span>{{ t("login.point2") }}</span></div>
        <div class="auth__point"><q-icon name="history" /><span>{{ t("login.point3") }}</span></div>
      </div>
      <div class="auth__foot">{{ t("auth.foot") }}</div>
    </aside>

    <main class="auth__main">
      <div class="auth__card">
        <div class="auth__title">{{ t("login.title") }}</div>
        <div class="auth__sub">{{ t("login.subtitle") }}</div>

        <form class="auth__form" @submit.prevent="submit">
          <div class="field">
            <div class="field__label">{{ t("login.account") }}</div>
            <input v-model="account" class="input" autocomplete="username" :placeholder="t('login.accountPlaceholder')" />
          </div>
          <div class="field">
            <div class="field__label">{{ t("login.password") }}</div>
            <input v-model="password" class="input" type="password" autocomplete="current-password" />
          </div>
          <div v-if="publicConfig.captcha_enabled" class="field">
            <div class="field__label">{{ t("captcha.label") }}</div>
            <div class="row items-center q-gutter-sm no-wrap">
              <img :src="captchaSvg" class="captcha-img" :title="t('captcha.refresh')" @click="refreshCaptcha" />
              <input v-model="captchaCode" class="input" style="flex: 1" />
            </div>
          </div>
          <button class="btn btn--primary" style="height: 40px" :disabled="busy">
            {{ busy ? t("common.loading") : t("login.submit") }}
          </button>
        </form>

        <div class="auth__links">
          <router-link to="/forgot-password">{{ t("login.forgot") }}</router-link>
          <span>{{ t("login.noAccount") }} <router-link to="/register">{{ t("login.register") }}</router-link></span>
        </div>
      </div>
    </main>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { Notify } from "quasar";
import { get } from "../api";
import { login, loadPublicConfig, publicConfig } from "../auth";
import { t } from "../i18n";
import Logo from "../components/Logo.vue";

const router = useRouter();
const route = useRoute();
const account = ref("");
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
  if (!account.value || !password.value) {
    Notify.create({ type: "warning", message: t("login.fillAll") });
    return;
  }
  busy.value = true;
  try {
    await login(
      account.value.trim(),
      password.value,
      publicConfig.captcha_enabled ? { id: captchaId.value, code: captchaCode.value } : undefined,
    );
    router.push((route.query.redirect as string) || "/");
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