<template>
  <div class="g-auth">
    <div class="g-auth__card">
      <div class="g-auth__brand">
        <Logo :size="40" />
        <div class="g-auth__title">{{ t("reset.title") }}</div>
        <div class="g-auth__sub">{{ t("reset.googleSub") }}</div>
      </div>

      <form class="g-auth__form" @submit.prevent="submit">
        <input v-model="email" class="input" type="email" :placeholder="t('account.email')" style="height: 48px" />
        <input v-model="code" class="input" inputmode="numeric" :placeholder="t('reset.code')" style="height: 48px" />
        <input v-model="password" class="input" type="password" autocomplete="new-password" :placeholder="t('reset.newPassword')" style="height: 48px" />
        <div class="row items-center" style="justify-content: space-between; margin-top: 4px">
          <router-link to="/login" style="font-size: 14px; font-weight: 500">{{ t("forgot.backToLogin") }}</router-link>
          <button class="btn btn--primary" style="height: 40px; padding: 0 24px" :disabled="busy">
            {{ busy ? t("common.loading") : t("reset.submit") }}
          </button>
        </div>
      </form>
    </div>
    <div class="g-auth__foot">{{ t("auth.foot") }}</div>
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
    await post("/v2/auth/password/reset", { email: email.value.trim(), code: code.value.trim(), password: password.value });
    Notify.create({ type: "positive", message: t("reset.done") });
    router.push("/login");
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busy.value = false;
  }
}
</script>