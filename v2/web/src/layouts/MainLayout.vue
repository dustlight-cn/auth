<template>
  <div class="shell">
    <aside class="sidebar">
      <div class="sidebar__brand">
        <Logo :size="30" />
        <div>
          <div class="sidebar__brand-name">{{ siteName }}</div>
          <div class="sidebar__brand-sub">AUTH CONSOLE</div>
        </div>
      </div>

      <div class="org-switch">
        <div class="org-switch__avatar">{{ orgInitial }}</div>
        <div style="flex: 1; min-width: 0">
          <div class="org-switch__name ellipsis">{{ currentOrgName }}</div>
          <div class="org-switch__meta">{{ currentOrgMeta }}</div>
        </div>
        <q-icon name="unfold_more" size="16px" class="text-grey-5" />
        <q-menu anchor="bottom left" self="top left" :offset="[0, 6]">
          <q-list style="min-width: 268px" class="q-pa-xs">
            <q-item v-for="group in groups" :key="group.gid" clickable @click="switchGroup(group)">
              <q-item-section avatar>
                <div class="org-switch__avatar" style="width: 26px; height: 26px; flex-basis: 26px; font-size: 11px">
                  {{ (group.name || "?").slice(0, 1).toUpperCase() }}
                </div>
              </q-item-section>
              <q-item-section>
                <q-item-label style="font-size: 13px; font-weight: 600">{{ group.name }}</q-item-label>
                <q-item-label caption style="font-size: 11.5px">{{ group.slug }} · {{ roleLabel(group.role) }}</q-item-label>
              </q-item-section>
              <q-item-section side v-if="session.currentGroup?.gid === group.gid">
                <q-icon name="check" size="16px" color="primary" />
              </q-item-section>
            </q-item>
            <q-item v-if="!groups.length" class="text-grey-6">
              <q-item-section style="font-size: 12.5px">{{ t("home.noGroups") }}</q-item-section>
            </q-item>
            <q-separator class="q-my-xs" />
            <q-item clickable @click="createDialog = true">
              <q-item-section avatar><q-icon name="add" size="18px" /></q-item-section>
              <q-item-section style="font-size: 13px">{{ t("group.new") }}</q-item-section>
            </q-item>
          </q-list>
        </q-menu>
      </div>

      <nav class="nav">
        <div v-if="session.currentGroup" class="nav__label">{{ t("nav.organization") }}</div>
        <div
          v-for="item in orgNav"
          v-show="!item.ownerOnly || canManageGroup"
          :key="item.to"
          class="nav__item"
          :class="{ 'is-active': isActive(item.to) }"
          @click="go(item.to)"
        >
          <q-icon :name="item.icon" /><span>{{ t(item.label) }}</span>
        </div>

        <div class="nav__label">{{ t("nav.personal") }}</div>
        <div
          v-for="item in personalNav"
          :key="item.to"
          class="nav__item"
          :class="{ 'is-active': isActive(item.to) }"
          @click="go(item.to)"
        >
          <q-icon :name="item.icon" /><span>{{ t(item.label) }}</span>
        </div>

        <template v-if="session.user?.is_platform_admin">
          <div class="nav__label">{{ t("nav.platform") }}</div>
          <div
            v-for="item in adminNav"
            :key="item.to"
            class="nav__item"
            :class="{ 'is-active': isActive(item.to) }"
            @click="go(item.to)"
          >
            <q-icon :name="item.icon" /><span>{{ t(item.label) }}</span>
          </div>
        </template>

        <div class="nav__label">{{ t("nav.resources") }}</div>
        <div class="nav__item" :class="{ 'is-active': isActive('/docs') }" @click="go('/docs')">
          <q-icon name="menu_book" /><span>{{ t("nav.docs") }}</span>
        </div>
      </nav>

      <div class="sidebar__footer">
        <q-avatar size="32px" style="background: var(--brand-50); color: var(--brand-700); font-weight: 700">
          <img v-if="session.user?.avatar" :src="session.user.avatar" />
          <span v-else>{{ userInitial }}</span>
        </q-avatar>
        <div style="flex: 1; min-width: 0">
          <div class="sidebar__user-name ellipsis">{{ session.user?.display_name || session.user?.username }}</div>
          <div class="sidebar__user-meta">@{{ session.user?.username }}</div>
        </div>
        <q-icon name="more_vert" size="18px" class="text-grey-5" />
        <q-menu anchor="top right" self="bottom right" :offset="[0, -4]">
          <q-list style="min-width: 210px" class="q-pa-xs">
            <q-item clickable @click="go('/account')">
              <q-item-section avatar><q-icon name="person" size="18px" /></q-item-section>
              <q-item-section style="font-size: 13px">{{ t("nav.account") }}</q-item-section>
            </q-item>
            <q-item clickable @click="go('/grants')">
              <q-item-section avatar><q-icon name="key" size="18px" /></q-item-section>
              <q-item-section style="font-size: 13px">{{ t("nav.grants") }}</q-item-section>
            </q-item>
            <q-separator class="q-my-xs" />
            <q-item clickable @click="signOutAndGo">
              <q-item-section avatar><q-icon name="logout" size="18px" /></q-item-section>
              <q-item-section style="font-size: 13px">{{ t("app.signOut") }}</q-item-section>
            </q-item>
          </q-list>
        </q-menu>
      </div>
    </aside>

    <main class="main">
      <header class="topbar">
        <q-btn class="lt-lg" flat round dense icon="menu" @click="drawer = true" />
        <div style="min-width: 0">
          <div class="topbar__title">{{ pageTitle }}</div>
          <div class="topbar__sub ellipsis">{{ pageSubtitle }}</div>
        </div>
        <div class="topbar__spacer" />
        <q-btn flat dense no-caps icon="translate" :label="localeLabel">
          <q-menu anchor="bottom right" self="top right">
            <q-list style="min-width: 160px" class="q-pa-xs">
              <q-item v-for="item in locales" :key="item.value" clickable @click="setLocale(item.value)">
                <q-item-section style="font-size: 13px">{{ item.label }}</q-item-section>
              </q-item>
            </q-list>
          </q-menu>
        </q-btn>
        <q-avatar
          size="30px"
          style="background: var(--brand-50); color: var(--brand-700); font-weight: 700; cursor: pointer"
          @click="go('/account')"
        >
          <img v-if="session.user?.avatar" :src="session.user.avatar" />
          <span v-else>{{ userInitial }}</span>
        </q-avatar>
      </header>

      <div class="page">
        <router-view />
      </div>
    </main>

    <q-drawer v-model="drawer" side="left" :width="264" class="bg-white lt-lg">
      <div class="sidebar__brand">
        <Logo :size="28" />
        <div class="sidebar__brand-name">{{ siteName }}</div>
      </div>
      <nav class="nav">
        <div class="nav__label">{{ t("nav.organization") }}</div>
        <div
          v-for="item in orgNav"
          v-show="!item.ownerOnly || canManageGroup"
          :key="'m-' + item.to"
          class="nav__item"
          :class="{ 'is-active': isActive(item.to) }"
          @click="go(item.to)"
        >
          <q-icon :name="item.icon" /><span>{{ t(item.label) }}</span>
        </div>
        <div class="nav__label">{{ t("nav.personal") }}</div>
        <div
          v-for="item in personalNav"
          :key="'m-' + item.to"
          class="nav__item"
          :class="{ 'is-active': isActive(item.to) }"
          @click="go(item.to)"
        >
          <q-icon :name="item.icon" /><span>{{ t(item.label) }}</span>
        </div>
        <template v-if="session.user?.is_platform_admin">
          <div class="nav__label">{{ t("nav.platform") }}</div>
          <div
            v-for="item in adminNav"
            :key="'m-' + item.to"
            class="nav__item"
            :class="{ 'is-active': isActive(item.to) }"
            @click="go(item.to)"
          >
            <q-icon :name="item.icon" /><span>{{ t(item.label) }}</span>
          </div>
        </template>
      </nav>
    </q-drawer>

    <q-dialog v-model="createDialog">
      <q-card style="width: 440px; max-width: 92vw">
        <div class="card__head" style="border: 0; padding-bottom: 4px">
          <div>
            <div class="card__title">{{ t("group.new") }}</div>
            <div class="card__desc">{{ t("group.newHint") }}</div>
          </div>
        </div>
        <q-card-section class="q-gutter-md" style="padding: 16px 20px">
          <div class="field">
            <div class="field__label">{{ t("group.name") }}</div>
            <input v-model="model.name" class="input" :placeholder="t('group.namePlaceholder')" />
          </div>
          <div class="field">
            <div class="field__label">{{ t("group.slug") }}</div>
            <input v-model="model.slug" class="input" placeholder="my-team" />
            <div class="field__hint">{{ t("group.slugHint") }}</div>
          </div>
          <div class="field">
            <div class="field__label">{{ t("group.description") }}</div>
            <input v-model="model.description" class="input" />
          </div>
          <q-toggle v-model="model.is_public" :label="t('group.public')" dense />
        </q-card-section>
        <q-card-actions style="padding: 12px 20px 18px" align="right">
          <button class="btn btn--secondary" @click="createDialog = false">{{ t("common.cancel") }}</button>
          <button class="btn btn--primary" :disabled="busy" @click="createGroup">{{ t("common.create") }}</button>
        </q-card-actions>
      </q-card>
    </q-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { Notify } from "quasar";
