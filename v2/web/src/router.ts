import { createRouter, createWebHistory } from "vue-router";
import { isSignedIn } from "./auth";
import MainLayout from "./layouts/MainLayout.vue";

export const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: "/login", name: "login", component: () => import("./pages/Login.vue") },
    { path: "/register", name: "register", component: () => import("./pages/Register.vue") },
    { path: "/forgot-password", name: "forgot-password", component: () => import("./pages/ForgotPassword.vue") },
    { path: "/reset-password", name: "reset-password", component: () => import("./pages/ResetPassword.vue") },
    {
      path: "/",
      component: MainLayout,
      children: [
        { path: "", name: "home", component: () => import("./pages/Home.vue") },
        { path: "apps", name: "apps", component: () => import("./pages/Apps.vue") },
        { path: "members", name: "members", component: () => import("./pages/Members.vue") },
        { path: "settings", name: "settings", component: () => import("./pages/GroupSettings.vue") },
        { path: "grants", name: "grants", component: () => import("./pages/MyGrants.vue") },
        { path: "account", name: "account", component: () => import("./pages/MyAccount.vue") },
        { path: "docs", name: "docs", component: () => import("./pages/Docs.vue") },
        { path: "admin/users", name: "admin-users", component: () => import("./pages/AdminUsers.vue") },
        { path: "admin/audit", name: "admin-audit", component: () => import("./pages/AdminAudit.vue") },
        { path: "admin/settings", name: "admin-settings", component: () => import("./pages/AdminSettings.vue") },
      ],
    },
    { path: "/:pathMatch(.*)*", redirect: "/" },
  ],
});

router.beforeEach((to) => {
  const publicPages = ["login", "register", "forgot-password", "reset-password"];
  if (!publicPages.includes(String(to.name)) && !isSignedIn()) {
    return { name: "login", query: { redirect: to.fullPath } };
  }
  if (publicPages.includes(String(to.name)) && isSignedIn()) {
    return { name: "home" };
  }
  return true;
});