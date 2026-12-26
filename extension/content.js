// Finds what was right-clicked and shows the panel for choosing a folder and tags.
;(() => {
  if (window.hyveContent) return
  window.hyveContent = true

  let point = null
  document.addEventListener('contextmenu', (event) => (point = [event.clientX, event.clientY]), true)

  /** Sites such as Instagram lay a clickable layer over the picture, so look under the cursor. */
  function mediaUnder() {
    if (!point) return null
    return document.elementsFromPoint(...point).find((element) => element.matches('img, video')) ?? null
  }

  async function describe(clicked) {
    const element = mediaUnder()
    let media = clicked.src || element?.currentSrc || element?.src || null
    if (!media && element?.tagName === 'VIDEO') media = element.querySelector('source')?.src ?? null
    if (media?.startsWith('blob:')) {
      if (element?.tagName === 'VIDEO') return { problem: 'This video is streamed in pieces and cannot be saved.' }
      media = await dataUrl(media)
    }
    // The nearest link around the picture is usually the post itself.
    const post = element?.closest('article')?.querySelector('a[href*="/p/"], a[href*="/post/"], a[href*="/video/"]')
    const link = media ? post?.href || null : clicked.link || null
    return { media, link, name: element?.alt?.slice(0, 80) || null }
  }

  async function dataUrl(url) {
    const blob = await (await fetch(url)).blob()
    return new Promise((resolve) => {
      const reader = new FileReader()
      reader.onload = () => resolve(reader.result)
      reader.readAsDataURL(blob)
    })
  }

  async function ask(message) {
    const answer = await chrome.runtime.sendMessage(message)
    if (!answer?.ok) throw new Error(answer?.error || 'The extension did not answer.')
    return answer.result
  }

  const STYLE = `
    :host { all: initial; }
    form { position: fixed; top: 16px; right: 16px; z-index: 2147483647; width: 280px; padding: 14px;
      display: grid; gap: 10px; font: 13px/1.4 system-ui, sans-serif; border-radius: 12px;
      background: Canvas; color: CanvasText; border: 1px solid color-mix(in srgb, CanvasText 15%, transparent);
      box-shadow: 0 12px 32px rgb(0 0 0 / .25); color-scheme: light dark; }
    label { display: grid; gap: 4px; }
    select, input, button { font: inherit; padding: 6px 8px; border-radius: 8px;
      border: 1px solid color-mix(in srgb, CanvasText 20%, transparent); background: Canvas; color: CanvasText; }
    .actions { display: flex; justify-content: flex-end; gap: 8px; }
    button[type=submit] { background: #2563eb; border-color: #2563eb; color: white; }
    output:empty { display: none; }
  `

  async function panel(clicked) {
    document.getElementById('hyve-panel')?.remove()
    const target = await describe(clicked)
    const host = document.createElement('div')
    host.id = 'hyve-panel'
    const root = host.attachShadow({ mode: 'open' })
    root.innerHTML = `<style>${STYLE}</style>
      <form>
        <strong>Save to Hyve</strong>
        <label>Folder<select name="folder"><option value="">Inbox</option></select></label>
        <label>Tags<input name="tags" list="tags" placeholder="Separated by commas" autocomplete="off"></label>
        <datalist id="tags"></datalist>
        <output role="status"></output>
        <div class="actions"><button type="button" name="cancel">Cancel</button><button type="submit">Save</button></div>
      </form>`
    document.documentElement.append(host)
    const form = root.querySelector('form')
    const status = root.querySelector('output')
    const submit = form.querySelector('[type=submit]')
    form.cancel.addEventListener('click', () => host.remove())
    // Keys typed here must not reach the page's own shortcuts.
    for (const type of ['keydown', 'keyup', 'keypress']) host.addEventListener(type, (event) => event.stopPropagation())
    if (target.problem) {
      status.textContent = target.problem
      submit.disabled = true
      return
    }
    try {
      const { folders, tags } = await ask({ type: 'targets' })
      for (const folder of folders) form.folder.add(new Option(folder.path, folder.id))
      root.querySelector('datalist').append(...tags.map((tag) => new Option(tag)))
    } catch (error) {
      status.textContent = error.message
    }
    form.addEventListener('submit', async (event) => {
      event.preventDefault()
      submit.disabled = true
      status.textContent = 'Saving…'
      const tags = form.tags.value.split(',').map((tag) => tag.trim()).filter(Boolean)
      const choice = { folder_id: form.folder.value ? Number(form.folder.value) : null, tags }
      // The panel would otherwise be in a picture of the page.
      if (!target.media && !target.link) {
        host.style.visibility = 'hidden'
        await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
      }
      try {
        status.textContent = await ask({ type: 'target', target, choice })
        setTimeout(() => host.remove(), 1600)
      } catch (error) {
        status.textContent = error.message
        submit.disabled = false
      }
      host.style.visibility = ''
    })
  }

  chrome.runtime.onMessage.addListener((message) => {
    if (message.type === 'hyve-panel') panel(message.clicked)
  })
})()