import { post } from "../api";
import { loadPublicConfig, logout, publicConfig, refreshMe, selectGroup, session, ui, type GroupRef } from "../auth";
import { locale, setLocale, t } from "../i18n";
import Logo from "../components/Logo.vue";

const route = useRoute();
const router = useRouter();
const drawer = ref(false);
const createDialog = computed({
  get: () => ui.createGroupOpen,
  set: (value: boolean) => (ui.createGroupOpen = value),
});
const busy = ref(false);
const model = reactive({ slug: "", name: "", description: "", is_public: false });

const groups = computed<GroupRef[]>(() => session.user?.groups ?? []);
const siteName = computed(() => (publicConfig.loaded ? publicConfig.site_name : t("app.account")));
const userInitial = computed(() =>
  (session.user?.display_name || session.user?.username || "?").slice(0, 1).toUpperCase(),
);
const orgInitial = computed(() => (currentOrgName.value || "?").slice(0, 1).toUpperCase());
const currentOrgName = computed(() => session.currentGroup?.name ?? t("nav.noOrg"));
const currentOrgMeta = computed(() =>
  session.currentGroup ? `${session.currentGroup.slug} · ${roleLabel(session.currentGroup.role)}` : t("nav.createOrg"),
);
const canManageGroup = computed(
  () => session.currentGroup?.role === "owner" || session.user?.is_platform_admin === true,
);
const localeLabel = computed(() => (locale() === "zh" ? "中文(简体)" : "English"));
const locales = [
  { value: "zh" as const, label: "中文(简体)" },
  { value: "en" as const, label: "English" },
];

