import { expect, test } from "bun:test"

import { decodeEntities, parseOpenGraph } from "./open-graph"

test("reads Open Graph tags and resolves a relative image", () => {
	const html = `<html><head>
		<meta property="og:title" content="Roadmap &amp; board">
		<meta content="Three columns" property='og:description'>
		<meta property="og:image" content="/cover.png">
		<meta property="og:site_name" content="Example">
		<title>Ignored</title></head></html>`
	expect(parseOpenGraph(html, "https://example.com/post/1")).toEqual({
		title: "Roadmap & board",
		description: "Three columns",
		imageUrl: "https://example.com/cover.png",
		siteName: "Example",
	})
})

test("falls back to the title tag, meta description and Twitter image", () => {
	const html = `<title>  A   page </title><meta name="description" content="About it">
		<meta name="twitter:image" content="https://cdn.example.com/a.jpg">`
	expect(parseOpenGraph(html, "https://example.com")).toEqual({
		title: "A page",
		description: "About it",
		imageUrl: "https://cdn.example.com/a.jpg",
		siteName: null,
	})
})

test("ignores an image link that is not http(s)", () => {
	const html = `<meta property="og:image" content="javascript:alert(1)">`
	expect(parseOpenGraph(html, "https://example.com").imageUrl).toBeNull()
})

test("decodes numeric and named entities", () => {
	expect(decodeEntities("It&#39;s &quot;x&quot; &#x2014; &lt;b&gt;")).toBe(`It's "x" — <b>`)
})
