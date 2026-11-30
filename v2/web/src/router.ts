import { createRouter, createWebHashHistory, createWebHistory } from "vue-router";
import { isSignedIn } from "./auth";
import { ApiError } from "./api";
import { showError } from "./errors";
import MainLayout from "./layouts/MainLayout.vue";

// A static deployment (CDN / object storage) cannot rewrite unknown paths to index.html, so it
// opts into the hash router from `config.js`; the same-origin nginx deployment uses history.
// Call this after `loadRuntimeConfig()`.
export function createAppRouter() {
  const runtimeConfig = (globalThis as { __AUTH_CONFIG__?: { router?: string } }).__AUTH_CONFIG__ ?? {};
  const history = runtimeConfig.router === "hash" ? createWebHashHistory() : createWebHistory();
  const router = createRouter({
    history,
  routes: [
    { path: "/login", name: "login", component: () => import("./pages/Login.vue") },
    { path: "/register", name: "register", component: () => import("./pages/Register.vue") },
    { path: "/forgot-password", name: "forgot-password", component: () => import("./pages/ForgotPassword.vue") },
    { path: "/reset-password", name: "reset-password", component: () => import("./pages/ResetPassword.vue") },
    {
      path: "/authorize",
      name: "authorize",
      alias: ["/oauth/authorize"],
      component: () => import("./pages/Authorize.vue"),
    },
    {
      path: "/",
      component: MainLayout,
      children: [
        { path: "", name: "profile", component: () => import("./pages/Profile.vue") },
        { path: "security", name: "security", component: () => import("./pages/Security.vue") },
        { path: "grants", name: "grants", component: () => import("./pages/MyGrants.vue") },
        { path: "apps", name: "personal-apps", component: () => import("./pages/Apps.vue") },
        { path: "organizations", name: "organizations", component: () => import("./pages/Organizations.vue") },
        { path: "organizations/:gid/apps", name: "org-apps", component: () => import("./pages/Apps.vue") },
        { path: "organizations/:gid/members", name: "org-members", component: () => import("./pages/Members.vue") },
        { path: "organizations/:gid/settings", name: "org-settings", component: () => import("./pages/GroupSettings.vue") },
        { path: "admin/users", name: "admin-users", component: () => import("./pages/AdminUsers.vue") },
        { path: "admin/audit", name: "admin-audit", component: () => import("./pages/AdminAudit.vue") },
        { path: "admin/settings", name: "admin-settings", component: () => import("./pages/AdminSettings.vue") },
        { path: "docs", name: "docs", component: () => import("./pages/Docs.vue") },
      ],
    },
    { path: "/:pathMatch(.*)*", redirect: "/" },
    ],
  });

  // A lazy route chunk can fail to load (offline, deploy while the tab was open). Tell the user
  // instead of leaving the click doing nothing.
  router.onError((error) => {
  console.error("navigation failed", error);
  showError(new ApiError("network", 0, { code: -1, message: "navigation failed" }));
});

  router.beforeEach((to) => {
    const publicPages = ["login", "register", "forgot-password", "reset-password"];
    if (!publicPages.includes(String(to.name)) && !isSignedIn()) {
      return { name: "login", query: { redirect: to.fullPath } };
    }
    if (publicPages.includes(String(to.name)) && isSignedIn()) {
      return { name: "profile" };
    }
    return true;
  });

  return router;
}