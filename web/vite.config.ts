import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vitest/config'

// `pnpm dev` only: the dev server forwards /api to a running service
// (AGENT_OFFICE_PORT, else 4790) as if the page were served by it. The
// dev server's own headers are not the product's CSP.
const servicePort = process.env.AGENT_OFFICE_PORT ?? '4790'
const service = `http://127.0.0.1:${servicePort}`

export default defineConfig({
  plugins: [
    vue({
      // Never insert a template as an HTML string: static content stays
      // ordinary vnodes, so nothing of ours passes through Vue's Trusted
      // Types policy.
      template: { compilerOptions: { hoistStatic: false } },
    }),
  ],
  build: {
    outDir: 'dist',
    assetsDir: 'assets',
    emptyOutDir: true,
    // Never inline an asset as a data: URI: the CSP allows files from the site only.
    assetsInlineLimit: 0,
    // Chrome preloads modules natively; skip Vite's polyfill.
    modulePreload: { polyfill: false },
  },
  server: {
    host: '127.0.0.1',
    proxy: {
      '/api': {
        target: service,
        changeOrigin: true,
        configure: (proxy) => {
          proxy.on('proxyReq', (req) => {
            if (req.getHeader('origin')) req.setHeader('origin', service)
          })
        },
      },
    },
  },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.ts'],
  },
})
