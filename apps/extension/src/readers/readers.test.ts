import { expect, test } from "bun:test"

import { readPost } from "@hyve/contracts"
import { Window } from "happy-dom"

import { readers } from "./index"
import { pageTargets } from "./page-target"
import type { ReaderContext } from "./types"

async function contextFor(
	fixture: string,
	page_url: string,
	options: { targetId?: string; srcUrl?: string } = {},
): Promise<ReaderContext> {
	const window = new Window({ url: page_url })
	const html = await Bun.file(new URL(`./fixtures/${fixture}`, import.meta.url)).text()
	window.document.write(html)
	const document = window.document as unknown as Document
	return {
		document,
		location: new URL(page_url),
		target: options.targetId ? document.getElementById(options.targetId) : null,
		srcUrl: options.srcUrl,
	}
}

test("X: the clicked photo of a two-photo post", async () => {
	const result = readers.x(
		await contextFor("x-carousel.html", "https://x.com/home", { targetId: "second" }),
	)
	if ("error" in result) throw new Error(result.error.message)
	expect(readPost.parse(result.post)).toEqual({
		platform: "x",
		url: "https://x.com/uxdaily/status/1867204/photo/2",
		imageUrls: [
			"https://pbs.twimg.com/media/AAA?format=jpg&name=small",
			"https://pbs.twimg.com/media/BBB?format=jpg&name=small",
		],
		imageIndex: 2,
		postKind: "carousel",
		caption: "Icon-only sidebars, three takes",
		authorHandle: "uxdaily",
		authorName: "UX Daily",
	})
})

test("X: a video post uses its poster, read from the tweet that was clicked", async () => {
	const result = readers.x(
		await contextFor("x-carousel.html", "https://x.com/home", { targetId: "video" }),
	)
	if ("error" in result) throw new Error(result.error.message)
	expect(result.post).toMatchObject({
		url: "https://x.com/other/status/999",
		postKind: "video",
		imageIndex: 0,
		imageUrls: ["https://pbs.twimg.com/ext_tw_video_thumb/999/pu/img/poster.jpg"],
		authorHandle: "other",
	})
})

test("X: with nothing clicked on a feed of two tweets, the post is unknown", async () => {
	const result = readers.x(await contextFor("x-carousel.html", "https://x.com/home"))
	expect(result).toMatchObject({ error: { code: "post_not_found" } })
})

test("Instagram: the second image of a feed carousel, skipping the avatar", async () => {
	const result = readers.instagram(
		await contextFor("instagram-feed.html", "https://www.instagram.com/", { targetId: "second" }),
	)
	if ("error" in result) throw new Error(result.error.message)
	expect(result.post).toEqual({
		platform: "instagram",
		url: "https://www.instagram.com/p/C1aBcDeF/?img_index=2",
		imageUrls: [
			"https://scontent.cdninstagram.com/one-1080.jpg",
			"https://scontent.cdninstagram.com/two.jpg",
		],
		imageIndex: 2,
		postKind: "carousel",
		caption: "Sidebar ideas #ui",
		authorHandle: "uxdaily",
		authorName: null,
	})
})

test("Instagram: a reel page falls back to its Open Graph cover and description", async () => {
	const result = readers.instagram(
		await contextFor("instagram-reel-page.html", "https://www.instagram.com/reel/C9xYz/", {
			targetId: "video",
		}),
	)
	if ("error" in result) throw new Error(result.error.message)
	expect(result.post).toMatchObject({
		url: "https://www.instagram.com/p/C9xYz/",
		imageUrls: ["https://scontent.cdninstagram.com/reel-cover.jpg"],
		postKind: "single",
		caption: "A reel about motion",
	})
})

test("TikTok: a feed video gives its cover, handle and caption", async () => {
	const result = readers.tiktok(
		await contextFor("tiktok-feed.html", "https://www.tiktok.com/foryou", { targetId: "poster" }),
	)
	if ("error" in result) throw new Error(result.error.message)
	expect(result.post).toEqual({
		platform: "tiktok",
		url: "https://www.tiktok.com/@uxdaily/video/7301",
		imageUrls: ["https://p16-sign.tiktokcdn-us.com/obj/cover.jpeg"],
		imageIndex: 0,
		postKind: "video",
		caption: "Motion in sidebars #ui",
		authorHandle: "uxdaily",
		authorName: "UX Daily",
	})
})

test("X: a background-tab read of a status page picks that status, not the reply below it", async () => {
	const context = await contextFor("x-carousel.html", "https://x.com/other/status/999")
	const result = readers.x({
		...context,
		target: pageTargets.x(context.document, context.location),
	})
	if ("error" in result) throw new Error(result.error.message)
	expect(result.post).toMatchObject({ url: "https://x.com/other/status/999", postKind: "video" })
})

test("X: a background-tab read of a carousel status page lists every photo", async () => {
	const context = await contextFor("x-carousel.html", "https://x.com/uxdaily/status/1867204")
	const result = readers.x({
		...context,
		target: pageTargets.x(context.document, context.location),
	})
	if ("error" in result) throw new Error(result.error.message)
	expect(result.post.imageUrls).toHaveLength(2)
	expect(result.post.postKind).toBe("carousel")
})
