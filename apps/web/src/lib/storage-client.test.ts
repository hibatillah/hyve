import { expect, test } from "bun:test"

import { createStorage, startOfUtcDay, thumbnailKey } from "./storage-client"

const storage = createStorage({
	endpoint: "http://localhost:9000",
	region: "us-east-1",
	accessKeyId: "hyve",
	secretAccessKey: "secret",
	bucket: "hyve",
})

test("keys thumbnails under the user's prefix", () => {
	expect(thumbnailKey("user1", "item1")).toBe("u/user1/i/item1.webp")
})

test("floors a moment to midnight UTC", () => {
	expect(startOfUtcDay(new Date("2026-12-13T23:59:59Z")).toISOString()).toBe(
		"2026-12-13T00:00:00.000Z",
	)
})

test("a signed URL is identical within one UTC day and changes the next day", async () => {
	const morning = await storage.signThumbnailUrl("u/a/i/b.webp", new Date("2026-12-13T01:00:00Z"))
	const evening = await storage.signThumbnailUrl("u/a/i/b.webp", new Date("2026-12-13T22:30:00Z"))
	const next_day = await storage.signThumbnailUrl("u/a/i/b.webp", new Date("2026-12-14T00:00:01Z"))
	expect(morning).toBe(evening)
	expect(next_day).not.toBe(morning)
	expect(new URL(morning).searchParams.get("X-Amz-Expires")).toBe("604800")
	expect(new URL(morning).pathname).toBe("/hyve/u/a/i/b.webp")
})
