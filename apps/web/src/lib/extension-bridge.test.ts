import { expect, test } from "bun:test"

import type { ReadPost } from "@hyve/contracts"

import { imagesToSave } from "./extension-bridge"

const carousel: ReadPost = {
	platform: "instagram",
	url: "https://www.instagram.com/p/C1aBcDeF/?img_index=1",
	imageUrls: ["https://a.example/1.jpg", "https://a.example/2.jpg", "https://a.example/3.jpg"],
	imageIndex: 1,
	postKind: "carousel",
}

test("a carousel link without an image number opens the picker", () => {
	expect(imagesToSave(carousel, 0)).toBeNull()
})

test("a carousel link with an image number saves that image, capped at the last one", () => {
	expect(imagesToSave(carousel, 2)).toEqual([2])
	expect(imagesToSave(carousel, 9)).toEqual([3])
})

test("a single image or a video saves without asking", () => {
	expect(
		imagesToSave({ ...carousel, postKind: "single", imageUrls: ["https://a.example/1.jpg"] }, 0),
	).toEqual([0])
	expect(imagesToSave({ ...carousel, postKind: "video" }, 0)).toEqual([0])
})
