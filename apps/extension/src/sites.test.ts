import { expect, test } from "bun:test"

import { imageLinkFor } from "./sites"

test("X opens one photo with /photo/N, replacing the one in the link", () => {
	expect(imageLinkFor("x", "https://x.com/uxdaily/status/1867204/photo/1", 3)).toBe(
		"https://x.com/uxdaily/status/1867204/photo/3",
	)
})

test("Instagram opens one image with img_index and drops other parameters", () => {
	expect(
		imageLinkFor("instagram", "https://www.instagram.com/p/C1aBcDeF/?img_index=1&igsh=x", 2),
	).toBe("https://www.instagram.com/p/C1aBcDeF/?img_index=2")
})

test("TikTok links stay the post's link", () => {
	expect(imageLinkFor("tiktok", "https://www.tiktok.com/@someone/photo/7312345", 2)).toBe(
		"https://www.tiktok.com/@someone/photo/7312345",
	)
})
