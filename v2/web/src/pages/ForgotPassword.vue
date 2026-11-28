<template>
  <div class="g-auth">
    <div class="g-auth__card">
      <div class="g-auth__brand">
        <img v-if="publicConfig.site_icon" :src="publicConfig.site_icon" class="auth-icon" alt="" />
        <Logo v-else :size="40" />
        <h1 class="g-auth__title">{{ t("forgot.title") }}</h1>
        <p class="g-auth__sub">{{ t("forgot.googleSub") }}</p>
      </div>

      <form class="g-auth__form" @submit.prevent="submit">
        <input v-model="email" class="input auth-input" type="email" placeholder="you@example.com" />
        <div v-if="sent" class="notice notice--success">
          {{ t("forgot.sent") }}
          <div v-if="devCode" class="field__hint">{{ t("forgot.devCode") }}: <b>{{ devCode }}</b></div>
        </div>
        <div class="auth-actions">
          <router-link to="/login">{{ t("forgot.backToLogin") }}</router-link>
          <button v-if="!sent" class="btn btn--primary" :disabled="busy">
            {{ busy ? t("common.loading") : t("forgot.send") }}
          </button>
          <button v-else type="button" class="btn btn--primary" @click="goReset">{{ t("reset.title") }}</button>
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
import { post } from "../api";
import { loadPublicConfig, publicConfig } from "../auth";
import { t } from "../i18n";
import Logo from "../components/Logo.vue";

const router = useRouter();
const email = ref("");
const sent = ref(false);
const devCode = ref("");
const busy = ref(false);

async function submit() {
  if (!email.value) return;
  busy.value = true;
  try {
    const result = await post<{ sent: boolean; code?: string }>("/v2/auth/password/forgot", { email: email.value.trim() });
    sent.value = true;
    devCode.value = result.code ?? "";
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busy.value = false;
  }
}

function goReset() {
  router.push(`/reset-password?email=${encodeURIComponent(email.value)}`);
}

onMounted(loadPublicConfig);
</script>