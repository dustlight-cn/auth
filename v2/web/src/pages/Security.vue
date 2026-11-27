<template>
  <div>
    <div style="padding: 8px 0 24px">
      <div style="font-size: 28px; font-weight: 400; color: var(--ink)">{{ t("security.title") }}</div>
      <div style="font-size: 14px; color: var(--ink-2); margin-top: 6px">{{ t("security.subtitle") }}</div>
    </div>

    <div class="g-card">
      <div class="g-card__head">
        <div class="g-card__title">{{ t("account.password") }}</div>
        <div class="g-card__desc">{{ t("account.passwordHint") }}</div>
      </div>
      <div class="g-card__body">
        <div class="two-col">
          <div class="field"><div class="field__label">{{ t("account.oldPassword") }}</div><input v-model="password.old_password" class="input" type="password" /></div>
          <div class="field"><div class="field__label">{{ t("account.newPassword") }}</div><input v-model="password.new_password" class="input" type="password" /></div>
        </div>
      </div>
      <div class="g-card__foot"><button class="btn btn--primary" :disabled="busyPassword" @click="savePassword">{{ t("security.changePassword") }}</button></div>
    </div>

    <div class="g-card">
      <div class="g-card__head">
        <div class="g-card__title">{{ t("account.email") }}</div>
        <div class="g-card__desc">{{ t("security.emailDesc") }}</div>
      </div>
      <div class="g-card__body">
        <div class="g-row">
          <div class="g-row__icon"><q-icon name="mail" size="20px" /></div>
          <div class="g-row__main">
            <div class="g-row__label">{{ session.user?.email || t("profile.notSet") }}</div>
            <div class="g-row__value">
              {{ !session.user?.email ? t("security.emailMissing") : session.user?.email_verified ? t("security.emailVerified") : t("security.emailNotVerified") }}
            </div>
          </div>
          <div class="g-row__side">
            <span v-if="session.user?.email" class="chip" :class="session.user.email_verified ? 'chip--success' : 'chip--warning'">
              {{ t(session.user.email_verified ? "account.verified" : "account.unverified") }}
            </span>
            <button v-if="session.user?.email && !session.user?.email_verified" class="btn btn--text" @click="startVerify">
              {{ t("account.verifyEmail") }}
            </button>
          </div>
        </div>
      </div>
    </div>

    <div class="g-card">
      <div class="g-card__head">
        <div class="g-card__title">{{ t("account.sessions") }}</div>
        <div class="g-card__desc">{{ t("account.sessionsHint") }}</div>
      </div>
      <div class="g-card__body">
        <div v-for="item in sessions" :key="item.sid" class="g-row">
          <div class="g-row__icon"><q-icon name="devices" size="20px" /></div>
          <div class="g-row__main">
            <div class="g-row__label">
              {{ item.client_id }}
              <span v-if="item.current" class="chip chip--success" style="margin-left: 8px">{{ t("account.current") }}</span>
            </div>
            <div class="g-row__value">{{ item.ip || "-" }} · {{ shortAgent(item.user_agent) }}</div>
          </div>
          <div class="g-row__side">
            <button v-if="!item.current" class="btn btn--text" style="color: var(--red)" @click="revokeSession(item)">{{ t("account.revokeSession") }}</button>
          </div>
        </div>
      </div>
    </div>

    <q-dialog v-model="verifyDialog">
      <q-card style="width: 400px; max-width: 94vw">
        <div class="g-card__head"><div class="g-card__title">{{ t("account.verifyTitle") }}</div><div class="g-card__desc">{{ pendingEmail }}</div></div>
        <q-card-section style="padding: 16px 24px" class="q-gutter-md">
          <div class="field"><div class="field__label">{{ t("account.codeLabel") }}</div><input v-model="verifyCode" class="input" inputmode="numeric" /></div>
          <div v-if="devCode" class="field__hint">{{ t("forgot.devCode") }}: <b>{{ devCode }}</b></div>
        </q-card-section>
        <q-card-actions style="padding: 8px 24px 20px" align="right">
          <button class="btn btn--ghost" @click="verifyDialog = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busyVerify" @click="doVerify">{{ t("account.verify") }}</button>
        </q-card-actions>
      </q-card>
    </q-dialog>
  </div>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from "vue";
import { Notify } from "quasar";
import { del, get, post, put } from "../api";
import { refreshMe, session } from "../auth";
import { t } from "../i18n";

interface SessionInfo {
  sid: string;
  client_id: string;
  ip?: string | null;
  user_agent?: string | null;
  current: boolean;
}

const password = reactive({ old_password: "", new_password: "" });
const sessions = ref<SessionInfo[]>([]);
const busyPassword = ref(false);
const verifyDialog = ref(false);
const verifyCode = ref("");
const devCode = ref("");
const busyVerify = ref(false);
const pendingEmail = ref("");

function shortAgent(agent?: string | null): string {
  if (!agent) return "-";
  if (/Edg\//.test(agent)) return "Microsoft Edge";
  if (/Chrome\//.test(agent)) return "Chrome";
  if (/Firefox\//.test(agent)) return "Firefox";
  if (/Safari\//.test(agent)) return "Safari";
  return agent.slice(0, 40);
}

async function loadSessions() {
  try {
    sessions.value = await get<SessionInfo[]>("/v2/me/sessions");
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}

onMounted(loadSessions);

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

async function startVerify() {
  if (!session.user?.email) return;
  pendingEmail.value = session.user.email;
  try {
    const result = await post<{ sent: boolean; code?: string }>("/v2/auth/email/code", { email: session.user.email });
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

async function revokeSession(item: SessionInfo) {
  try {
    await del(`/v2/me/sessions/${item.sid}`);
    await loadSessions();
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  }
}
</script>