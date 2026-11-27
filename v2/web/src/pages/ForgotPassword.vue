<template>
  <div class="window-width row justify-center items-center" style="min-height: 100vh; background: #f5f7fa">
    <q-card class="q-pa-md shadow-2" style="width: 420px; border-radius: 8px">
      <q-card-section class="text-center">
        <q-icon name="lock_reset" size="40px" color="primary" />
        <div class="text-h5 q-mt-sm">{{ t("forgot.title") }}</div>
        <div class="text-caption text-grey-7 q-mt-xs">{{ t("forgot.subtitle") }}</div>
      </q-card-section>
      <q-card-section class="q-gutter-md">
        <q-input v-model="email" :label="t('login.account')" filled :rules="[required]" @keyup.enter="submit" />
        <q-banner v-if="sent" class="bg-green-1 text-green-9 rounded-borders">
          {{ t("forgot.sent") }}
          <div v-if="devCode" class="text-caption q-mt-xs">{{ t("forgot.devCode") }}: <b>{{ devCode }}</b></div>
        </q-banner>
        <q-btn v-if="!sent" class="full-width" color="primary" unelevated no-caps :label="t('forgot.send')" :loading="busy" @click="submit" />
        <q-btn v-else class="full-width" color="primary" unelevated no-caps :label="t('reset.title')" :to="`/reset-password?email=${encodeURIComponent(email)}`" />
        <div class="text-center text-caption"><router-link to="/login">{{ t("forgot.backToLogin") }}</router-link></div>
      </q-card-section>
    </q-card>
  </div>
</template>

<script setup lang="ts">
import { ref } from "vue";
import { Notify } from "quasar";
import { post } from "../api";
import { t } from "../i18n";

const email = ref("");
const sent = ref(false);
const devCode = ref("");
const busy = ref(false);
const required = (value: string) => !!value || "required";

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
</script>