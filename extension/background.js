// Talks to Hyve's local API, fetches media with the browser's own session, and owns the context menu.
import { extensionFor, fileNameFor, linkedImage, SUPPORTED } from './media.js'

const API = 'http://127.0.0.1:47813'

async function call(path, options = {}) {
  const { token, api = API } = await chrome.storage.local.get(['token', 'api'])
  if (!token) throw new Error('Not paired yet. Paste the code from Hyve in the extension options.')
  let response
  try {
    response = await fetch(api + path, { ...options, headers: { authorization: `Bearer ${token}` } })
  } catch {
    throw new Error('Hyve is not running. Open Hyve and try again.')
  }
  const answer = await response.json().catch(() => ({}))
  if (!response.ok) throw new Error(answer.error || `Hyve answered ${response.status}`)
  return answer
}

/** `response.blob()` fails in a Chromium service worker on large files, so collect the pieces. */
async function readBlob(response) {
  const chunks = []
  const reader = response.body.getReader()
  for (;;) {
    const { done, value } = await reader.read()
    if (done) return new Blob(chunks, { type: response.headers.get('content-type')?.split(';')[0] ?? '' })
    chunks.push(value)
  }
}

async function download(url) {
  let response
  try {
    response = await fetch(url, { credentials: 'include' })
    if (response.ok) return await readBlob(response)
  } catch {
    // Refused at the start or cut off part way.
    throw new Error('The file could not be downloaded from this page. Try again.')
  }
  throw new Error(`The file could not be downloaded (${response.status}).`)
}

/** Saves one file. `details` is the first line of the request; the file follows it. */
async function saveBlob(blob, details, url) {
  const extension = extensionFor(blob.type, url)
  if (!extension) throw new Error('Hyve cannot keep this kind of file.')
  const fileName = fileNameFor(url, extension)
  const body = new Blob([JSON.stringify({ ...details, file_name: fileName }), '\n', blob])
  return call('/v1/save', { method: 'POST', body })
}

/** Saves several files of one post or page. Returns a sentence about what happened. */
async function saveAll(urls, details) {
  if (urls.length === 0) throw new Error('There is no image or video to save.')
  let added = 0
  let existing = 0
  for (const url of urls) {
    const answer = await saveBlob(await download(url), details, url)
    if (answer.new) added += 1
    else existing += 1
  }
  if (added === 0) return 'Already in Hyve'
  const files = added === 1 ? 'Saved to Hyve' : `Saved ${added} files to Hyve`
  return existing ? `${files}, ${existing} already there` : files
}

/** What a right click saves: the media, the linked file or its preview image, or a picture of the page. */
async function saveTarget(target, choice, tab) {
  const details = { folder_id: choice.folder_id, tags: choice.tags }
  if (target.media) {
    return saveAll([target.media], { ...details, link: target.link || tab.url, name: target.name || undefined })
  }
  if (target.link) {
    const blob = await download(target.link)
    if (SUPPORTED.has(blob.type)) {
      const answer = await saveBlob(blob, { ...details, link: target.link }, target.link)
      return answer.new ? 'Saved to Hyve' : 'Already in Hyve'
    }
    const image = linkedImage(await blob.text(), target.link)
    if (!image) throw new Error('That link has no image to save.')
    return saveAll([image], { ...details, link: target.link })
  }
  const shot = await chrome.tabs.captureVisibleTab(tab.windowId, { format: 'png' })
  return saveAll([shot], { ...details, link: tab.url, name: tab.title })
}

const MENU = 'save-to-hyve'

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({
    id: MENU,
    title: 'Save to Hyve…',
    contexts: ['page', 'image', 'video', 'link', 'selection', 'frame'],
  })
})

/** Asks the page what was clicked, then shows the folder and tag panel there. */
export async function openPanel(info, tab) {
  const clicked = { src: info.srcUrl, link: info.linkUrl }
  const message = { type: 'hyve-panel', clicked }
  try {
    await chrome.tabs.sendMessage(tab.id, message)
  } catch {
    // Pages opened before the extension was installed have no content script yet.
    await chrome.scripting.executeScript({ target: { tabId: tab.id }, files: ['content.js'] })
    await chrome.tabs.sendMessage(tab.id, message)
  }
}

chrome.contextMenus.onClicked.addListener((info, tab) => {
  if (info.menuItemId === MENU && tab?.id !== undefined) openPanel(info, tab).catch(console.warn)
})

chrome.action.onClicked.addListener(() => chrome.runtime.openOptionsPage())

const handlers = {
  status: () => call('/v1/status'),
  targets: () => call('/v1/targets'),
  post: (message) => saveAll(message.media, message.details),
  target: (message, sender) => saveTarget(message.target, message.choice, sender.tab),
}

chrome.runtime.onMessage.addListener((message, sender, respond) => {
  const handler = handlers[message.type]
  if (!handler || sender.id !== chrome.runtime.id) return false
  Promise.resolve(handler(message, sender)).then(
    (result) => respond({ ok: true, result }),
    (error) => respond({ ok: false, error: error.message }),
  )
  return true
})

// Lets the tests open the panel without the browser's own context menu.
globalThis.openPanel = openPanel
