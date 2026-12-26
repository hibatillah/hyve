const form = document.querySelector('form')
const status = document.querySelector('output')

async function check() {
  status.textContent = 'Checking…'
  const answer = await chrome.runtime.sendMessage({ type: 'status' })
  status.textContent = answer.ok ? `Connected to Hyve ${answer.result.version}.` : answer.error
}

form.addEventListener('submit', async (event) => {
  event.preventDefault()
  await chrome.storage.local.set({ token: form.token.value.trim() })
  await check()
})

chrome.storage.local.get('token').then(({ token }) => {
  if (!token) return
  form.token.value = token
  check()
})
