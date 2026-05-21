import { defineConfig } from "vite";

export default defineConfig({
  // Dev derrière scripts/dev-proxy.mjs : HMR WS sur "/" mais reporté au
  // port 3000 (proxy) pour que le navigateur s'y connecte.
  server: process.env.DEV_BEHIND_PROXY
    ? {
        host: "127.0.0.1",
        port: Number(process.env.SITE_PORT || 5174),
        strictPort: true,
        hmr: {
          clientPort: Number(process.env.PROXY_PORT || 3000),
        },
      }
    : undefined,
});
