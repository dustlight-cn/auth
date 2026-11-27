<template>
  <div class="window-width row justify-center items-center" style="min-height: 100vh; background: #f5f7fa">
    <q-card class="q-pa-md shadow-2" style="width: 420px; border-radius: 8px">
      <q-card-section class="text-center">
        <q-icon name="shield" size="40px" color="primary" />
        <div class="text-h5 q-mt-sm">{{ t("register.title") }}</div>
      </q-card-section>
      <q-card-section class="q-gutter-md">
        <q-input v-model="username" :label="t('register.username')" filled :rules="[required]" />
        <q-input v-model="email" :label="t('register.email')" filled />
        <q-input v-model="password" :label="t('register.password')" type="password" filled :rules="[required]" />
        <div v-if="publicConfig.captcha_enabled" class="row items-center q-gutter-sm">
          <img :src="captchaSvg" style="height: 56px; border-radius: 4px; cursor: pointer" :title="t('captcha.refresh')" @click="refreshCaptcha" />
          <q-input v-model="captchaCode" dense filled :label="t('captcha.label')" style="flex: 1" />
          <q-btn flat dense round icon="refresh" @click="refreshCaptcha" />
        </div>
        <q-btn class="full-width" color="primary" unelevated no-caps :label="t('register.submit')" :loading="busy" @click="submit" />
        <div class="text-center text-caption">
          {{ t("register.hasAccount") }}
          <router-link to="/login">{{ t("register.signIn") }}</router-link>
        </div>
      </q-card-section>
    </q-card>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import { Notify } from "quasar";
import { get, post } from "../api";
import { login, loadPublicConfig, publicConfig } from "../auth";
import { t } from "../i18n";

const router = useRouter();
const username = ref("");
const email = ref("");
const password = ref("");
const busy = ref(false);
const required = (value: string) => !!value || "required";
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

onMounted(async () => {
  await loadPublicConfig();
  if (publicConfig.captcha_enabled) await refreshCaptcha();
});

async function submit() {
  if (!username.value || !password.value) return;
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
  } finally {
    busy.value = false;
  }
}
</script>