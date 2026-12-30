import vue from "@vitejs/plugin-vue";
import { defineConfig } from "vite";
import vuetify from "vite-plugin-vuetify";

export default defineConfig({
  root: "web",
  plugins: [vue(), vuetify()],
  server: { port: 1420, strictPort: true },
  // The content security policy has no data: URL.
  build: { outDir: "../dist", emptyOutDir: true, assetsInlineLimit: 0, chunkSizeWarningLimit: 1000 },
});
