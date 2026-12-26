// Puts a save button on every X post.
;(() => {
  function videoFiles(article, id) {
    return new Promise((resolve) => {
      const done = (videos) => {
        window.removeEventListener('message', listen)
        resolve(videos)
      }
      const listen = (event) => {
        if (event.source === window && event.data?.type === 'hyve-videos' && event.data.id === id) done(event.data.videos)
      }
      window.addEventListener('message', listen)
      article.dataset.hyvePost = id
      window.postMessage({ type: 'hyve-need', id }, location.origin)
      setTimeout(() => done([]), 500)
    })
  }

  function permalink(article) {
    for (const anchor of article.querySelectorAll('a[href*="/status/"]')) {
      const found = /^\/([^/]+)\/status\/(\d+)$/.exec(anchor.getAttribute('href'))
      if (found) return { account: found[1], id: found[2] }
    }
    return null
  }

  /** Photos of this post at full size. A quoted post's photos link to its own address. */
  function photoFiles(article, id) {
    const photos = new Set()
    for (const image of article.querySelectorAll('img[src*="pbs.twimg.com/media/"]')) {
      const href = image.closest('a[href*="/status/"]')?.getAttribute('href')
      if (href && !href.includes(`/status/${id}`)) continue
      const url = new URL(image.src)
      url.searchParams.set('name', 'orig')
      photos.add(url.href)
    }
    return [...photos]
  }

  async function save(article) {
    const link = permalink(article)
    if (!link) throw new Error('This post has no address to save.')
    const videos = await videoFiles(article, link.id)
    if (videos.length === 0 && article.querySelector('video, img[src*="video_thumb"]')) {
      throw new Error('This video has no file Hyve can save.')
    }
    const media = [...photoFiles(article, link.id), ...videos]
    if (media.length === 0) throw new Error('This post has no image or video to save.')
    const text = article.querySelector('[id$="-text"]')?.innerText ?? ''
    const firstLine = text.replace(/https:\/\/t\.co\/\S+/g, '').trim().split('\n')[0].slice(0, 60)
    // A post's id holds the time it was made.
    const posted_at = Number((BigInt(link.id) >> 22n) + 1288834974657n)
    const details = {
      name: firstLine ? `@${link.account} – ${firstLine}` : `@${link.account}`,
      link: `https://x.com/${link.account}/status/${link.id}`,
      post: { platform: 'x', account: `@${link.account}`, text, posted_at },
    }
    const answer = await chrome.runtime.sendMessage({ type: 'post', media, details })
    if (!answer?.ok) throw new Error(answer?.error || 'The extension did not answer.')
    return answer.result
  }

  function toast(text, lasting = false) {
    document.getElementById('hyve-toast')?.remove()
    const note = document.createElement('div')
    note.id = 'hyve-toast'
    note.setAttribute('role', 'status')
    note.textContent = text
    note.style.cssText =
      'position:fixed;left:50%;bottom:24px;transform:translateX(-50%);z-index:2147483647;padding:10px 16px;' +
      'border-radius:10px;background:#111;color:#fff;font:13px system-ui,sans-serif;box-shadow:0 8px 24px #0006'
    document.body.append(note)
    if (!lasting) setTimeout(() => note.remove(), 4000)
  }

  function addButton(article) {
    // Media is a group too; the action row is the one that holds Reply.
    const actions = article.querySelector('[data-engagement-action="reply"]')?.closest('[role="group"]')
    if (!actions || actions.querySelector('[data-hyve]')) return
    const button = document.createElement('button')
    button.type = 'button'
    button.dataset.hyve = 'save'
    button.title = 'Save to Hyve'
    button.setAttribute('aria-label', 'Save to Hyve')
    button.style.cssText =
      'background:none;border:0;padding:0 6px;cursor:pointer;color:rgb(113,118,123);display:flex;align-items:center'
    button.innerHTML =
      '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" ' +
      'stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12m0 0 5-5m-5 5-5-5M5 21h14"/></svg>'
    button.addEventListener('click', async (event) => {
      event.preventDefault()
      event.stopPropagation()
      button.disabled = true
      toast('Saving…', true)
      try {
        toast(await save(article))
        button.style.color = '#2563eb'
      } catch (error) {
        toast(error.message)
      }
      button.disabled = false
    })
    actions.append(button)
  }

  const scan = () => document.querySelectorAll('article').forEach(addButton)
  new MutationObserver(scan).observe(document.body, { childList: true, subtree: true })
  scan()
})()
