import { describe, expect, test } from "bun:test"

import { InvalidUrlError, type NormalizedUrl, normalizeUrl } from "./normalize-url"

describe("normalizeUrl", () => {
	test.each([
		["https://www.example.com/page", "https://example.com/page"],
		["https://EXAMPLE.com/Page", "https://example.com/Page"],
		["https://example.com/a?utm_source=x&utm_medium=y&id=3", "https://example.com/a?id=3"],
		["https://example.com/a?b=2&a=1", "https://example.com/a?a=1&b=2"],
		["https://example.com/a?fbclid=abc#section", "https://example.com/a"],
		["https://example.com/search?s=term", "https://example.com/search?s=term"],
	])("web page %s", (input, canonical_url) => {
		expect(normalizeUrl(input)).toEqual({ platform: "web", canonical_url, image_index: 0 })
	})

	test("maps twitter.com to x.com and drops share parameters", () => {
		const expected: NormalizedUrl = {
			platform: "x",
			canonical_url: "https://x.com/i/status/1867204",
			image_index: 0,
		}
		expect(normalizeUrl("https://twitter.com/uxdaily/status/1867204?s=20&t=abc")).toEqual(expected)
		expect(normalizeUrl("https://x.com/UXDaily/status/1867204")).toEqual(expected)
		expect(normalizeUrl("https://mobile.twitter.com/i/web/status/1867204")).toEqual(expected)
	})

	test("reads the image from /photo/2 and keeps it out of the canonical link", () => {
		expect(normalizeUrl("https://x.com/uxdaily/status/1867204/photo/2")).toEqual({
			platform: "x",
			canonical_url: "https://x.com/i/status/1867204",
			image_index: 2,
		})
	})

	test("gives one canonical link for Instagram /p/, /reel/ and /tv/ with ?igsh=", () => {
		const expected: NormalizedUrl = {
			platform: "instagram",
			canonical_url: "https://instagram.com/p/C1aBcDeF/",
			image_index: 0,
		}
		for (const input of [
			"https://www.instagram.com/p/C1aBcDeF/",
			"https://instagram.com/reel/C1aBcDeF/?igsh=xyz",
			"https://www.instagram.com/tv/C1aBcDeF",
			"https://www.instagram.com/someone/p/C1aBcDeF/?utm_source=ig_web_copy_link",
		]) {
			expect(normalizeUrl(input)).toEqual(expected)
		}
	})

	test("reads img_index=2 from an Instagram link", () => {
		expect(normalizeUrl("https://www.instagram.com/p/C1aBcDeF/?img_index=2")).toEqual({
			platform: "instagram",
			canonical_url: "https://instagram.com/p/C1aBcDeF/",
			image_index: 2,
		})
	})

	test("keeps a TikTok post's handle and id", () => {
		expect(normalizeUrl("https://www.tiktok.com/@Someone/video/7312345?is_from_webapp=1")).toEqual({
			platform: "tiktok",
			canonical_url: "https://tiktok.com/@someone/video/7312345",
			image_index: 0,
		})
	})

	test.each(["not a link", "ftp://example.com/file", "javascript:alert(1)"])(
		"rejects %s",
		(input) => {
			expect(() => normalizeUrl(input)).toThrow(InvalidUrlError)
		},
	)
})
