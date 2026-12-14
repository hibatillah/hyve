import { describe, expect, test } from "bun:test"

import sharp from "sharp"

import { createGoogleEmbedder, createGoogleVisionModel } from "../../src/lib/ai/google"
import { describedImage, parseModelJson } from "../../src/lib/services/describe"

// Real Gemma and embedding calls, never in CI: HYVE_LIVE=1 bun --env-file=../../.env.local test tests/live
const live = process.env.HYVE_LIVE === "1" && Boolean(process.env.GOOGLE_AI_API_KEY)

describe.skipIf(!live)("Gemini API (live)", () => {
	test("Gemma describes an image as JSON", async () => {
		const image = await sharp({
			create: { width: 400, height: 300, channels: 3, background: { r: 30, g: 90, b: 200 } },
		})
			.webp()
			.toBuffer()
		const answer = await createGoogleVisionModel(process.env.GOOGLE_AI_API_KEY!).generate({
			prompt:
				'Describe the image. Answer only with JSON: {"title": "...", "summary": "...", "attributes": {}, "tags": ["..."]}',
			image: { bytes: new Uint8Array(image), mimeType: "image/webp" },
		})
		expect(parseModelJson(answer, describedImage).title.length).toBeGreaterThan(0)
	}, 120_000)

	test("one batchEmbedContents request returns one 768-dimension vector per text", async () => {
		const vectors = await createGoogleEmbedder(process.env.GOOGLE_AI_API_KEY!).embed(
			["icon-only sidebar", "beach at sunset", "pricing table"],
			"document",
		)
		expect(vectors.map((vector) => vector.length)).toEqual([768, 768, 768])
	}, 60_000)
})
