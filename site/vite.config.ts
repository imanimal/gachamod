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

// Fixed file names so the published page can point at assets/app.js and assets/app.css.
export default defineConfig({
  base: "./",
  plugins: [react(), escapeReplacementChar],
  build: {
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 3000,
    rollupOptions: {
      output: {
        entryFileNames: "assets/app.js",
        chunkFileNames: "assets/[name].js",
        // Videos, their stills, and the game icons share names with the screenshots, so each keeps its folder.
        assetFileNames: (a) => {
          if (a.names?.[0]?.endsWith(".css")) return "assets/app.css";
          const dir = /[\\/](clips|shots|icons)[\\/]/.exec(a.originalFileNames?.[0] ?? "")?.[1];
          return dir ? `assets/${dir}/[name][extname]` : "assets/[name][extname]";
        },
      },
    },
  },
});
