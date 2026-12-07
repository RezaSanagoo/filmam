export const DEFAULT_SITE_URL = 'https://rezasanagoo.github.io/filmam/'
export const REPOSITORY = 'https://github.com/RezaSanagoo/filmam'

export const pages = {
  en: {
    path: '',
    dir: 'ltr',
    locale: 'en_US',
    title: 'Filmam — Local Movie & TV Library for Windows',
    description:
      'Turn your folders into a personal movie and TV library on Windows. Filmam scans local files, fetches IMDb and TMDB details, and plays with subtitles.',
    imageAlt: 'Filmam movie and TV library for Windows',
  },
  fa: {
    path: 'fa/',
    dir: 'rtl',
    locale: 'fa_IR',
    title: 'فیلمام — کتابخانهٔ شخصی فیلم و سریال برای ویندوز',
    description:
      'با فیلمام پوشه‌های فیلم و سریال خود را به کتابخانه‌ای برای ویندوز تبدیل کنید؛ با اسکن خودکار، اطلاعات IMDb و TMDB و پخش همراه با زیرنویس.',
    imageAlt: 'کتابخانهٔ فیلم و سریال فیلمام برای ویندوز',
  },
}

export function siteUrlFrom(value = DEFAULT_SITE_URL) {
  const url = new URL(value || DEFAULT_SITE_URL)
  if (!['http:', 'https:'].includes(url.protocol) || url.username || url.password || url.search || url.hash) {
    throw new Error('SITE_URL must be a public HTTP(S) URL without credentials, a query, or a fragment.')
  }
  url.pathname = url.pathname.replace(/\/+$/, '') + '/'
  if (!/^\/(?:[A-Za-z0-9._~-]+\/)*$/.test(url.pathname)) {
    throw new Error('SITE_URL can only include URL-safe directory names.')
  }
  return url
}

export function alternatives(siteUrl) {
  return Object.entries(pages).map(([lang, page]) => [lang, new URL(page.path, siteUrl).href])
}

function escapeMarkup(value) {
  return String(value).replace(/[&<>"']/g, (character) => ({
    '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
  })[character])
}

export function renderDocument(template, { lang, basePath, siteUrl, markup = '' }) {
  const page = pages[lang]
  const canonical = new URL(page.path, siteUrl).href
  const image = new URL('og.png', siteUrl).href
  const other = pages[lang === 'fa' ? 'en' : 'fa']
  const defaultUrl = siteUrl.href
  const structuredData = {
    '@context': 'https://schema.org',
    '@graph': [
      {
        '@type': 'WebPage',
        '@id': canonical + '#page',
        url: canonical,
        name: page.title,
        inLanguage: lang,
        description: page.description,
        mainEntity: { '@id': canonical + '#app' },
      },
      {
        '@type': 'SoftwareApplication',
        '@id': canonical + '#app',
        name: 'Filmam',
        alternateName: 'فیلمام',
        description: page.description,
        url: canonical,
        image,
        applicationCategory: 'MultimediaApplication',
        operatingSystem: 'Windows',
        downloadUrl: REPOSITORY + '/releases',
        isBasedOn: {
          '@type': 'SoftwareSourceCode',
          name: 'Filmam',
          codeRepository: REPOSITORY,
        },
      },
    ],
  }
  const metadata = [
    '<title>' + escapeMarkup(page.title) + '</title>',
    '<meta name="description" content="' + escapeMarkup(page.description) + '">',
    '<link rel="icon" type="image/png" href="' + escapeMarkup(basePath + 'icon.png') + '">',
    '<link rel="canonical" href="' + escapeMarkup(canonical) + '">',
    ...alternatives(siteUrl).map(([code, url]) =>
      '<link rel="alternate" hreflang="' + code + '" href="' + escapeMarkup(url) + '">'),
    '<link rel="alternate" hreflang="x-default" href="' + escapeMarkup(defaultUrl) + '">',
    ...Object.entries({
      'og:type': 'website',
      'og:site_name': 'Filmam',
      'og:title': page.title,
      'og:description': page.description,
      'og:url': canonical,
      'og:locale': page.locale,
      'og:locale:alternate': other.locale,
      'og:image': image,
      'og:image:width': '1200',
      'og:image:height': '630',
      'og:image:type': 'image/png',
      'og:image:alt': page.imageAlt,
    }).map(([key, value]) => '<meta property="' + key + '" content="' + escapeMarkup(value) + '">'),
    ...Object.entries({
      'twitter:card': 'summary_large_image',
      'twitter:title': page.title,
      'twitter:description': page.description,
      'twitter:image': image,
      'twitter:image:alt': page.imageAlt,
    }).map(([key, value]) => '<meta name="' + key + '" content="' + escapeMarkup(value) + '">'),
    '<script type="application/ld+json">' + JSON.stringify(structuredData).replace(/</g, '\\u003c') + '</script>',
  ]

  return template
    .replace('<html lang="en" dir="ltr" data-base-path="/">', () =>
      '<html lang="' + lang + '" dir="' + page.dir + '" data-base-path="' + escapeMarkup(basePath) + '">')
    .replace('<!--filmam-metadata-->', () => metadata.join('\n    '))
    .replace('<div id="root"></div>', () => '<div id="root">' + markup + '</div>')
}

export function renderSitemap(siteUrl) {
  const links = [...alternatives(siteUrl), ['x-default', siteUrl.href]]
    .map(([lang, url]) => '<xhtml:link rel="alternate" hreflang="' + lang + '" href="' + escapeMarkup(url) + '" />')
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">',
    ...alternatives(siteUrl).flatMap(([, url]) => [
      '  <url>',
      '    <loc>' + escapeMarkup(url) + '</loc>',
      ...links.map((link) => '    ' + link),
      '  </url>',
    ]),
    '</urlset>',
    '',
  ].join('\n')
}
