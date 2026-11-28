<template>
  <AppPage :title="t('security.title')" :subtitle="t('security.subtitle')">
    <SectionCard :title="t('account.password')" :description="t('account.passwordHint')">
      <div class="two-col">
        <div class="field">
          <label class="field__label">{{ t("account.oldPassword") }}</label>
          <input v-model="password.old_password" class="input" type="password" autocomplete="current-password" />
        </div>
        <div class="field">
          <label class="field__label">{{ t("account.newPassword") }}</label>
          <input v-model="password.new_password" class="input" type="password" autocomplete="new-password" />
        </div>
      </div>
      <template #footer>
        <button class="btn btn--primary" :disabled="busyPassword" @click="savePassword">{{ t("security.changePassword") }}</button>
      </template>
    </SectionCard>

    <SectionCard :title="t('account.email')" :description="t('security.emailDesc')">
      <InfoRow icon="mail" :label="session.user?.email || t('profile.notSet')" :value="emailState">
        <template #action>
          <span v-if="session.user?.email" class="chip" :class="session.user.email_verified ? 'chip--success' : 'chip--warning'">
            {{ t(session.user.email_verified ? "account.verified" : "account.unverified") }}
          </span>
          <button v-if="session.user?.email && !session.user?.email_verified" class="btn btn--text" @click="startVerify">
            {{ t("account.verifyEmail") }}
          </button>
        </template>
      </InfoRow>
    </SectionCard>

    <SectionCard :title="t('account.sessions')" :description="t('account.sessionsHint')">
      <InfoRow
        v-for="item in sessions"
        :key="item.sid"
        icon="devices"
        :label="item.client_id"
        :value="`${item.ip || '-'} · ${shortAgent(item.user_agent)}`"
      >
        <template #action>
          <span v-if="item.current" class="chip chip--success">{{ t("account.current") }}</span>
          <button v-else class="btn btn--text text-danger" @click="revokeSession(item)">{{ t("account.revokeSession") }}</button>
        </template>
      </InfoRow>
    </SectionCard>

    <q-dialog v-model="verifyDialog">
      <q-card class="dialog--sm">
        <div class="card__head">
          <div class="grow">
            <div class="card__title">{{ t("account.verifyTitle") }}</div>
            <div class="card__desc">{{ pendingEmail }}</div>
          </div>
        </div>
        <div class="card__body">
          <div class="field">
            <label class="field__label">{{ t("account.codeLabel") }}</label>
            <input v-model="verifyCode" class="input" inputmode="numeric" />
            <span v-if="devCode" class="field__hint">{{ t("forgot.devCode") }}: <b>{{ devCode }}</b></span>
          </div>
        </div>
        <div class="card__foot">
          <button class="btn btn--ghost" @click="verifyDialog = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busyVerify" @click="doVerify">{{ t("account.verify") }}</button>
        </div>
      </q-card>
    </q-dialog>
  </AppPage>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { Notify } from "quasar";
import { del, get, post, put } from "../api";
import { refreshMe, session } from "../auth";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import InfoRow from "../components/InfoRow.vue";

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

const emailState = computed(() => {
  if (!session.user?.email) return t("security.emailMissing");
  return session.user.email_verified ? t("security.emailVerified") : t("security.emailNotVerified");
});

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