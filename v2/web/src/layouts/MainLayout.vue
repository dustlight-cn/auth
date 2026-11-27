<template>
  <q-layout view="hHh lpR fFf">
    <q-header elevated class="bg-white text-dark">
      <q-toolbar class="q-gutter-sm">
        <q-btn flat round dense icon="shield" to="/" />
        <q-toolbar-title class="text-subtitle1 text-weight-medium">{{ publicConfig.site_name }}</q-toolbar-title>

        <q-tabs v-if="session.currentGroup" dense no-caps active-color="primary" indicator-color="primary" class="gt-sm">
          <q-route-tab v-for="item in nav" :key="item.to" :to="item.to" :label="t(item.label)" />
        </q-tabs>

        <q-space />

        <q-btn-dropdown flat no-caps icon="groups" :label="session.currentGroup ? session.currentGroup.name : t('home.title')">
          <q-list style="min-width: 280px">
            <q-item v-for="group in groups" :key="group.gid" clickable v-close-popup @click="switchGroup(group)">
              <q-item-section avatar><q-icon name="workspaces" /></q-item-section>
              <q-item-section>
                <q-item-label>{{ group.name }}</q-item-label>
                <q-item-label caption>{{ group.slug }} · {{ t(group.role === "owner" ? "home.roleOwner" : "home.roleMember") }}</q-item-label>
              </q-item-section>
              <q-item-section side v-if="session.currentGroup?.gid === group.gid"><q-icon name="check" color="primary" /></q-item-section>
            </q-item>
            <q-separator />
            <q-item clickable v-close-popup @click="createDialog = true">
              <q-item-section avatar><q-icon name="add" /></q-item-section>
              <q-item-section>{{ t("group.new") }}</q-item-section>
            </q-item>
          </q-list>
        </q-btn-dropdown>

        <q-btn-dropdown flat dense no-caps icon="translate" :label="localeLabel">
          <q-list>
            <q-item v-for="item in locales" :key="item.value" clickable v-close-popup @click="setLocale(item.value)">
              <q-item-section>{{ item.label }}</q-item-section>
            </q-item>
          </q-list>
        </q-btn-dropdown>

        <q-btn-dropdown flat round dense icon="account_circle">
          <q-list style="min-width: 220px">
            <q-item>
              <q-item-section avatar><q-avatar size="32px" color="primary" text-color="white"><img v-if="session.user?.avatar" :src="session.user.avatar" /></q-avatar></q-item-section>
              <q-item-section>
                <q-item-label>{{ session.user?.display_name || session.user?.username }}</q-item-label>
                <q-item-label caption>@{{ session.user?.username }}</q-item-label>
              </q-item-section>
            </q-item>
            <q-separator />
            <q-item clickable v-close-popup to="/account"><q-item-section avatar><q-icon name="person" /></q-item-section><q-item-section>{{ t("nav.account") }}</q-item-section></q-item>
            <q-item clickable v-close-popup to="/grants"><q-item-section avatar><q-icon name="key" /></q-item-section><q-item-section>{{ t("nav.grants") }}</q-item-section></q-item>
            <template v-if="session.user?.is_platform_admin">
              <q-separator />
              <q-item clickable v-close-popup to="/admin/users"><q-item-section avatar><q-icon name="manage_accounts" /></q-item-section><q-item-section>{{ t("nav.adminUsers") }}</q-item-section></q-item>
              <q-item clickable v-close-popup to="/admin/audit"><q-item-section avatar><q-icon name="receipt_long" /></q-item-section><q-item-section>{{ t("nav.adminAudit") }}</q-item-section></q-item>
              <q-item clickable v-close-popup to="/admin/settings"><q-item-section avatar><q-icon name="settings" /></q-item-section><q-item-section>{{ t("settings.platformTitle") }}</q-item-section></q-item>
            </template>
            <q-separator />
            <q-item clickable v-close-popup to="/docs"><q-item-section avatar><q-icon name="menu_book" /></q-item-section><q-item-section>{{ t("nav.docs") }}</q-item-section></q-item>
            <q-separator />
            <q-item clickable v-close-popup @click="signOutAndGo"><q-item-section avatar><q-icon name="logout" /></q-item-section><q-item-section>{{ t("app.signOut") }}</q-item-section></q-item>
          </q-list>
        </q-btn-dropdown>
      </q-toolbar>
    </q-header>

    <q-page-container>
      <router-view />
    </q-page-container>

    <q-dialog v-model="createDialog">
      <q-card style="min-width: 420px">
        <q-card-section class="text-h6">{{ t("group.new") }}</q-card-section>
        <q-card-section class="q-gutter-md">
          <q-input v-model="model.slug" :label="t('group.slug')" filled dense :rules="[required]" />
          <q-input v-model="model.name" :label="t('group.name')" filled dense :rules="[required]" />
          <q-input v-model="model.description" :label="t('group.description')" filled dense />
          <q-toggle v-model="model.is_public" :label="t('group.public')" />
        </q-card-section>
        <q-card-actions align="right">
          <q-btn flat :label="t('common.cancel')" v-close-popup />
          <q-btn color="primary" unelevated :label="t('common.create')" :loading="busy" @click="createGroup" />
        </q-card-actions>
      </q-card>
    </q-dialog>
  </q-layout>
</template>

<script setup lang="ts">
import { computed, reactive, ref } from "vue";
import { useRouter } from "vue-router";
import { Notify } from "quasar";
import { post } from "../api";
import { loadPublicConfig, logout, publicConfig, refreshMe, selectGroup, session, type GroupRef } from "../auth";
import { locale, setLocale, t } from "../i18n";

const router = useRouter();
const createDialog = ref(false);
const busy = ref(false);
const model = reactive({ slug: "", name: "", description: "", is_public: false });
const required = (value: string) => !!value || "required";

const groups = computed<GroupRef[]>(() => session.user?.groups ?? []);
const initial = computed(() => (session.user?.display_name || session.user?.username || "?").slice(0, 1).toUpperCase());
const localeLabel = computed(() => (locale() === "zh" ? "中文(简体)" : "English"));
const locales = [
  { value: "zh" as const, label: "中文(简体)" },
  { value: "en" as const, label: "English" },
];
const nav = computed(() => {
  const items = [
    { to: "/", label: "nav.home" },
    { to: "/apps", label: "nav.apps" },
    { to: "/members", label: "nav.members" },
  ];
  if (session.currentGroup?.role === "owner" || session.user?.is_platform_admin) {
    items.push({ to: "/settings", label: "nav.settings" });
  }
  return items;
});

function switchGroup(group: GroupRef) {
  selectGroup(group);
  if (router.currentRoute.value.path !== "/") router.push("/");
}

async function createGroup() {
  busy.value = true;
  try {
    const group = await post<GroupRef>("/v2/groups", {
      slug: model.slug.trim(),
      name: model.name.trim(),
      description: model.description.trim() || null,
      is_public: model.is_public,
    });
    await refreshMe();
    const created = session.user?.groups?.find((g) => g.gid === group.gid) ?? null;
    if (created) selectGroup(created);
    createDialog.value = false;
    model.slug = "";
    model.name = "";
    model.description = "";
    model.is_public = false;
    Notify.create({ type: "positive", message: t("msg.created") });
    router.push("/apps");
  } catch (error) {
    Notify.create({ type: "negative", message: (error as Error).message });
  } finally {
    busy.value = false;
  }
}

async function signOutAndGo() {
  await logout();
  router.push("/login");
}
</script>