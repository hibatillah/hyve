// Runs in the page on X. A video's file address is only in React's props, which an isolated script cannot see.
;(() => {
  function videosOf(article) {
    const key = Object.keys(article).find((name) => name.startsWith('__reactFiber$'))
    const videos = new Set()
    const queue = [article[key]?.child]
    while (queue.length) {
      const fiber = queue.pop()
      if (!fiber) continue
      const source = fiber.memoizedProps?.progressiveSrc
      if (typeof source === 'string') videos.add(source)
      queue.push(fiber.sibling, fiber.child)
    }
    return [...videos]
  }

  window.addEventListener('message', (event) => {
    if (event.source !== window || event.data?.type !== 'hyve-need') return
    const article = document.querySelector(`article[data-hyve-post="${event.data.id}"]`)
    const videos = article ? videosOf(article) : []
    window.postMessage({ type: 'hyve-videos', id: event.data.id, videos }, location.origin)
  })
})()
