// Pure helpers about files and pages.

const EXTENSIONS = {
  'image/png': 'png',
  'image/jpeg': 'jpg',
  'image/webp': 'webp',
  'image/gif': 'gif',
  'image/svg+xml': 'svg',
  'image/avif': 'avif',
  'video/mp4': 'mp4',
}

export const SUPPORTED = new Set(Object.keys(EXTENSIONS))

/** The file extension from the content type, or from the address when the server does not say. */
export function extensionFor(type, url) {
  if (EXTENSIONS[type]) return EXTENSIONS[type]
  if (type && !type.startsWith('application/octet-stream')) return null
  const found = /\.(png|jpe?g|webp|gif|svg|avif|mp4)(?:$|[?#])/i.exec(url)
  return found ? found[1].toLowerCase() : null
}

export function fileNameFor(url, extension) {
  let stem = ''
  if (!url.startsWith('data:')) {
    const last = new URL(url).pathname.split('/').filter(Boolean).pop() || ''
    stem = decodeURIComponent(last).replace(/\.[a-z0-9]{1,5}$/i, '')
  }
  return `${stem.slice(0, 80) || 'saved'}.${extension}`
}

/** The preview image a page declares, read without running anything from it. */
export function linkedImage(html, base) {
  for (const [tag] of html.matchAll(/<meta\b[^>]*>/gi)) {
    if (!/(?:property|name)\s*=\s*["'](?:og:image|twitter:image)["']/i.test(tag)) continue
    const content = /content\s*=\s*["']([^"']+)["']/i.exec(tag)
    if (content) return new URL(content[1].replaceAll('&amp;', '&'), base).href
  }
  return null
}
