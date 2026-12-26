// The extension in a real Chromium, saving through Hyve's real local API into a throwaway library.
// Run `bun run test`; it builds nothing, so build the server first:
// `bash scripts/cargo.sh build -p hyve-api --example serve` from the repository root.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { after, before, test } from 'node:test'
import { chromium } from 'playwright'

const root = resolve(import.meta.dirname, '../..')
const extension = resolve(root, 'extension')
const TOKEN = 'test-pairing-code'
const scratch = mkdtempSync(join(tmpdir(), 'hyve-extension-'))
const FILES = {
  '/media/photo.png': ['image/png', join(extension, 'icons/128.png')],
  '/media/second.png': ['image/png', join(extension, 'icons/48.png')],
  '/media/clip.mp4': ['video/mp4', join(root, 'crates/media/tests/fixtures/clip.mp4')],
  '/media/cat.png': ['image/png', join(extension, 'icons/16.png')],
}

let media, mediaUrl, hyve, saved, context, worker, extensionId

before(async () => {
  media = createServer((request, response) => {
    const path = new URL(request.url, 'http://local').pathname
    if (path === '/page') {
      response.writeHead(200, { 'content-type': 'text/html' })
      return response.end('<title>A cat</title><style>body{margin:40px}</style><img src="/media/cat.png" width="200">')
    }
    if (path === '/media/broken.mp4') {
      response.writeHead(200, { 'content-type': 'video/mp4', 'content-length': 100000 })
      return response.write('cut short', () => response.destroy())
    }
    if (path === '/media/large.mp4') {
      // The fixture clip plus an empty `free` box, to make a file of 30 MB that still plays.
      const padding = Buffer.alloc(30_000_000)
      padding.writeUInt32BE(padding.length, 0)
      padding.write('free', 4)
      response.writeHead(200, { 'content-type': 'video/mp4' })
      return response.end(Buffer.concat([readFileSync(FILES['/media/clip.mp4'][1]), padding]))
    }
    const file = FILES[path]
    if (!file) return response.writeHead(404).end()
    response.writeHead(200, { 'content-type': file[0] })
    response.end(readFileSync(file[1]))
  })
  await new Promise((done) => media.listen(0, '127.0.0.1', done))
  mediaUrl = `http://127.0.0.1:${media.address().port}`

  hyve = spawn(join(root, 'target/debug/examples/serve.exe'), [join(scratch, 'data'), TOKEN])
  saved = []
  const lines = createInterface({ input: hyve.stdout })
  const port = await new Promise((done, fail) => {
    hyve.once('exit', (code) => fail(new Error(`the server stopped with ${code}`)))
    lines.once('line', (line) => {
      lines.on('line', (item) => saved.push(JSON.parse(item)))
      done(Number(line))
    })
  })

  context = await chromium.launchPersistentContext(join(scratch, 'profile'), {
    channel: 'chromium',
    args: [`--disable-extensions-except=${extension}`, `--load-extension=${extension}`],
  })
  worker = context.serviceWorkers()[0] ?? (await context.waitForEvent('serviceworker'))
  extensionId = new URL(worker.url()).host
  await worker.evaluate((api) => chrome.storage.local.set({ api }), `http://127.0.0.1:${port}`)
})

after(async () => {
  await context?.close()
  hyve?.kill()
  media?.close()
  await new Promise((done) => setTimeout(done, 300))
  rmSync(scratch, { recursive: true, force: true })
})

async function until(condition) {
  for (let tries = 0; tries < 100 && !condition(); tries += 1) await new Promise((done) => setTimeout(done, 50))
  assert.ok(condition())
}

test('pairing: a wrong code is explained, the right one connects', async () => {
  const page = await context.newPage()
  await page.goto(`chrome-extension://${extensionId}/options.html`)
  await page.getByLabel('Pairing code').fill('wrong')
  await page.getByRole('button', { name: 'Pair' }).click()
  await page.getByText('the pairing code does not match').waitFor()
  await page.getByLabel('Pairing code').fill(TOKEN)
  await page.getByRole('button', { name: 'Pair' }).click()
  await page.getByText('Connected to Hyve').waitFor()
  await page.close()
})

// The markup of x.com as seen on 2026-12-26, reduced to what the extension reads.
function post(id) {
  return `<article role="none">
    <div><a href="/alice"><span>Alice</span></a><a href="/alice/status/${id}">9h</a></div>
    <div dir="auto" lang="en"><span id="_r_1_-text" style="white-space: pre-wrap">Two looks\nsecond line</span></div>
    <a data-engagement-action="media" href="/alice/status/${id}/photo/1">
      <img src="https://pbs.twimg.com/media/photo?format=png&name=small"></a>
    <a href="/bob/status/5/photo/1"><img src="https://pbs.twimg.com/media/quoted?format=png&name=small"></a>
    <div role="group"></div>
    <div role="group" id="actions"><div data-engagement-action="reply"><button>Reply</button></div></div>
  </article>`
}

