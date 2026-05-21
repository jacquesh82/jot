import { defineConfig } from "vite";
import preact from "@preact/preset-vite";

export default defineConfig({
  base: "/demo/",
  // devToolsEnabled:false désactive transform-hook-names — incompatible avec
  // zimmerframe@1.1.4 (CJS exports retirés), cf. erreur dev preset-vite@2.10.
  plugins: [preact({ devToolsEnabled: false })],
  build: { outDir: "dist", emptyOutDir: true },
  // Dev derrière scripts/dev-proxy.mjs : HMR WS sur /demo/ pour que le proxy
  // route correctement vers cette instance vite (cf. routeWs).
  server: process.env.DEV_BEHIND_PROXY
    ? {
        host: "127.0.0.1",
        port: Number(process.env.SPA_PORT || 5173),
        strictPort: true,
        hmr: {
          path: "/demo/",
          clientPort: Number(process.env.PROXY_PORT || 3000),
        },
      }
    : undefined,
});
