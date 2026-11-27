<template>
  <div>
    <div class="g-hero">
      <div class="g-hero__avatar g-hero__avatar--button" @click="fileInput?.click()">
        <img v-if="avatarUrl" :src="avatarUrl" />
        <span v-else>{{ initial }}</span>
        <div class="g-hero__camera"><q-icon name="photo_camera" size="15px" /></div>
      </div>
      <div class="g-hero__name">{{ session.user?.display_name }}</div>
      <div class="g-hero__email">
        <span>{{ session.user?.email || "@" + session.user?.username }}</span>
        <span v-if="session.user?.email" class="chip" :class="session.user.email_verified ? 'chip--success' : 'chip--warning'">
          {{ t(session.user.email_verified ? "account.verified" : "account.unverified") }}
        </span>
      </div>
      <div class="g-hero__actions">
        <button class="btn btn--secondary" @click="goSecurity">{{ t("profile.manage") }}</button>
        <button v-if="avatarUrl" class="btn btn--ghost" @click="removeAvatar">{{ t("account.remove") }}</button>
      </div>
      <input ref="fileInput" type="file" accept="image/png,image/jpeg,image/webp" style="display: none" @change="onAvatar" />
    </div>

    <div class="g-card">
      <div class="g-card__head">
        <div class="g-card__title">{{ t("profile.basic") }}</div>
        <div class="g-card__desc">{{ t("profile.basicDesc") }}</div>
      </div>
      <div class="g-card__body">
        <div class="g-row">
          <div class="g-row__icon"><q-icon name="badge" size="20px" /></div>
          <div class="g-row__main">
            <div class="g-row__label">{{ t("account.displayName") }}</div>
            <div class="g-row__value">{{ session.user?.display_name }}</div>
          </div>
          <div class="g-row__side"><button class="btn btn--text" @click="editOpen = true">{{ t("common.edit") }}</button></div>
        </div>
        <div class="g-row">
          <div class="g-row__icon"><q-icon name="alternate_email" size="20px" /></div>
          <div class="g-row__main">
            <div class="g-row__label">{{ t("register.username") }}</div>
            <div class="g-row__value">{{ session.user?.username }}</div>
          </div>
        </div>
        <div class="g-row">
          <div class="g-row__icon"><q-icon name="mail" size="20px" /></div>
          <div class="g-row__main">
            <div class="g-row__label">{{ t("account.email") }}</div>
            <div class="g-row__value">{{ session.user?.email || t("profile.notSet") }}</div>
          </div>
          <div class="g-row__side">
            <button class="btn btn--text" @click="editOpen = true">{{ t("common.edit") }}</button>
          </div>
        </div>
        <div class="g-row">
          <div class="g-row__icon"><q-icon name="fingerprint" size="20px" /></div>
          <div class="g-row__main">
            <div class="g-row__label">{{ t("profile.uid") }}</div>
            <div class="g-row__value" style="font-family: ui-monospace, monospace">{{ session.user?.uid }}</div>
          </div>
        </div>
        <div class="g-row">
          <div class="g-row__icon"><q-icon name="admin_panel_settings" size="20px" /></div>
          <div class="g-row__main">
            <div class="g-row__label">{{ t("profile.role") }}</div>
            <div class="g-row__value">{{ session.user?.is_platform_admin ? t("profile.platformAdmin") : t("profile.regularUser") }}</div>
          </div>
        </div>
      </div>
    </div>

    <div class="g-card">
      <div class="g-card__head">
        <div class="g-card__title">{{ t("profile.organizations") }}</div>
        <div class="g-card__desc">{{ t("profile.organizationsDesc") }}</div>
      </div>
      <div class="g-card__body">
        <div v-if="!groups.length" class="g-row">
          <div class="g-row__icon"><q-icon name="workspaces" size="20px" /></div>
          <div class="g-row__main">
            <div class="g-row__label">{{ t("home.noGroups") }}</div>
            <div class="g-row__value">{{ t("home.noGroupsHint") }}</div>
          </div>
        </div>
        <div v-for="group in groups" :key="group.gid" class="g-row g-row--link" @click="goOrg(group)">
          <div class="g-row__icon" style="color: var(--blue)"><q-icon name="workspaces" size="20px" /></div>
          <div class="g-row__main">
            <div class="g-row__label">{{ group.name }}</div>
            <div class="g-row__value">{{ group.slug }} · {{ roleLabel(group.role) }}</div>
          </div>
          <div class="g-row__side"><q-icon name="chevron_right" size="20px" /></div>
        </div>
        <div class="g-row g-row--link" @click="router.push('/organizations')">
          <div class="g-row__icon"><q-icon name="add" size="20px" /></div>
          <div class="g-row__main"><div class="g-row__label">{{ t("org.manage") }}</div></div>
          <div class="g-row__side"><q-icon name="chevron_right" size="20px" /></div>
        </div>
      </div>
    </div>

    <q-dialog v-model="editOpen">
      <q-card style="width: 440px; max-width: 94vw">
        <div class="g-card__head"><div class="g-card__title">{{ t("profile.editTitle") }}</div><div class="g-card__desc">{{ t("profile.editDesc") }}</div></div>
        <q-card-section class="q-gutter-md" style="padding: 16px 24px">
          <div class="field"><div class="field__label">{{ t("account.displayName") }}</div><input v-model="form.display_name" class="input" /></div>
          <div class="field"><div class="field__label">{{ t("account.email") }}</div><input v-model="form.email" class="input" placeholder="you@example.com" /><div class="field__hint">{{ t("profile.emailHint") }}</div></div>
        </q-card-section>
        <q-card-actions style="padding: 8px 24px 20px" align="right">
          <button class="btn btn--ghost" @click="editOpen = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busy" @click="saveProfile">{{ t("common.save") }}</button>
        </q-card-actions>
      </q-card>
    </q-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { useRouter } from "vue-router";
import { Notify } from "quasar";
import { del, patch, upload } from "../api";
import { refreshMe, selectGroup, session, type GroupRef } from "../auth";
import { t } from "../i18n";

const router = useRouter();
const editOpen = ref(false);
const busy = ref(false);
const fileInput = ref<HTMLInputElement | null>(null);
const avatarVersion = ref(Date.now());
const form = reactive({ display_name: "", email: "" });

const groups = computed<GroupRef[]>(() => session.user?.groups ?? []);
const initial = computed(() => (session.user?.display_name || session.user?.username || "?").slice(0, 1).toUpperCase());
const avatarUrl = computed(() => (session.user?.avatar ? `${session.user.avatar}?v=${avatarVersion.value}` : null));

function roleLabel(role?: string) {
  return role === "owner" ? t("home.roleOwner") : t("home.roleMember");
}

function goSecurity() {
  router.push("/security");
}

function goOrg(group: GroupRef) {
  selectGroup(group);
  router.push(`/organizations/${group.gid}/apps`);
}

onMounted(() => {
  form.display_name = session.user?.display_name ?? "";
  form.email = session.user?.email ?? "";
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

async function saveProfile() {
  busy.value = true;
  try {
    await patch("/v2/me", {
      display_name: form.display_name.trim(),
      email: form.email.trim() || null,
    });
    await refreshMe();
    editOpen.value = false;
    Notify.create({ type: "positive", message: t("msg.saved") });
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busy.value = false;
  }
}
</script>