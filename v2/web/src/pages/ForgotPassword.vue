<template>
  <div class="g-auth">
    <div class="g-auth__card">
      <div class="g-auth__brand">
        <Logo :size="40" />
        <div class="g-auth__title">{{ t("forgot.title") }}</div>
        <div class="g-auth__sub">{{ t("forgot.googleSub") }}</div>
      </div>

      <form class="g-auth__form" @submit.prevent="submit">
        <input v-model="email" class="input" type="email" placeholder="you@example.com" style="height: 48px" />
        <div v-if="sent" class="notice notice--success">
          {{ t("forgot.sent") }}
          <div v-if="devCode" class="field__hint" style="margin-top: 4px">{{ t("forgot.devCode") }}: <b>{{ devCode }}</b></div>
        </div>
        <div class="row items-center" style="justify-content: space-between; margin-top: 4px">
          <router-link to="/login" style="font-size: 14px; font-weight: 500">{{ t("forgot.backToLogin") }}</router-link>
          <button v-if="!sent" class="btn btn--primary" style="height: 40px; padding: 0 24px" :disabled="busy">
            {{ busy ? t("common.loading") : t("forgot.send") }}
          </button>
          <button v-else type="button" class="btn btn--primary" style="height: 40px; padding: 0 24px" @click="goReset">
            {{ t("reset.title") }}
          </button>
        </div>
      </form>
    </div>
    <div class="g-auth__foot">{{ t("auth.foot") }}</div>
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
</script>