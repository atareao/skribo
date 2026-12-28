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
    // Splitting de vendors (issue #91): antd y react dominaban el chunk
    // principal >500 kB; aislarlos los deja cacheables por separado del
    // código de la app. En vite 8 (motor rolldown) se declara con
    // codeSplitting.groups: el manualChunks de rollup queda deprecado y
    // rolldown llegaba a fundir vendor-react dentro de vendor-antd.
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            {
              name: 'vendor-antd',
              test: (id: string) =>
                id.includes('node_modules') &&
                (id.includes('/antd/') ||
                  id.includes('@ant-design') ||
                  id.includes('@rc-component/')),
            },
            {
              name: 'vendor-router',
              test: (id: string) => id.includes('node_modules') && id.includes('react-router'),
            },
            {
              name: 'vendor-react',
              test: (id: string) =>
                id.includes('node_modules') &&
                (id.includes('/react-dom/') ||
                  id.includes('/react/') ||
                  id.includes('/scheduler/')),
            },
          ],
        },
      },
    },
  },
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: './vitest.setup.ts',
  },
});
