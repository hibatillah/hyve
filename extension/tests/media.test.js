import { expect, test } from 'bun:test'
import { extensionFor, fileNameFor, linkedImage } from '../media.js'

test('the file type decides the extension, and the address when the server does not say', () => {
  expect(extensionFor('image/jpeg', 'https://a.test/x')).toBe('jpg')
  expect(extensionFor('', 'https://a.test/v.MP4?tag=1')).toBe('mp4')
  expect(extensionFor('application/octet-stream', 'https://a.test/p.png')).toBe('png')
  expect(extensionFor('text/html', 'https://a.test/p.png')).toBeNull()
})

test('file names come from the address without its old extension', () => {
  expect(fileNameFor('https://pbs.twimg.com/media/AbC?format=jpg&name=orig', 'jpg')).toBe('AbC.jpg')
  expect(fileNameFor('data:image/png;base64,AA', 'png')).toBe('saved.png')
  expect(fileNameFor('https://a.test/', 'png')).toBe('saved.png')
})

test('a linked page offers its preview image', () => {
  const html = '<meta content="/card.png?a=1&amp;b=2" property="og:image">'
  expect(linkedImage(html, 'https://a.test/post/1')).toBe('https://a.test/card.png?a=1&b=2')
  expect(linkedImage('<p>none</p>', 'https://a.test')).toBeNull()
})
