import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

declare const process: { env: Record<string, string | undefined> };

const backendTarget = process.env.VITE_BACKEND_URL ?? 'http://127.0.0.1:8080';

// https://vite.dev/config/
export default defineConfig({
  plugins: [react()],
  base: '/admin/',
  server: {
    host: '127.0.0.1',
    port: 5173,
    proxy: {
      '/api': backendTarget,
      '/auth': backendTarget,
      '/health': backendTarget,
      '/mcp': backendTarget,
      '/admin/setup': {
        target: backendTarget,
        changeOrigin: true,
        bypass: (req: { method?: string; url?: string }) =>
          req.method === 'GET' ? req.url : undefined,
      },
    },
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
  },
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: './vitest.setup.ts',
  },
});
