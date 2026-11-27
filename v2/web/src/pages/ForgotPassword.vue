<template>
  <div class="auth-simple">
    <div class="auth__card">
      <div class="row items-center q-gutter-sm q-mb-lg">
        <Logo :size="28" />
        <span style="font-size: 14px; font-weight: 700">Dustlight Auth</span>
      </div>
      <div class="auth__title">{{ t("forgot.title") }}</div>
      <div class="auth__sub">{{ t("forgot.subtitle") }}</div>

      <form class="auth__form" @submit.prevent="submit">
        <div class="field">
          <div class="field__label">{{ t("account.email") }}</div>
          <input v-model="email" class="input" type="email" placeholder="alice@example.com" />
        </div>
        <div v-if="sent" class="notice notice--success">
          {{ t("forgot.sent") }}
          <div v-if="devCode" class="field__hint q-mt-xs">{{ t("forgot.devCode") }}: <b>{{ devCode }}</b></div>
        </div>
        <button v-if="!sent" class="btn btn--primary" style="height: 40px" :disabled="busy">
          {{ busy ? t("common.loading") : t("forgot.send") }}
        </button>
        <button v-else type="button" class="btn btn--primary" style="height: 40px" @click="goReset">
          {{ t("reset.title") }}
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
import { useRouter } from "vue-router";
import { Notify } from "quasar";
import { post } from "../api";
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
    const result = await post<{ sent: boolean; code?: string }>("/v2/auth/password/forgot", {
      email: email.value.trim(),
    });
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
</script>