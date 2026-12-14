import { expect, test } from "bun:test"

import collections_json from "./fixtures/instagram-saved-collections.json"
import posts_json from "./fixtures/instagram-saved-posts.json"
import {
	chunkPosts,
	combineExport,
	fixMojibake,
	parseSavedCollections,
	parseSavedPosts,
} from "./instagram-export"

test("repairs UTF-8 read as Latin-1 and leaves good text alone", () => {
	expect(fixMojibake("CafÃ©")).toBe("Café")
	expect(fixMojibake("Café")).toBe("Café")
	expect(fixMojibake("plain")).toBe("plain")
})

test("reads the posts with fixed captions, hashtags and saved times", () => {
	const posts = parseSavedPosts(posts_json)
	expect(posts).toHaveLength(4)
	expect(posts[0]).toMatchObject({
		url: "https://www.instagram.com/p/AAA111/",
		caption: "Café interiors #design #Cafe",
		hashtags: ["design", "cafe"],
		savedAt: new Date(1765500000 * 1000).toISOString(),
	})
})

test("collections list their posts; the same post as /p/ and /reel/ is one post", () => {
	const collections = parseSavedCollections(collections_json)
	expect([...collections.keys()]).toEqual(["UI", "fav"])
	const combined = combineExport(parseSavedPosts(posts_json), collections)
	expect(combined).toHaveLength(3)
	expect(combined.find((post) => post.url.includes("AAA111"))?.collections).toEqual(["UI", "fav"])
	expect(combined.find((post) => post.url.includes("BBB222"))?.collections).toEqual(["UI"])
	expect(combined.find((post) => post.url.includes("CCC333"))?.collections).toEqual([])
})

test("chunks stay under the post count and the byte limit", () => {
	const big = Array.from({ length: 450 }, (_, index) => ({
		url: `https://www.instagram.com/p/X${index}/`,
		caption: "x".repeat(4000),
		hashtags: [],
		savedAt: null,
		collections: [],
	}))
	const chunks = chunkPosts(big, 200, 500_000)
	expect(chunks.every((chunk) => chunk.length <= 200)).toBe(true)
	expect(
		chunks.every((chunk) => new TextEncoder().encode(JSON.stringify(chunk)).length < 500_000),
	).toBe(true)
	expect(chunks.flat()).toHaveLength(450)
})