test('the button on an X post saves every file with its text, account, link, and time', async () => {
  const id = '2136484613333627248'
  const picture = (file) => (route) => route.fulfill({ contentType: 'image/png', body: readFileSync(join(extension, file)) })
  const asked = []
  await context.route('https://pbs.twimg.com/media/photo**', (route) => {
    asked.push(route.request().url())
    // The page shows a small copy; only the full size may be saved.
    return picture(route.request().url().includes('name=orig') ? 'icons/128.png' : 'icons/16.png')(route)
  })
  await context.route('https://pbs.twimg.com/media/quoted**', picture('icons/48.png'))
  await context.route('https://x.com/**', (route) =>
    route.fulfill({
      contentType: 'text/html',
      // React keeps a video's file address on the component, not in the page.
      body: `<main>${post(id)}</main><script>
        document.querySelector('article')['__reactFiber$test'] = {
          child: { memoizedProps: {}, child: { memoizedProps: { progressiveSrc: '${mediaUrl}/media/clip.mp4' } } },
        }
      </script>`,
    }),
  )
  const page = await context.newPage()
  await page.goto('https://x.com/home')
  // Media is a group too, so the button must land in the row with Reply.
  await page.locator('#actions [data-hyve]').waitFor({ timeout: 5000 })
  await page.getByRole('button', { name: 'Save to Hyve' }).click()
  await page.getByText('Saved 2 files to Hyve').waitFor()
  await until(() => saved.length === 2)
  assert.ok(asked.some((url) => url.includes('name=orig')))
  assert.deepEqual(saved.map((item) => item.kind).sort(), ['mp4', 'png'])
  for (const item of saved) {
    assert.equal(item.account, '@alice')
    assert.equal(item.text, 'Two looks\nsecond line')
    assert.equal(item.link, `https://x.com/alice/status/${id}`)
    assert.equal(item.posted_at, Number((BigInt(id) >> 22n) + 1288834974657n))
    assert.equal(item.name, '@alice – Two looks')
  }
  await page.getByRole('button', { name: 'Save to Hyve' }).click()
  await page.getByText('Already in Hyve').waitFor()
  await page.close()
})

async function openPanel(page, info) {
  await worker.evaluate(
    async ([info, url]) => {
      const [tab] = await chrome.tabs.query({ url })
      await openPanel(info, tab)
    },
    [info, `${mediaUrl}/*`.replace(`:${media.address().port}`, '')],
  )
}

test('right click on an image saves it with tags', async () => {
  saved.length = 0
  const page = await context.newPage()
  await page.goto(`${mediaUrl}/page`)
  await page.locator('img').click({ button: 'right' })
  await openPanel(page, { srcUrl: `${mediaUrl}/media/cat.png`, pageUrl: page.url() })
  await page.getByLabel('Tags').fill('cat, blue')
  await page.getByRole('button', { name: 'Save', exact: true }).click()
  await page.getByText('Saved to Hyve', { exact: true }).waitFor()
  await until(() => saved.length === 1)
  assert.deepEqual(saved[0].tags.sort(), ['blue', 'cat'])
  assert.equal(saved[0].link, `${mediaUrl}/page`)
  await page.close()
})

test('right click on the page saves a picture of it', async () => {
  saved.length = 0
  const page = await context.newPage()
  await page.goto(`${mediaUrl}/page`)
  await page.bringToFront()
  await openPanel(page, {})
  await page.getByRole('button', { name: 'Save', exact: true }).click()
  await page.getByText('Saved to Hyve', { exact: true }).waitFor()
  await until(() => saved.length === 1)
  assert.equal(saved[0].name, 'A cat')
  await page.close()
})

test('a video of 30 MB is saved whole', async () => {
  saved.length = 0
  const page = await context.newPage()
  await page.goto(`${mediaUrl}/page`)
  await openPanel(page, { srcUrl: `${mediaUrl}/media/large.mp4` })
  await page.getByRole('button', { name: 'Save', exact: true }).click()
  await page.getByText('Saved to Hyve', { exact: true }).waitFor({ timeout: 15000 })
  await page.close()
})

test('a download that breaks off is reported in words', async () => {
  const page = await context.newPage()
  await page.goto(`${mediaUrl}/page`)
  await openPanel(page, { srcUrl: `${mediaUrl}/media/broken.mp4` })
  await page.getByRole('button', { name: 'Save', exact: true }).click()
  await page.getByText('The file could not be downloaded').waitFor({ timeout: 5000 })
  await page.close()
})

test('a closed Hyve is reported instead of silence', async () => {
  await worker.evaluate(() => chrome.storage.local.set({ api: 'http://127.0.0.1:9' }))
  const page = await context.newPage()
  await page.goto(`${mediaUrl}/page`)
  await openPanel(page, {})
  await page.getByText('Hyve is not running').waitFor()
  await page.close()
})
