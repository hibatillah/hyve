import { expect, test } from "bun:test"

import sharp from "sharp"

import { makeThumbnail, UnsupportedImageError } from "./thumbnail"

test("resizes a PNG to a 400 px WebP with its dominant colour", async () => {
	const png = await sharp({
		create: { width: 1600, height: 800, channels: 3, background: { r: 200, g: 40, b: 40 } },
	})
		.png()
		.toBuffer()
	const thumbnail = await makeThumbnail(png)
	expect(thumbnail.width).toBe(400)
	expect(thumbnail.height).toBe(200)
	expect((await sharp(thumbnail.body).metadata()).format).toBe("webp")
	expect(thumbnail.dominantColor).toMatch(/^#[89a-f][0-9a-f][0-3][0-9a-f][0-3][0-9a-f]$/)
})

test("refuses SVG input before rendering it", async () => {
	const svg = new TextEncoder().encode(
		`<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>`,
	)
	await expect(makeThumbnail(svg)).rejects.toBeInstanceOf(UnsupportedImageError)
})
