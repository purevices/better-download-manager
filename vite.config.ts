import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri expects a fixed port and no screen clearing so Rust errors stay visible.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  envPrefix: ["VITE_", "TAURI_ENV_*"],
  build: {
    target: "chrome120",
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [{ name: "messages", test: /[\\/]src[\\/]lib[\\/]messages\.ts$/ }],
        },
      },
    },
    sourcemap: false,
  },
});
