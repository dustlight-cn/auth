<template>
  <div>
    <div class="page-head">
      <div class="page-head__main"><div class="page-head__sub">{{ t("page.accountSub") }}</div></div>
    </div>

    <div class="card q-mb-lg" style="display: flex; align-items: center; gap: 18px; padding: 20px">
      <q-avatar size="64px" style="background: var(--brand-50); color: var(--brand-700); font-weight: 700; font-size: 22px">
        <img v-if="avatarUrl" :src="avatarUrl" />
        <span v-else>{{ initial }}</span>
      </q-avatar>
      <div style="flex: 1; min-width: 0">
        <div style="font-size: 16px; font-weight: 700">{{ session.user?.display_name || session.user?.username }}</div>
        <div class="row__meta">@{{ session.user?.username }}<span v-if="session.user?.is_platform_admin"> · {{ t("admin.users.admin") }}</span></div>
      </div>
      <button class="btn btn--secondary" @click="fileInput?.click()">{{ t("account.upload") }}</button>
      <button v-if="avatarUrl" class="btn btn--ghost" @click="removeAvatar">{{ t("account.remove") }}</button>
      <input ref="fileInput" type="file" accept="image/png,image/jpeg,image/webp" style="display: none" @change="onAvatar" />
    </div>

    <div class="two-col">
      <div>
        <div class="card">
          <div class="card__head"><div><div class="card__title">{{ t("account.profile") }}</div><div class="card__desc">{{ t("account.profileHint") }}</div></div></div>
          <div class="card__body field__grid">
            <div class="field">
              <div class="field__label">{{ t("account.displayName") }}</div>
              <input v-model="profile.display_name" class="input" />
            </div>
            <div class="field">
              <div class="field__label">{{ t("account.email") }}</div>
              <div class="row no-wrap items-center" style="gap: 8px">
                <input v-model="profile.email" class="input" />
                <span v-if="session.user?.email" class="chip" :class="session.user.email_verified ? 'chip--success' : 'chip--warning'">
                  {{ t(session.user.email_verified ? "account.verified" : "account.unverified") }}
                </span>
              </div>
            </div>
            <div v-if="session.user?.email && !session.user?.email_verified">
              <button class="btn btn--secondary" @click="startVerify">{{ t("account.verifyEmail") }}</button>
            </div>
          </div>
          <div class="card__foot">
            <button class="btn btn--primary" :disabled="busyProfile" @click="saveProfile">{{ t("common.save") }}</button>
          </div>
        </div>
      </div>

      <div>
        <div class="card">
          <div class="card__head"><div><div class="card__title">{{ t("account.password") }}</div><div class="card__desc">{{ t("account.passwordHint") }}</div></div></div>
          <div class="card__body field__grid">
            <div class="field"><div class="field__label">{{ t("account.oldPassword") }}</div><input v-model="password.old_password" class="input" type="password" /></div>
            <div class="field"><div class="field__label">{{ t("account.newPassword") }}</div><input v-model="password.new_password" class="input" type="password" /></div>
          </div>
          <div class="card__foot">
            <button class="btn btn--primary" :disabled="busyPassword" @click="savePassword">{{ t("common.save") }}</button>
          </div>
        </div>
      </div>

      <div style="grid-column: 1 / -1">
        <div class="card">
          <div class="card__head"><div><div class="card__title">{{ t("account.sessions") }}</div><div class="card__desc">{{ t("account.sessionsHint") }}</div></div></div>
          <div class="rows">
            <div v-for="item in sessions" :key="item.sid" class="row">
              <div class="row__avatar" style="background: #f3f4f6; color: var(--ink-500)"><q-icon name="devices" size="17px" /></div>
              <div class="row__main">
                <div class="row__title">{{ item.client_id }}
                  <span v-if="item.current" class="chip chip--success" style="margin-left: 6px">{{ t("account.current") }}</span>
                </div>
                <div class="row__meta">{{ item.ip || "-" }} · {{ item.user_agent || "-" }}</div>
              </div>
              <div class="row__side">
                <button v-if="!item.current" class="btn btn--ghost" @click="revokeSession(item)">{{ t("account.revokeSession") }}</button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <q-dialog v-model="verifyDialog">
      <q-card style="width: 380px; max-width: 94vw">
        <div class="card__head" style="border: 0"><div><div class="card__title">{{ t("account.verifyTitle") }}</div><div class="card__desc">{{ profile.email }}</div></div></div>
        <q-card-section style="padding: 20px" class="q-gutter-md">
          <div class="field"><div class="field__label">{{ t("account.codeLabel") }}</div><input v-model="verifyCode" class="input" inputmode="numeric" /></div>
          <div v-if="devCode" class="field__hint">{{ t("forgot.devCode") }}: <b>{{ devCode }}</b></div>
        </q-card-section>
        <q-card-actions style="padding: 12px 20px 18px" align="right">
          <button class="btn btn--secondary" @click="verifyDialog = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busyVerify" @click="doVerify">{{ t("account.verify") }}</button>
        </q-card-actions>
      </q-card>
    </q-dialog>
  </div>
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
const busyPassword = ref(false);
const verifyDialog = ref(false);
const verifyCode = ref("");
const devCode = ref("");
const busyVerify = ref(false);
const fileInput = ref<HTMLInputElement | null>(null);
const avatarVersion = ref(Date.now());
const avatarUrl = computed(() => (session.user?.avatar ? `${session.user.avatar}?v=${avatarVersion.value}` : null));
const initial = computed(() => (session.user?.display_name || session.user?.username || "?").slice(0, 1).toUpperCase());

async function loadSessions() {
  try {
    sessions.value = await get<SessionInfo[]>("/v2/me/sessions");
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

onMounted(() => {
  profile.display_name = session.user?.display_name ?? "";
  profile.email = session.user?.email ?? "";
  loadSessions();
});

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

async function startVerify() {
  if (!profile.email.trim()) return;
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

async function saveProfile() {
  busyProfile.value = true;
  try {
    await patch("/v2/me", { display_name: profile.display_name.trim(), email: profile.email.trim() || null });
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