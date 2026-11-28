<template>
  <AppPage>
    <div class="g-hero">
      <div class="g-hero__avatar g-hero__avatar--button" @click="fileInput?.click()">
        <img v-if="avatarUrl" :src="avatarUrl" alt="" />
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
      <div class="cluster">
        <button class="btn btn--secondary" @click="router.push('/security')">{{ t("profile.manage") }}</button>
        <button v-if="avatarUrl" class="btn btn--ghost" @click="removeAvatar">{{ t("account.remove") }}</button>
      </div>
      <input ref="fileInput" type="file" accept="image/png,image/jpeg,image/webp" hidden @change="onAvatar" />
    </div>

    <SectionCard :title="t('profile.basic')" :description="t('profile.basicDesc')">
      <InfoRow icon="badge" :label="t('account.displayName')" :value="session.user?.display_name">
        <template #action>
          <button class="btn btn--text" @click="openEdit">{{ t("common.edit") }}</button>
        </template>
      </InfoRow>
      <InfoRow icon="alternate_email" :label="t('register.username')" :value="session.user?.username" />
      <InfoRow icon="mail" :label="t('account.email')" :value="session.user?.email || t('profile.notSet')">
        <template #action>
          <button class="btn btn--text" @click="openEdit">{{ t("common.edit") }}</button>
        </template>
      </InfoRow>
      <InfoRow icon="fingerprint" :label="t('profile.uid')" :value="session.user?.uid" />
      <InfoRow
        icon="admin_panel_settings"
        :label="t('profile.role')"
        :value="session.user?.is_platform_admin ? t('profile.platformAdmin') : t('profile.regularUser')"
      />
    </SectionCard>

    <SectionCard :title="t('profile.organizations')" :description="t('profile.organizationsDesc')">
      <EmptyState v-if="!groups.length" icon="workspaces" :title="t('home.noGroups')" :text="t('home.noGroupsHint')">
        <template #action>
          <button class="btn btn--primary" @click="router.push('/organizations')">{{ t("org.create") }}</button>
        </template>
      </EmptyState>
      <template v-else>
        <InfoRow
          v-for="group in groups"
          :key="group.gid"
          clickable
          icon="workspaces"
          :label="group.name"
          :value="`${group.slug} · ${roleLabel(group.role)}`"
          @click="goOrg(group)"
        />
        <InfoRow clickable icon="add" :label="t('org.manage')" @click="router.push('/organizations')" />
      </template>
    </SectionCard>

    <q-dialog v-model="editOpen">
      <q-card class="dialog">
        <div class="card__head">
          <div class="grow">
            <div class="card__title">{{ t("profile.editTitle") }}</div>
            <div class="card__desc">{{ t("profile.editDesc") }}</div>
          </div>
        </div>
        <div class="card__body form">
          <div class="field">
            <label class="field__label">{{ t("account.displayName") }}</label>
            <input v-model="form.display_name" class="input" />
          </div>
          <div class="field">
            <label class="field__label">{{ t("account.email") }}</label>
            <input v-model="form.email" class="input" placeholder="you@example.com" />
            <span class="field__hint">{{ t("profile.emailHint") }}</span>
          </div>
        </div>
        <div class="card__foot">
          <button class="btn btn--ghost" @click="editOpen = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busy" @click="saveProfile">{{ t("common.save") }}</button>
        </div>
      </q-card>
    </q-dialog>
  </AppPage>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { useRouter } from "vue-router";
import { Notify } from "quasar";
import { del, patch, upload } from "../api";
import { refreshMe, selectGroup, session, type GroupRef } from "../auth";
import { t } from "../i18n";
import AppPage from "../components/AppPage.vue";
import SectionCard from "../components/SectionCard.vue";
import InfoRow from "../components/InfoRow.vue";
import EmptyState from "../components/EmptyState.vue";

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

function goOrg(group: GroupRef) {
  selectGroup(group);
  router.push(`/organizations/${group.gid}/apps`);
}

function openEdit() {
  form.display_name = session.user?.display_name ?? "";
  form.email = session.user?.email ?? "";
  editOpen.value = true;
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
    await patch("/v2/me", { display_name: form.display_name.trim(), email: form.email.trim() || null });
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