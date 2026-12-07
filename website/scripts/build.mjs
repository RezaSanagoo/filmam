import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { build, loadEnv } from 'vite'
import { pages, renderDocument, renderSitemap, siteUrlFrom } from '../seo.mjs'

const root = fileURLToPath(new URL('../', import.meta.url))
const dist = new URL('../dist/', import.meta.url)
const mode = 'production'
const siteUrl = siteUrlFrom(process.env.SITE_URL || loadEnv(mode, root, '').SITE_URL)
const basePath = siteUrl.pathname

await build({ root, mode, build: { outDir: 'dist', emptyOutDir: true } })
await build({
  root,
  mode,
  build: {
    ssr: 'src/entry-server.jsx',
    outDir: '.prerender',
    emptyOutDir: true,
    copyPublicDir: false,
  },
})

const { render } = await import('../.prerender/entry-server.js')
const template = await readFile(new URL('index.html', dist), 'utf8')

await Promise.all([
  ...Object.entries(pages).map(async ([lang, page]) => {
    const target = new URL(page.path, dist)
    const html = renderDocument(template, { lang, basePath, siteUrl, markup: render(lang, basePath) })
    await mkdir(target, { recursive: true })
    await writeFile(new URL('index.html', target), html)
  }),
  writeFile(new URL('sitemap.xml', dist), renderSitemap(siteUrl)),
  writeFile(new URL('robots.txt', dist), 'User-agent: *\nAllow: /\nSitemap: ' + new URL('sitemap.xml', siteUrl).href + '\n'),
  writeFile(new URL('.nojekyll', dist), ''),
])

await import('./check.mjs')
