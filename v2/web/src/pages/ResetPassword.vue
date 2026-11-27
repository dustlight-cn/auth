<template>
  <div class="window-width row justify-center items-center" style="min-height: 100vh; background: #f5f7fa">
    <q-card class="q-pa-md shadow-2" style="width: 420px; border-radius: 8px">
      <q-card-section class="text-center">
        <q-icon name="key" size="40px" color="primary" />
        <div class="text-h5 q-mt-sm">{{ t("reset.title") }}</div>
        <div class="text-caption text-grey-7 q-mt-xs">{{ t("reset.subtitle") }}</div>
      </q-card-section>
      <q-card-section class="q-gutter-md">
        <q-input v-model="email" :label="t('login.account')" filled :rules="[required]" />
        <q-input v-model="code" :label="t('reset.code')" filled inputmode="numeric" :rules="[required]" />
        <q-input v-model="password" :label="t('reset.newPassword')" type="password" filled :rules="[required]" />
        <q-btn class="full-width" color="primary" unelevated no-caps :label="t('reset.submit')" :loading="busy" @click="submit" />
        <div class="text-center text-caption"><router-link to="/login">{{ t("forgot.backToLogin") }}</router-link></div>
      </q-card-section>
    </q-card>
  </div>
</template>

<script setup lang="ts">
import { ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { Notify } from "quasar";
import { post } from "../api";
import { t } from "../i18n";

const route = useRoute();
const router = useRouter();
const email = ref((route.query.email as string) || "");
const code = ref("");
const password = ref("");
const busy = ref(false);
const required = (value: string) => !!value || "required";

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