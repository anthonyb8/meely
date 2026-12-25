import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// `npm run dev` serves the app on 5173 with live reload and passes /api to a
// `meely serve` on 7878, so the app being built runs against real data.
// `tether share 5173` puts it on a phone: shared, the page is HTTPS on the
// same port, so the reload socket goes there too, and the tailnet's *.ts.net
// name has to be let in.
const api = process.env.MEELY_API ?? "http://127.0.0.1:7878";

export default defineConfig({
  plugins: [svelte()],
  server: {
    host: "127.0.0.1",
    port: 5173,
    strictPort: true,
    allowedHosts: [".ts.net"],
    hmr: process.env.MEELY_SHARED ? { protocol: "wss", clientPort: 5173 } : undefined,
    proxy: { "/api": api },
  },
});
