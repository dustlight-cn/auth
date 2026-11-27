<template>
  <q-page class="q-pa-md">
    <div class="text-h5">{{ t("account.title") }}</div>
    <div class="text-caption text-grey-7 q-mb-md">@{{ session.user?.username }}</div>

    <div class="row q-col-gutter-md">
      <div class="col-12 col-md-6">
        <q-card flat bordered>
          <q-card-section class="text-subtitle1">{{ t("account.profile") }}</q-card-section>
          <q-card-section class="q-gutter-md">
            <q-input v-model="profile.display_name" :label="t('account.displayName')" filled dense />
            <q-input v-model="profile.email" :label="t('account.email')" filled dense />
          </q-card-section>
          <q-card-actions align="right">
            <q-btn color="primary" unelevated :label="t('common.save')" :loading="busyProfile" @click="saveProfile" />
          </q-card-actions>
        </q-card>
      </div>

      <div class="col-12 col-md-6">
        <q-card flat bordered>
          <q-card-section class="text-subtitle1">{{ t("account.password") }}</q-card-section>
          <q-card-section class="q-gutter-md">
            <q-input v-model="password.old_password" :label="t('account.oldPassword')" type="password" filled dense />
            <q-input v-model="password.new_password" :label="t('account.newPassword')" type="password" filled dense />
          </q-card-section>
          <q-card-actions align="right">
            <q-btn color="primary" unelevated :label="t('common.save')" :loading="busyPassword" @click="savePassword" />
          </q-card-actions>
        </q-card>
      </div>

      <div class="col-12">
        <q-card flat bordered>
          <q-card-section class="text-subtitle1">{{ t("account.sessions") }}</q-card-section>
          <q-list separator>
            <q-item v-for="item in sessions" :key="item.sid">
              <q-item-section>
                <q-item-label>{{ item.client_id }} <q-badge v-if="item.current" color="primary" :label="t('account.current')" /></q-item-label>
                <q-item-label caption>{{ item.ip || "-" }} · {{ item.user_agent || "-" }}</q-item-label>
              </q-item-section>
              <q-item-section side>
                <q-btn v-if="!item.current" flat dense color="negative" :label="t('account.revokeSession')" @click="revokeSession(item)" />
              </q-item-section>
            </q-item>
          </q-list>
        </q-card>
      </div>
    </div>
  </q-page>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from "vue";
import { Notify } from "quasar";
import { del, get, patch, put } from "../api";
import { refreshMe, session } from "../auth";
import { t } from "../i18n";

interface SessionInfo {
  sid: string;
  client_id: string;
  ip?: string | null;
  user_agent?: string | null;
  current: boolean;
}

const profile = reactive({ display_name: "", email: "" });
const password = reactive({ old_password: "", new_password: "" });
const sessions = ref<SessionInfo[]>([]);
const busyProfile = ref(false);
const busyPassword = ref(false);

async function loadSessions() {
  try {
    sessions.value = await get<SessionInfo[]>("/v2/me/sessions");
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

onMounted(() => {
  profile.display_name = session.user?.display_name ?? "";
  profile.email = "";
  loadSessions();
});

async function saveProfile() {
  busyProfile.value = true;
  try {
    await patch("/v2/me", {
      display_name: profile.display_name.trim(),
      email: profile.email.trim() || null,
    });
    await refreshMe();
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busyProfile.value = false;
  }
}

async function savePassword() {
  busyPassword.value = true;
  try {
    await put("/v2/me/password", { old_password: password.old_password, new_password: password.new_password });
    password.old_password = "";
    password.new_password = "";
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busyPassword.value = false;
  }
}

async function revokeSession(item: SessionInfo) {
  try {
    await del(`/v2/me/sessions/${item.sid}`);
    await loadSessions();
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}
</script>