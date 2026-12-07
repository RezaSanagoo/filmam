import react from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import { fileURLToPath } from 'node:url'
import { defineConfig, loadEnv } from 'vite'
import { renderDocument, siteUrlFrom } from './seo.mjs'

const root = fileURLToPath(new URL('.', import.meta.url))

export default defineConfig(({ command, mode, isPreview }) => {
  const siteUrl = siteUrlFrom(process.env.SITE_URL || loadEnv(mode, root, '').SITE_URL)
  const development = command === 'serve' && !isPreview
  const base = development ? '/' : siteUrl.pathname
  const plugins = [react(), tailwindcss()]

  if (development) {
    plugins.push({
      name: 'filmam-localized-dev-shell',
      transformIndexHtml(html, context) {
        const path = (context.originalUrl || context.path).split('?')[0]
        const lang = /^\/fa(?:\/|$)/.test(path) ? 'fa' : 'en'
        return renderDocument(html, { lang, basePath: base, siteUrl })
      },
    })
  }

  return { root, base, plugins, appType: development ? 'spa' : 'mpa' }
})
