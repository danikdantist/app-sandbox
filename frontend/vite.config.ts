import { fileURLToPath, URL } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

// Vite runs behind the shared Caddy on loopback; the sandbox UI is served for app-sandbox.localhost.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) },
    // @dim/contracts is a link to ../../dim-platform/proto-contracts/gen/ts. Its files must resolve @bufbuild/protobuf
    // from this app's node_modules, not from the folder behind the link.
    preserveSymlinks: true,
  },
  test: {
    include: ["src/**/*.test.ts"],
  },
  server: {
    host: "127.0.0.1",
    // Not the usual 5173: that port is often taken on a developer machine.
    port: 15173,
    strictPort: true,
    allowedHosts: ["app-sandbox.localhost"],
  },
  appType: "spa",
});
