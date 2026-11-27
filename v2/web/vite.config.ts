import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import { quasar } from "@quasar/vite-plugin";

// Same-origin deployment: nginx serves the SPA and proxies the API paths.
// During development the proxy below forwards those paths to the v2 server.
const backend = process.env.BACKEND_URL || "http://127.0.0.1:8090";

export default defineConfig({
  plugins: [
    vue(),
    // registers the Quasar components/directives that are actually used
    quasar({ sassVariables: false }),
  ],
  server: {
    port: 5173,
    proxy: {
      "/v2": backend,
      "/oauth": backend,
      "/userinfo": backend,
      "/jwks": backend,
      "/.well-known": backend,
    },
  },
  build: { outDir: "dist", sourcemap: false },
});