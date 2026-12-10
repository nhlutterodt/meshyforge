import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';
import path from 'node:path';

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
      '@components': path.resolve(__dirname, './src/components'),
      '@lib': path.resolve(__dirname, './src/lib'),
      '@hooks': path.resolve(__dirname, './src/hooks'),
      '@stores': path.resolve(__dirname, './src/stores'),
      '@app': path.resolve(__dirname, './src/app'),
    },
  },
  // Tauri expects a fixed port for dev server
  server: {
    port: 1420,
    strictPort: true,
    // Tauri dev server proxy not needed — Rust handles all HTTP
    watch: {
      // Exclude src-tauri/target from Vite's file watcher to prevent
      // EBUSY errors on Windows when cargo locks the .exe during build.
      ignored: ['**/src-tauri/target/**'],
    },
  },
  // Tauri uses CSP; inline styles must be allowed
  css: {
    devSourcemap: true,
  },
  optimizeDeps: {
    // Norton heuristically flags Vite's generated monolithic Drei prebundle.
    exclude: ['@react-three/drei'],
  },
  build: {
    target: 'esnext', // Tauri webview supports modern JS
    sourcemap: false, // Disable for production (smaller bundle)
    chunkSizeWarningLimit: 1000,
    // No `rollupOptions.output.manualChunks` here — deliberately. See ADR-0024.
    //
    // It used to claim `three`, `@react-three/fiber` and `@react-three/drei` into
    // a named `three-vendor` chunk. That dragged fiber's transitives
    // (`scheduler`, `react-reconciler`) into the same chunk, and the entry needs
    // `scheduler` via react-dom — so Rollup gave the entry a hard STATIC edge to
    // the whole 1.1 MB chunk. dist/index.html then emitted a `<link
    // rel="modulepreload">` for it, defeating the `React.lazy()` boundary in
    // AssetDetail.tsx and violating BDL-02: 66.6% of everything parsed at launch
    // was 3D code reachable only from Gallery → select an asset.
    //
    // Restating the same rule in function form does NOT help — measured, the
    // startup closure stayed at 1673 KB. Vendor splitting also buys nothing in
    // this app: Tauri embeds `frontendDist` in the binary, so there is no HTTP
    // cache to preserve across chunk boundaries.
    //
    // `scripts/check-bundle-budget.mjs` (npm run bundle:check) now guards the
    // startup closure directly, and fails on the mechanism — any /three/ chunk
    // in the static graph — not just on the total.
  },
});