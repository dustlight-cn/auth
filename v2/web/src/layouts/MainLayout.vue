<template>
  <div class="shell">
    <header class="g-header">
      <div class="g-header__brand" @click="go('/')">
        <img v-if="publicConfig.site_icon" :src="publicConfig.site_icon" class="brand-icon" alt="" />
        <Logo v-else :size="28" />
        <span class="g-header__name">{{ siteName }}</span>
      </div>
      <div class="g-header__spacer" />
      <q-btn class="gt-sm" flat round dense icon="menu_book" @click="go('/docs')">
        <q-tooltip>API 文档</q-tooltip>
      </q-btn>
      <q-btn class="gt-sm" flat round dense icon="translate">
        <q-menu anchor="bottom right" self="top right">
          <q-list class="menu">
            <q-item v-for="item in locales" :key="item.value" clickable @click="setLocale(item.value)">
              <q-item-section>{{ item.label }}</q-item-section>
            </q-item>
          </q-list>
        </q-menu>
      </q-btn>
      <q-btn class="lt-lg" flat round dense icon="menu" @click="drawer = true" />
      <div class="avatar-32" @click="go('/')">
        <img v-if="session.user?.avatar" :src="session.user.avatar" alt="" />
        <span v-else>{{ userInitial }}</span>
        <q-menu anchor="bottom right" self="top right" :offset="[0, 8]">
          <q-list class="menu menu--wide">
            <q-item>
              <q-item-section avatar>
                <div class="avatar-34">
                  <img v-if="session.user?.avatar" :src="session.user.avatar" alt="" />
                  <span v-else>{{ userInitial }}</span>
                </div>
              </q-item-section>
              <q-item-section>
                <q-item-label>{{ session.user?.display_name }}</q-item-label>
                <q-item-label caption>{{ session.user?.email || "@" + session.user?.username }}</q-item-label>
              </q-item-section>
            </q-item>
            <q-separator class="q-my-xs" />
            <q-item clickable @click="go('/')"><q-item-section>个人信息</q-item-section></q-item>
            <q-item clickable @click="go('/security')"><q-item-section>安全</q-item-section></q-item>
            <q-separator class="q-my-xs" />
            <q-item clickable @click="signOutAndGo">
              <q-item-section>{{ t("app.signOut") }}</q-item-section>
            </q-item>
          </q-list>
        </q-menu>
      </div>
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

    <transition name="drawer-fade">
      <div v-if="drawer" class="drawer-backdrop" @click="closeDrawer" />
    </transition>
    <transition name="drawer-slide">
      <aside v-if="drawer" class="drawer-panel" role="dialog" aria-modal="true">
        <div class="drawer-head">
          <img v-if="publicConfig.site_icon" :src="publicConfig.site_icon" class="brand-icon" alt="" />
          <Logo v-else :size="24" />
          <span class="drawer-title">{{ siteName }}</span>
          <button class="icon-btn" type="button" :aria-label="t('common.close')" @click="closeDrawer">
            <q-icon name="close" size="20px" />
          </button>
        </div>
        <nav class="drawer-nav">
          <div class="g-nav__label">{{ t("nav.account") }}</div>
          <div
            v-for="item in accountNav"
            :key="'m-' + item.to"
            class="g-nav__item"
            :class="{ 'is-active': isActive(item.to) }"
            @click="go(item.to)"
          >
            <q-icon :name="item.icon" /><span>{{ t(item.label) }}</span>
          </div>
          <div class="g-nav__label">{{ t("nav.organization") }}</div>
          <div class="g-nav__item" :class="{ 'is-active': isActive('/organizations') }" @click="go('/organizations')">
            <q-icon name="workspaces" /><span>{{ t("nav.organizations") }}</span>
          </div>
          <template v-if="session.user?.is_platform_admin">
            <div class="g-nav__label">{{ t("nav.platform") }}</div>
            <div
              v-for="item in adminNav"
              :key="'m-' + item.to"
              class="g-nav__item"
              :class="{ 'is-active': isActive(item.to) }"
              @click="go(item.to)"
            >
              <q-icon :name="item.icon" /><span>{{ t(item.label) }}</span>
            </div>
          </template>
          <div class="g-nav__label">{{ t("nav.resources") }}</div>
          <div class="g-nav__item" :class="{ 'is-active': isActive('/docs') }" @click="go('/docs')">
            <q-icon name="menu_book" /><span>{{ t("nav.docs") }}</span>
          </div>
          <div class="g-nav__label">{{ t("nav.language") }}</div>
          <div class="drawer-locales">
            <button
              v-for="item in locales"
              :key="'loc-' + item.value"
              class="drawer-locale"
              :class="{ 'is-active': locale === item.value }"
              type="button"
              @click="setLocale(item.value)"
            >
              {{ item.label }}
            </button>
          </div>
        </nav>
      </aside>
    </transition>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import { loadPublicConfig, logout, publicConfig, refreshMe, session } from "../auth";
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

function closeDrawer() {
  drawer.value = false;
}

function go(path: string) {
  closeDrawer();
  if (route.path !== path) router.push(path);
}

// the drawer is a modal on small screens: close it on navigation, Escape and scroll lock
watch(drawer, (open) => {
  document.body.classList.toggle("no-scroll", open);
});
watch(
  () => route.fullPath,
  () => closeDrawer(),
);
function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") closeDrawer();
}
onBeforeUnmount(() => {
  document.body.classList.remove("no-scroll");
  window.removeEventListener("keydown", onKeydown);
});

async function signOutAndGo() {
  await logout();
  router.push("/login");
}

onMounted(() => {
  window.addEventListener("keydown", onKeydown);
  if (!publicConfig.loaded) loadPublicConfig();
  // refresh the cached profile so the header picks up avatar/logo changes made elsewhere
  if (session.user) refreshMe().catch(() => {});
});
</script>