<template>
  <div class="window-width row justify-center items-center" style="min-height: 100vh; background: #f5f7fa">
    <q-card class="q-pa-md shadow-2" style="width: 400px; border-radius: 8px">
      <q-card-section class="text-center">
        <q-icon name="shield" size="40px" color="primary" />
        <div class="text-h5 q-mt-sm">{{ t("login.title") }}</div>
      </q-card-section>
      <q-card-section class="q-gutter-md">
        <q-input v-model="account" :label="t('login.account')" filled autocomplete="username" :rules="[required]" @keyup.enter="submit" />
        <q-input v-model="password" :label="t('login.password')" type="password" filled autocomplete="current-password" :rules="[required]" @keyup.enter="submit" />
        <q-btn class="full-width" color="primary" unelevated no-caps :label="t('login.submit')" :loading="busy" @click="submit" />
        <div class="text-center text-caption">
          <router-link to="/forgot-password">{{ t("login.forgot") }}</router-link>
        </div>
        <div class="text-center text-caption">
          {{ t("login.noAccount") }}
          <router-link to="/register">{{ t("login.register") }}</router-link>
        </div>
      </q-card-section>
    </q-card>
  </div>
</template>

<script setup lang="ts">
import { ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { Notify } from "quasar";
import { login } from "../auth";
import { t } from "../i18n";

const router = useRouter();
const route = useRoute();
const account = ref("");
const password = ref("");
const busy = ref(false);
const required = (value: string) => !!value || "required";

async function submit() {
  if (!account.value || !password.value) return;
  busy.value = true;
  try {
    await login(account.value.trim(), password.value);
    const redirect = route.query.redirect as string | undefined;
    router.push(redirect || "/");
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message, caption: t("app.signIn") });
  } finally {
    busy.value = false;
  }
}
</script>