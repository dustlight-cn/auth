<template>
  <div class="shell">
    <header class="g-header">
      <div class="g-header__brand" @click="go('/')">
        <img
          v-if="publicConfig.site_icon"
          :src="publicConfig.site_icon"
          style="width: 28px; height: 28px; object-fit: contain; border-radius: 6px"
        />
        <Logo v-else :size="28" />
        <span class="g-header__name">{{ siteName }}</span>
      </div>
      <div class="g-header__spacer" />
      <q-btn flat round dense icon="menu_book" @click="go('/docs')">
        <q-tooltip>API 文档</q-tooltip>
      </q-btn>
      <q-btn flat round dense icon="translate">
        <q-menu anchor="bottom right" self="top right">
          <q-list style="min-width: 160px" class="q-pa-xs">
            <q-item v-for="item in locales" :key="item.value" clickable @click="setLocale(item.value)">
              <q-item-section style="font-size: 13px">{{ item.label }}</q-item-section>
            </q-item>
          </q-list>
        </q-menu>
      </q-btn>
      <q-btn flat round dense class="lt-lg" icon="menu" @click="drawer = true" />
      <q-avatar size="32px" style="background: var(--blue-50); color: var(--blue); font-weight: 500; cursor: pointer">
        <img v-if="session.user?.avatar" :src="session.user.avatar" />
        <span v-else>{{ userInitial }}</span>
        <q-menu anchor="bottom right" self="top right" :offset="[0, 8]">
          <q-list style="min-width: 260px" class="q-pa-xs">
            <q-item>
              <q-item-section avatar>
                <q-avatar size="34px" style="background: var(--blue-50); color: var(--blue); font-weight: 500">
                  <img v-if="session.user?.avatar" :src="session.user.avatar" />
                  <span v-else>{{ userInitial }}</span>
                </q-avatar>
              </q-item-section>
              <q-item-section>
                <q-item-label style="font-size: 14px; font-weight: 500">{{ session.user?.display_name }}</q-item-label>
                <q-item-label caption>{{ session.user?.email || "@" + session.user?.username }}</q-item-label>
              </q-item-section>
            </q-item>
            <q-separator class="q-my-xs" />
            <q-item clickable @click="go('/')"><q-item-section>个人信息</q-item-section></q-item>
            <q-item clickable @click="go('/security')"><q-item-section>安全</q-item-section></q-item>
            <q-separator class="q-my-xs" />
            <q-item clickable @click="signOutAndGo">
              <q-item-section style="font-size: 13px">{{ t("app.signOut") }}</q-item-section>
            </q-item>
          </q-list>
        </q-menu>
      </q-avatar>
    </header>

    <div class="g-body">
      <nav class="g-nav">
        <div class="g-nav__label">账号</div>
        <div
          v-for="item in accountNav"
          :key="item.to"
          class="g-nav__item"
          :class="{ 'is-active': isActive(item.to) }"
          @click="go(item.to)"
        >
          <q-icon :name="item.icon" /><span>{{ t(item.label) }}</span>
        </div>

        <div class="g-nav__label">组织</div>
        <div class="g-nav__item" :class="{ 'is-active': isActive('/organizations') }" @click="go('/organizations')">
          <q-icon name="workspaces" /><span>{{ t("nav.organizations") }}</span>
        </div>

        <template v-if="session.user?.is_platform_admin">
          <div class="g-nav__label">平台</div>
          <div
            v-for="item in adminNav"
            :key="item.to"
            class="g-nav__item"
            :class="{ 'is-active': isActive(item.to) }"
            @click="go(item.to)"
          >
            <q-icon :name="item.icon" /><span>{{ t(item.label) }}</span>
          </div>
        </template>

        <div class="g-nav__label">资源</div>
        <div class="g-nav__item" :class="{ 'is-active': isActive('/docs') }" @click="go('/docs')">
          <q-icon name="menu_book" /><span>{{ t("nav.docs") }}</span>
        </div>
      </nav>

      <main class="g-main">
        <div class="g-content">
          <router-view />
        </div>
      </main>
    </div>

    <q-drawer v-model="drawer" side="left" :width="260" class="bg-white lt-lg">
      <div class="g-header__brand" style="padding: 18px 20px">
        <Logo :size="26" />
        <span class="g-header__name" style="font-size: 17px">{{ siteName }}</span>
      </div>
      <nav style="padding: 0 12px">
        <div class="g-nav__label">账号</div>
        <div v-for="item in accountNav" :key="'m-' + item.to" class="g-nav__item" :class="{ 'is-active': isActive(item.to) }" @click="go(item.to)">
          <q-icon :name="item.icon" /><span>{{ t(item.label) }}</span>
        </div>
        <div class="g-nav__label">组织</div>
        <div class="g-nav__item" :class="{ 'is-active': isActive('/organizations') }" @click="go('/organizations')">
          <q-icon name="workspaces" /><span>{{ t("nav.organizations") }}</span>
        </div>
        <template v-if="session.user?.is_platform_admin">
          <div class="g-nav__label">平台</div>
          <div v-for="item in adminNav" :key="'m-' + item.to" class="g-nav__item" :class="{ 'is-active': isActive(item.to) }" @click="go(item.to)">
            <q-icon :name="item.icon" /><span>{{ t(item.label) }}</span>
          </div>
        </template>
      </nav>
    </q-drawer>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import { loadPublicConfig, logout, publicConfig, session } from "../auth";
import { locale, setLocale, t } from "../i18n";
import Logo from "../components/Logo.vue";

const route = useRoute();
const router = useRouter();
const drawer = ref(false);

const siteName = computed(() => (publicConfig.loaded ? publicConfig.site_name : "Dustlight 账号"));
const userInitial = computed(() =>
  (session.user?.display_name || session.user?.username || "?").slice(0, 1).toUpperCase(),
);
const locales = [
  { value: "zh" as const, label: "中文(简体)" },
  { value: "en" as const, label: "English" },
];
const accountNav = [
  { to: "/", icon: "person", label: "nav.profile" },
  { to: "/security", icon: "shield", label: "nav.security" },
  { to: "/grants", icon: "apps", label: "nav.grants" },
];
const adminNav = [
  { to: "/admin/users", icon: "manage_accounts", label: "nav.adminUsers" },
  { to: "/admin/audit", icon: "receipt_long", label: "nav.adminAudit" },
  { to: "/admin/settings", icon: "settings", label: "nav.adminSettings" },
];

function isActive(path: string) {
  return path === "/" ? route.path === "/" : route.path.startsWith(path);
}

function go(path: string) {
  drawer.value = false;
  if (route.path !== path) router.push(path);
}

async function signOutAndGo() {
  await logout();
  router.push("/login");
}

onMounted(() => {
  if (!publicConfig.loaded) loadPublicConfig();
});
</script>