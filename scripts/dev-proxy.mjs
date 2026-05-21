#!/usr/bin/env node
// Reverse proxy dev mode : un seul port exposé (3000) → 3 upstreams
//   /demo/*                              → SPA vite        (SPA_PORT)
//   /api routes (cf. API_PREFIXES)       → jot-server      (API_PORT)
//   tout le reste                        → website vite    (SITE_PORT)
//
// WebSocket (HMR) routé par chemin : /demo → SPA, sinon website.
// Aucune dépendance npm — Node ≥ 18 (modules natifs http + net).

import http from "node:http";
import net from "node:net";
import { URL } from "node:url";

const PORT = parseInt(process.env.PROXY_PORT || "3000", 10);
const API_PORT = parseInt(process.env.API_PORT || "3001", 10);
const SPA_PORT = parseInt(process.env.SPA_PORT || "5173", 10);
const SITE_PORT = parseInt(process.env.SITE_PORT || "5174", 10);

// Chemins envoyés à l'API (jot-server). Tout ce qui ne match pas /demo/* et
// qui n'est pas dans cette liste va au website (clients/website).
const API_PREFIXES = [
  "/health",
  "/register",
  "/auth/",
  "/invites",
  "/link/",
  "/identity",
  "/notes",
  "/pages",
  "/links/",
  "/blocks",
  "/tags",
  "/boards",
  "/embeddings",
  "/oauth/",
  "/.well-known/",
  "/mcp",
  "/swagger-ui",
  "/api-docs",
];

function routeHttp(pathname) {
  if (pathname === "/demo" || pathname.startsWith("/demo/")) return SPA_PORT;
  for (const p of API_PREFIXES) {
    if (pathname === p.replace(/\/$/, "") || pathname.startsWith(p)) return API_PORT;
  }
  return SITE_PORT;
}

function routeWs(pathname) {
  if (pathname === "/demo" || pathname.startsWith("/demo/")) return SPA_PORT;
  if (pathname.startsWith("/mcp")) return API_PORT;
  return SITE_PORT;
}

const server = http.createServer((req, res) => {
  const url = new URL(req.url, "http://localhost");

  // Vite SPA a base=/demo/ : redirige /demo → /demo/ pour éviter son message
  // "did you mean to visit /demo/ instead?".
  if (url.pathname === "/demo") {
    res.writeHead(308, { location: "/demo/" + url.search });
    res.end();
    return;
  }

  const upstreamPort = routeHttp(url.pathname);

  const proxyReq = http.request(
    {
      host: "127.0.0.1",
      port: upstreamPort,
      method: req.method,
      path: req.url,
      headers: { ...req.headers, host: `127.0.0.1:${upstreamPort}` },
    },
    (proxyRes) => {
      res.writeHead(proxyRes.statusCode || 502, proxyRes.headers);
      proxyRes.pipe(res);
    },
  );

  proxyReq.on("error", (err) => {
    res.writeHead(502, { "content-type": "text/plain" });
    res.end(`dev-proxy: upstream ${upstreamPort} unreachable (${err.code || err.message})\n`);
  });

  req.pipe(proxyReq);
});

server.on("upgrade", (req, clientSocket, head) => {
  const url = new URL(req.url, "http://localhost");
  const upstreamPort = routeWs(url.pathname);

  const upstream = net.connect(upstreamPort, "127.0.0.1", () => {
    const headerLines = [`${req.method} ${req.url} HTTP/${req.httpVersion}`];
    for (const [k, v] of Object.entries(req.headers)) {
      if (Array.isArray(v)) for (const vv of v) headerLines.push(`${k}: ${vv}`);
      else if (v !== undefined) headerLines.push(`${k}: ${v}`);
    }
    upstream.write(headerLines.join("\r\n") + "\r\n\r\n");
    if (head && head.length) upstream.write(head);
    upstream.pipe(clientSocket);
    clientSocket.pipe(upstream);
  });

  const teardown = () => { upstream.destroy(); clientSocket.destroy(); };
  upstream.on("error", teardown);
  clientSocket.on("error", teardown);
});

server.listen(PORT, "0.0.0.0", () => {
  console.log(`dev-proxy → http://localhost:${PORT}`);
  console.log(`  /demo/*   → vite SPA      :${SPA_PORT}`);
  console.log(`  /api etc. → jot-server    :${API_PORT}`);
  console.log(`  /         → vite website  :${SITE_PORT}`);
});
