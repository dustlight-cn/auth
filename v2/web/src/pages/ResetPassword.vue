<template>
  <div class="g-auth">
    <div class="g-auth__card">
      <div class="g-auth__brand">
        <img v-if="publicConfig.site_icon" :src="publicConfig.site_icon" class="auth-icon" alt="" />
        <Logo v-else :size="40" />
        <h1 class="g-auth__title">{{ t("reset.title") }}</h1>
        <p class="g-auth__sub">{{ t("reset.googleSub") }}</p>
      </div>

      <form class="g-auth__form" @submit.prevent="submit">
        <input v-model="email" class="input auth-input" type="email" :placeholder="t('account.email')" />
        <input v-model="code" class="input auth-input" inputmode="numeric" :placeholder="t('reset.code')" />
        <input v-model="password" class="input auth-input" type="password" autocomplete="new-password" :placeholder="t('reset.newPassword')" />
        <div class="auth-actions">
          <router-link to="/login">{{ t("forgot.backToLogin") }}</router-link>
          <button class="btn btn--primary" :disabled="busy">
            {{ busy ? t("common.loading") : t("reset.submit") }}
          </button>
        </div>
      </form>
    </div>
    <div class="g-auth__foot">{{ t("auth.foot") }}</div>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { Notify } from "quasar";
import { post } from "../api";
import { loadPublicConfig, publicConfig } from "../auth";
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

onMounted(loadPublicConfig);
</script>