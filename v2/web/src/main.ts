import { createApp } from "vue";
import { Quasar, Notify, Dialog } from "quasar";
import "@quasar/extras/material-icons/material-icons.css";
import "quasar/dist/quasar.prod.css";
import "./styles/app.css";
import App from "./App.vue";
import { router } from "./router";
import { i18n } from "./i18n";
import { restoreSession } from "./auth";

// restore the persisted session before the router guard runs
restoreSession();

createApp(App)
  .use(Quasar, { plugins: { Notify, Dialog }, config: { notify: { position: "top", timeout: 2500 } } })
  .use(router)
  .use(i18n)
  .mount("#app");