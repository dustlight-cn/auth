<template>
  <q-page class="q-pa-md">
    <div class="text-h5">{{ t("account.title") }}</div>
    <div class="text-caption text-grey-7 q-mb-md">@{{ session.user?.username }}</div>

    <q-card flat bordered class="q-mb-md" style="max-width: 720px">
      <q-card-section class="row items-center">
        <q-avatar size="72px" color="primary" text-color="white">
          <img v-if="avatarUrl" :src="avatarUrl" />
          <span v-else>{{ initial }}</span>
        </q-avatar>
        <div class="q-ml-md col">
          <div class="text-subtitle1">{{ t("account.avatar") }}</div>
          <div class="text-caption text-grey-7">{{ t("account.avatarHint") }}</div>
        </div>
        <q-btn flat no-caps color="primary" :label="t('account.upload')" @click="fileInput?.click()" />
        <q-btn v-if="avatarUrl" flat no-caps color="negative" :label="t('account.remove')" @click="removeAvatar" />
        <input ref="fileInput" type="file" accept="image/png,image/jpeg,image/webp" style="display: none" @change="onAvatar" />
      </q-card-section>
    </q-card>

    <div class="row q-col-gutter-md">
      <div class="col-12 col-md-6">
        <q-card flat bordered>
          <q-card-section class="text-subtitle1">{{ t("account.profile") }}</q-card-section>
          <q-card-section class="q-gutter-md">
            <q-input v-model="profile.display_name" :label="t('account.displayName')" filled dense />
            <q-input v-model="profile.email" :label="t('account.email')" filled dense>
              <template #append>
                <q-badge v-if="session.user?.email && !session.user?.email_verified" color="orange" :label="t('account.unverified')" />
              </template>
            </q-input>
            <div v-if="session.user?.email && !session.user?.email_verified" class="row items-center q-gutter-sm">
              <q-btn flat dense no-caps color="primary" :label="t('account.verifyEmail')" @click="startVerify" />
            </div>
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
    <q-dialog v-model="verifyDialog">
      <q-card style="min-width: 380px">
        <q-card-section class="text-h6">{{ t("account.verifyTitle") }}</q-card-section>
        <q-card-section class="q-gutter-md">
          <div class="text-caption text-grey-7">{{ profile.email }}</div>
          <q-input v-model="verifyCode" :label="t('account.codeLabel')" filled dense autofocus />
          <div v-if="devCode" class="text-caption text-orange-9">{{ t("forgot.devCode") }}: <b>{{ devCode }}</b></div>
        </q-card-section>
        <q-card-actions align="right">
          <q-btn flat :label="t('common.cancel')" v-close-popup />
          <q-btn color="primary" unelevated :label="t('account.verify')" :loading="busyVerify" @click="doVerify" />
        </q-card-actions>
      </q-card>
    </q-dialog>
  </q-page>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { Notify } from "quasar";
import { del, get, patch, post, put, upload } from "../api";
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
const verifyDialog = ref(false);
const verifyCode = ref("");
const devCode = ref("");
const busyVerify = ref(false);
const busyPassword = ref(false);
const fileInput = ref<HTMLInputElement | null>(null);
const avatarVersion = ref(Date.now());
const avatarUrl = computed(() => (session.user?.avatar ? `${session.user.avatar}?v=${avatarVersion.value}` : null));
const initial = computed(() => (session.user?.display_name || session.user?.username || "?").slice(0, 1).toUpperCase());

async function onAvatar(event: Event) {
  const input = event.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file || !session.user) return;
  try {
    await upload(`/v2/users/${session.user.uid}/avatar`, file);
    await refreshMe();
    avatarVersion.value = Date.now();
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

async function removeAvatar() {
  if (!session.user) return;
  try {
    await del(`/v2/users/${session.user.uid}/avatar`);
    await refreshMe();
    avatarVersion.value = Date.now();
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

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

async function startVerify() {
  if (!profile.email.trim()) {
    Notify.create({ type: "warning", message: t("account.email") });
    return;
  }
  try {
    await patch("/v2/me", { display_name: profile.display_name.trim(), email: profile.email.trim() });
    const result = await post<{ sent: boolean; code?: string }>("/v2/auth/email/code", { email: profile.email.trim() });
    devCode.value = result.code ?? "";
    verifyDialog.value = true;
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

async function doVerify() {
  busyVerify.value = true;
  try {
    await post("/v2/auth/email/verify", { code: verifyCode.value.trim() });
    await refreshMe();
    verifyDialog.value = false;
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busyVerify.value = false;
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