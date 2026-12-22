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
    rollupOptions: {
      output: {
        // Splitting de vendors (issue #91): antd y react dominaban el
        // chunk principal >500 kB; aislarlos los deja cacheables por
        // separado del código de la app.
        manualChunks(id: string) {
          if (!id.includes('node_modules')) return;
          if (id.includes('/antd/') || id.includes('@ant-design') || id.includes('@rc-component/'))
            return 'vendor-antd';
          if (id.includes('react-router')) return 'vendor-router';
          if (id.includes('/react-dom/') || id.includes('/react/') || id.includes('/scheduler/'))
            return 'vendor-react';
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
