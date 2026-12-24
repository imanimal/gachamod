import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";

// A library keeps raw U+FFFD characters in its strings. Writing them as \uFFFD escapes means the same thing and
// keeps the bundle plain text for hosts that reject the raw character.
const escapeReplacementChar: Plugin = {
  name: "escape-replacement-char",
  generateBundle(_, bundle) {
    for (const file of Object.values(bundle)) if (file.type === "chunk") file.code = file.code.replace(/\uFFFD/g, "\\uFFFD");
  },
};

// The site's address, with the slash at the end: change it when a domain is picked. Search engines and link previews
// need full addresses, so with it set the build adds the canonical link and og:url and makes the preview picture's
// address absolute.
const SITE_URL = "https://imanimal.github.io/gachamod/";
const siteAddress: Plugin = {
  name: "site-address",
  transformIndexHtml: (html) => (SITE_URL ? {
    html: html.replaceAll('content="./og.png"', `content="${SITE_URL}og.png"`),
    tags: [
      { tag: "link", attrs: { rel: "canonical", href: SITE_URL }, injectTo: "head" },
      { tag: "meta", attrs: { property: "og:url", content: SITE_URL }, injectTo: "head" },
    ],
  } : html),
};

// The page opens on the ball, so its code is fetched along with the page's own instead of after it.
const ballAhead: Plugin = {
  name: "ball-ahead",
  transformIndexHtml: {
    order: "post",
    handler: (_, { bundle, chunk }) => {
      const ball = Object.values(bundle ?? {}).find((f) => f.type === "chunk" && f.facadeModuleId?.endsWith("/Mark.tsx"));
      if (ball?.type !== "chunk") return [];
      return [ball.fileName, ...ball.imports].filter((f) => f !== chunk?.fileName)
        .map((f) => ({ tag: "link", attrs: { rel: "modulepreload", crossorigin: true, href: `./${f}` }, injectTo: "head" as const }));
    },
  },
};

// Shaders are text, and travel without their comments and indents.
const bareShaders: Plugin = {
  name: "bare-shaders",
  enforce: "pre",
  transform(code, id) {
    if (!/\/src\/[^/]+\.tsx?$/.test(id) || !code.includes("/* glsl */")) return;
    return { code: code.replace(/\/\* glsl \*\/ `[^`]*`/g, (s) => s.replace(/[ \t]*\/\/[^\n]*/g, "").replace(/\n[ \t]+/g, "\n").replace(/\n{2,}/g, "\n")), map: null };
  },
};

// Fixed file names so the published page can point at assets/app.js and assets/app.css.
export default defineConfig({
  base: "./",
  server: { fs: { allow: [".", "../docs/brand"] } }, // the credits are made there
  plugins: [bareShaders, react(), escapeReplacementChar, siteAddress, ballAhead],
  build: {
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 3000,
    rollupOptions: {
      output: {
        entryFileNames: "assets/app.js",
        chunkFileNames: "assets/[name].js",
        // Pictures, clips and game icons share names, so each keeps its folder.
        assetFileNames: (a) => {
          if (a.names?.[0]?.endsWith(".css")) return "assets/app.css";
          const dir = /[\\/](clips|shots|icons)[\\/]/.exec(a.originalFileNames?.[0] ?? "")?.[1];
          return dir ? `assets/${dir}/[name][extname]` : "assets/[name][extname]";
        },
      },
    },
  },
});