const orgNav = [
  { to: "/", icon: "space_dashboard", label: "nav.home" },
  { to: "/apps", icon: "apps", label: "nav.apps" },
  { to: "/members", icon: "group", label: "nav.members" },
  { to: "/settings", icon: "tune", label: "nav.settings", ownerOnly: true },
];
const personalNav = [
  { to: "/grants", icon: "key", label: "nav.grants" },
  { to: "/account", icon: "person", label: "nav.account" },
];
const adminNav = [
  { to: "/admin/users", icon: "manage_accounts", label: "nav.adminUsers" },
  { to: "/admin/audit", icon: "receipt_long", label: "nav.adminAudit" },
  { to: "/admin/settings", icon: "settings", label: "nav.adminSettings" },
];

const pageMeta: Record<string, { title: string; sub: string }> = {
  home: { title: "nav.home", sub: "page.homeSub" },
  apps: { title: "nav.apps", sub: "page.appsSub" },
  members: { title: "nav.members", sub: "page.membersSub" },
  settings: { title: "nav.settings", sub: "page.settingsSub" },
  grants: { title: "nav.grants", sub: "page.grantsSub" },
  account: { title: "nav.account", sub: "page.accountSub" },
  "admin-users": { title: "nav.adminUsers", sub: "page.adminUsersSub" },
  "admin-audit": { title: "nav.adminAudit", sub: "page.adminAuditSub" },
  "admin-settings": { title: "nav.adminSettings", sub: "page.adminSettingsSub" },
  docs: { title: "nav.docs", sub: "page.docsSub" },
};
const pageTitle = computed(() => {
  const name = String(route.name ?? "home");
  return t(pageMeta[name]?.title ?? "nav.home");
});
const pageSubtitle = computed(() => {
  const name = String(route.name ?? "home");
  if (name.startsWith("admin-")) return t("nav.platform");
  if (name === "docs") return t("nav.resources");
  if (session.currentGroup) {
    return `${session.currentGroup.name} · ${roleLabel(session.currentGroup.role)}`;
  }
  return t("nav.personal");
});

function isActive(path: string) {
  return path === "/" ? route.path === "/" : route.path.startsWith(path);
}

function go(path: string) {
  drawer.value = false;
  router.push(path);
}

function roleLabel(role?: string) {
  return role === "owner" ? t("home.roleOwner") : t("home.roleMember");
}

function switchGroup(group: GroupRef) {
  selectGroup(group);
  if (route.path !== "/") router.push("/");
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

onMounted(() => {
  if (!publicConfig.loaded) loadPublicConfig();
});
</script>