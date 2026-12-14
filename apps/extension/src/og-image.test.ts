import { expect, test } from "bun:test"

import { ogImageFrom } from "./og-image"

test("reads og:image from a post page, decoding &amp;", () => {
	const html =
		'<head><meta property="og:title" content="x"><meta property="og:image" content="https://scontent.cdninstagram.com/v/a.jpg?stp=1&amp;oh=2" /></head>'
	expect(ogImageFrom(html)).toBe("https://scontent.cdninstagram.com/v/a.jpg?stp=1&oh=2")
})

test("accepts content before property, and no image at all", () => {
	expect(ogImageFrom('<meta content="https://a.example/b.jpg" property="og:image">')).toBe(
		"https://a.example/b.jpg",
	)
	expect(ogImageFrom("<html></html>")).toBeNull()
})
