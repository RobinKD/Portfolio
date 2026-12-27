import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => ({
  plugins: [svelte()],
  // Same address as devUrl in crates/app/tauri.conf.json.
  server: { host: "localhost", port: 5173, strictPort: true },
  build: { target: "es2023", modulePreload: { polyfill: false } },
  // Tests need the browser build of Svelte, not the server one.
  resolve: mode === "test" ? { conditions: ["browser"] } : {},
  test: {
    environment: "jsdom",
    include: ["tests/**/*.test.ts"],
    setupFiles: ["tests/setup.ts"],
  },
}));
