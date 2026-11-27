<template>
  <div class="auth-simple">
    <div class="auth__card">
      <div class="row items-center q-gutter-sm q-mb-lg">
        <Logo :size="28" />
        <span style="font-size: 14px; font-weight: 700">Dustlight Auth</span>
      </div>
      <div class="auth__title">{{ t("reset.title") }}</div>
      <div class="auth__sub">{{ t("reset.subtitle") }}</div>

      <form class="auth__form" @submit.prevent="submit">
        <div class="field">
          <div class="field__label">{{ t("account.email") }}</div>
          <input v-model="email" class="input" type="email" />
        </div>
        <div class="field">
          <div class="field__label">{{ t("reset.code") }}</div>
          <input v-model="code" class="input" inputmode="numeric" placeholder="123456" />
        </div>
        <div class="field">
          <div class="field__label">{{ t("reset.newPassword") }}</div>
          <input v-model="password" class="input" type="password" autocomplete="new-password" />
        </div>
        <button class="btn btn--primary" style="height: 40px" :disabled="busy">
          {{ busy ? t("common.loading") : t("reset.submit") }}
        </button>
      </form>

      <div class="auth__links" style="justify-content: center">
        <router-link to="/login">{{ t("forgot.backToLogin") }}</router-link>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { Notify } from "quasar";
import { post } from "../api";
import { t } from "../i18n";
import Logo from "../components/Logo.vue";

const route = useRoute();
const router = useRouter();
const email = ref((route.query.email as string) || "");
const code = ref("");
const password = ref("");
const busy = ref(false);

async function submit() {
  busy.value = true;
  try {
    await post("/v2/auth/password/reset", {
      email: email.value.trim(),
      code: code.value.trim(),
      password: password.value,
    });
    Notify.create({ type: "positive", message: t("reset.done") });
    router.push("/login");
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busy.value = false;
  }
}
</script>