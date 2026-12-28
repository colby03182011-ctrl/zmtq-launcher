import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri expects a fixed port in dev and a relative build.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  base: "./",
  build: { target: "es2022", outDir: "dist", sourcemap: false, chunkSizeWarningLimit: 600 },
});
