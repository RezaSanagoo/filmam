import assert from 'node:assert/strict'
import { readFile, stat } from 'node:fs/promises'
import { alternatives, pages } from '../seo.mjs'

const dist = new URL('../dist/', import.meta.url)
const read = (name) => readFile(new URL(name, dist), 'utf8')
const [english, sitemap, robots] = await Promise.all([read('index.html'), read('sitemap.xml'), read('robots.txt')])
const siteUrl = new URL(english.match(/<link rel="canonical" href="([^"]+)">/)?.[1])

for (const [lang, page] of Object.entries(pages)) {
  const html = page.path ? await read(page.path + 'index.html') : english
  const canonical = new URL(page.path, siteUrl).href
  assert(html.includes('<html lang="' + lang + '" dir="' + page.dir + '"'), 'Wrong locale on ' + canonical)
  assert(html.includes('<link rel="canonical" href="' + canonical + '">'), 'Missing canonical link on ' + canonical)
  assert.equal((html.match(/<h1(?:>|\s)/g) || []).length, 1, 'Expected one rendered H1 on ' + canonical)
  assert(html.includes('<meta name="description"'), 'Missing description on ' + canonical)
  assert(html.includes('<meta property="og:image"'), 'Missing social image on ' + canonical)
  assert(html.includes('<meta name="twitter:card"'), 'Missing Twitter card on ' + canonical)
  for (const [code, url] of [...alternatives(siteUrl), ['x-default', siteUrl.href]]) {
    assert(html.includes('hreflang="' + code + '" href="' + url + '"'), 'Missing ' + code + ' alternate on ' + canonical)
  }
  const data = JSON.parse(html.match(/<script type="application\/ld\+json">([^<]+)<\/script>/)?.[1] || '{}')
  assert(data['@graph']?.some((entity) => entity['@type'] === 'SoftwareApplication' && entity.url === canonical))
  assert(sitemap.includes('<loc>' + canonical + '</loc>'), 'Missing route in sitemap: ' + canonical)

  for (const [, asset] of html.matchAll(/(?:href|src)="([^"]+)"/g)) {
    if (!asset.startsWith(siteUrl.pathname + 'assets/')) continue
    assert((await stat(new URL(asset.slice(siteUrl.pathname.length), dist))).isFile(), 'Missing bundled asset ' + asset)
  }
}

assert(robots.includes('Sitemap: ' + new URL('sitemap.xml', siteUrl).href), 'Missing sitemap directive')
for (const name of ['icon.png', 'og.png']) {
  assert((await stat(new URL(name, dist))).size > 0, 'Missing public asset ' + name)
}
console.log('Verified English and Persian static HTML, localized SEO metadata, sitemap, and assets.')
