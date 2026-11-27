<template>
  <div class="g-auth">
    <div class="g-auth__card">
      <div class="g-auth__brand">
        <img v-if="publicConfig.site_icon" :src="publicConfig.site_icon" style="width: 40px; height: 40px; object-fit: contain" />
        <Logo v-else :size="40" />
        <div class="g-auth__title">{{ t("login.title") }}</div>
        <div class="g-auth__sub">{{ t("login.googleSub") }}</div>
      </div>

      <form class="g-auth__form" @submit.prevent="submit">
        <input v-model="account" class="input" autocomplete="username" :placeholder="t('login.accountPlaceholder')" style="height: 48px" />
        <input v-model="password" class="input" type="password" autocomplete="current-password" :placeholder="t('login.password')" style="height: 48px" />
        <div v-if="publicConfig.captcha_enabled">
          <div class="row items-center q-gutter-sm no-wrap">
            <img :src="captchaSvg" class="captcha-img" :title="t('captcha.refresh')" @click="refreshCaptcha" />
            <input v-model="captchaCode" class="input" :placeholder="t('captcha.label')" style="height: 48px; flex: 1" />
          </div>
        </div>
        <div class="row items-center" style="justify-content: space-between; margin-top: 4px">
          <router-link to="/forgot-password" style="font-size: 14px; font-weight: 500">{{ t("login.forgot") }}</router-link>
          <button class="btn btn--primary" style="height: 40px; padding: 0 24px" :disabled="busy">
            {{ busy ? t("common.loading") : t("login.submit") }}
          </button>
        </div>
      </form>

      <div class="g-auth__links" style="justify-content: flex-start; gap: 6px">
        <span>{{ t("login.noAccount") }}</span>
        <router-link to="/register" style="font-weight: 500">{{ t("login.register") }}</router-link>
      </div>
    </div>
    <div class="g-auth__foot">{{ t("auth.foot") }}</div>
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