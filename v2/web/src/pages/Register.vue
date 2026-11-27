<template>
  <div class="auth">
    <aside class="auth__aside">
      <div class="auth__brand">
        <Logo :size="30" color="#ffffff" background="rgba(255,255,255,0.16)" />
        <span style="font-size: 15px; font-weight: 700">Dustlight Auth</span>
      </div>
      <h1 class="auth__headline">{{ t("register.headline") }}</h1>
      <p class="auth__lead">{{ t("register.lead") }}</p>
      <div class="auth__points">
        <div class="auth__point"><q-icon name="bolt" /><span>{{ t("register.point1") }}</span></div>
        <div class="auth__point"><q-icon name="shield" /><span>{{ t("register.point2") }}</span></div>
        <div class="auth__point"><q-icon name="tune" /><span>{{ t("register.point3") }}</span></div>
      </div>
      <div class="auth__foot">{{ t("auth.foot") }}</div>
    </aside>

    <main class="auth__main">
      <div class="auth__card">
        <div class="auth__title">{{ t("register.title") }}</div>
        <div class="auth__sub">{{ t("register.subtitle") }}</div>

        <form class="auth__form" @submit.prevent="submit">
          <div class="field">
            <div class="field__label">{{ t("register.username") }}</div>
            <input v-model="username" class="input" autocomplete="username" placeholder="alice" />
            <div class="field__hint">{{ t("register.usernameHint") }}</div>
          </div>
          <div class="field">
            <div class="field__label">{{ t("register.email") }}</div>
            <input v-model="email" class="input" type="email" placeholder="alice@example.com" />
            <div class="field__hint">{{ t("register.emailHint") }}</div>
          </div>
          <div class="field">
            <div class="field__label">{{ t("register.password") }}</div>
            <input v-model="password" class="input" type="password" autocomplete="new-password" />
          </div>
          <div v-if="publicConfig.captcha_enabled" class="field">
            <div class="field__label">{{ t("captcha.label") }}</div>
            <div class="row items-center q-gutter-sm no-wrap">
              <img :src="captchaSvg" class="captcha-img" :title="t('captcha.refresh')" @click="refreshCaptcha" />
              <input v-model="captchaCode" class="input" style="flex: 1" />
            </div>
          </div>
          <button class="btn btn--primary" style="height: 40px" :disabled="busy">
            {{ busy ? t("common.loading") : t("register.submit") }}
          </button>
        </form>

        <div class="auth__links">
          <span>{{ t("register.hasAccount") }} <router-link to="/login">{{ t("register.signIn") }}</router-link></span>
        </div>
      </div>
    </main>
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
    Notify.create({ type: "positive", message: t("msg.created") });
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