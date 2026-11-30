import { createApp } from "vue";
import { Quasar, Notify, Dialog } from "quasar";
import "@quasar/extras/material-icons/material-icons.css";
import "quasar/dist/quasar.prod.css";
import "./styles/app.css";
import App from "./App.vue";
import { createAppRouter } from "./router";
import { loadRuntimeConfig } from "./config";
import { i18n } from "./i18n";
import { restoreSession, signOut } from "./auth";
import { onUnauthorized, setApiBase, watchTokenStorage } from "./api";
import { showError } from "./errors";

const app = createApp(App);

// Static deployments point at a remote API and may prefer hash routing; load that first so the
// first request and the router both see it.
async function boot() {
  const runtime = await loadRuntimeConfig();
  setApiBase(runtime.apiBase ?? "");
  // restore the persisted session before the router guard runs
  restoreSession();
  // another tab refreshing the token must be visible here too
  watchTokenStorage();
  const router = createAppRouter();

// One place decides what happens when the credentials stop working: clear the session and send
// the user to the sign-in page with a reason, instead of leaving broken screens around.
onUnauthorized(() => {
  signOut(false);
  // A full reload guarantees a clean state (no half-rendered pages) and keeps the reason so the
  // sign-in page can explain what happened.
  const current = window.location.pathname + window.location.search;
  if (!current.startsWith("/login")) {
    window.location.replace(`/login?reason=expired&redirect=${encodeURIComponent(current)}`);
  }
});

app.config.errorHandler = (error) => {
  console.error(error);
  showError(error);
};
window.addEventListener("unhandledrejection", (event) => {
  console.error(event.reason);
  showError(event.reason);
});

  app
    .use(Quasar, { plugins: { Notify, Dialog }, config: { notify: { position: "top", timeout: 2500 } } })
    .use(router)
    .use(i18n)
    .mount("#app");
}

void boot();