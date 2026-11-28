import { createApp } from "vue";
import { Quasar, Notify, Dialog } from "quasar";
import "@quasar/extras/material-icons/material-icons.css";
import "quasar/dist/quasar.prod.css";
import "./styles/app.css";
import App from "./App.vue";
import { router } from "./router";
import { i18n } from "./i18n";
import { restoreSession, signOut } from "./auth";
import { onUnauthorized } from "./api";
import { showError } from "./errors";

// restore the persisted session before the router guard runs
restoreSession();

const app = createApp(App);

// One place decides what happens when the credentials stop working: clear the session and send
// the user to the sign-in page with a reason, instead of leaving broken screens around.
onUnauthorized(() => {
  signOut();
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