import { afterAll, beforeAll, beforeEach, describe, expect, test } from "bun:test"

import type { ExtensionSaveInput } from "@hyve/contracts"
import { eq, sql } from "drizzle-orm"
import sharp from "sharp"

import { createDatabase } from "../../src/lib/db/client"
import { extensionError, item, itemImage, sourcePost, user } from "../../src/lib/db/schema"
import {
	InvalidThumbnailError,
	listExtensionErrors,
	reportExtensionError,
	resolveExtensionError,
	saveExtensionItem,
} from "../../src/lib/services/extension"
import { createFolder } from "../../src/lib/services/folders"
import { type ItemServices, listItems, saveLink } from "../../src/lib/services/items"
import { resetTestDatabase, test_database_url } from "./test-database"
import { ensureTestBucket, objectExists, test_storage } from "./test-storage"

let database: ReturnType<typeof createDatabase>
let services: ItemServices
let thumbnail_upload: Uint8Array
const user_a = "ext-user-a"
const user_b = "ext-user-b"

function instagramPost(overrides: Partial<ExtensionSaveInput["post"]> = {}): ExtensionSaveInput {
	return {
		post: {
			platform: "instagram",
			url: "https://www.instagram.com/p/C1aBcDeF/?img_index=2",
			imageUrls: [
				"https://scontent.cdninstagram.com/a.jpg",
				"https://scontent.cdninstagram.com/b.jpg",
			],
			imageIndex: 2,
			postKind: "carousel",
			caption: "Sidebar ideas #ui #Design\nsecond line",
			authorHandle: "uxdaily",
			authorName: "UX Daily",
			...overrides,
		},
	}
}

beforeAll(async () => {
	await resetTestDatabase()
	await ensureTestBucket()
	database = createDatabase(test_database_url)
	services = {
		db: database.db,
		storage: test_storage,
		previewLink: async () => ({
			title: null,
			excerpt: null,
			siteName: null,
			sourceImageUrl: null,
			thumbnail: null,
		}),
	}
	await database.db.insert(user).values([
		{ id: user_a, name: "A", email: "ext-a@example.com" },
		{ id: user_b, name: "B", email: "ext-b@example.com" },
	])
	// A WebP like the one the extension makes, wider than 400 px so the server resizes it.
	thumbnail_upload = new Uint8Array(
		await sharp({
			create: { width: 600, height: 750, channels: 3, background: { r: 20, g: 90, b: 200 } },
		})
			.webp()
			.toBuffer(),
	)
})

afterAll(async () => {
	await database.pool.end()
})

beforeEach(async () => {
	await database.db.execute(
		sql`truncate table item, folder, tag, source_post, extension_error cascade`,
	)
})

describe("saving from the extension", () => {
	test("stores the post, the item and a 400 px thumbnail, and dedupes the same image", async () => {
		const first = await saveExtensionItem(services, user_a, instagramPost(), thumbnail_upload)
		expect(first).toMatchObject({ status: "saved", folderId: null, folderName: null })

		const [row] = await database.db.select().from(item).where(eq(item.id, first.itemId))
		expect(row).toMatchObject({
			canonicalUrl: "https://instagram.com/p/C1aBcDeF/",
			imageIndex: 2,
			kind: "image",
			title: "Sidebar ideas #ui #Design",
			previewStatus: "ready",
			savedVia: "extension",
		})
		const [image] = await database.db
			.select()
			.from(itemImage)
			.where(eq(itemImage.itemId, first.itemId))
		expect(image?.width).toBe(400)
		expect(image?.sourceImageUrl).toBe("https://scontent.cdninstagram.com/b.jpg")
		expect(await objectExists(image!.objectKey)).toBe(true)

		const [post] = await database.db.select().from(sourcePost)
		expect(post).toMatchObject({
			platform: "instagram",
			canonicalUrl: "https://instagram.com/p/C1aBcDeF/",
			authorHandle: "uxdaily",
			hashtags: ["ui", "design"],
			postKind: "carousel",
			imageCount: 2,
		})
		expect(row?.sourcePostId).toBe(post!.id)

		const again = await saveExtensionItem(services, user_a, instagramPost(), thumbnail_upload)
		expect(again).toMatchObject({ status: "already_saved", itemId: first.itemId })
	})

	test("another image of the same carousel is a second item on the same source post", async () => {
		await saveExtensionItem(services, user_a, instagramPost(), thumbnail_upload)
		await saveExtensionItem(
			services,
			user_a,
			instagramPost({ url: "https://www.instagram.com/p/C1aBcDeF/", imageIndex: 1 }),
			thumbnail_upload,
		)
		expect(await database.db.$count(item)).toBe(2)
		expect(await database.db.$count(sourcePost)).toBe(1)
	})

	test("the first image picked for a carousel pasted without a number fills that row", async () => {
		const pasted = await saveLink(services, user_a, {
			url: "https://www.instagram.com/p/C1aBcDeF/",
		})
		const result = await saveExtensionItem(services, user_a, instagramPost(), thumbnail_upload)
		expect(result).toMatchObject({ status: "preview_added", itemId: pasted.itemId })
		const [row] = await database.db.select().from(item)
		expect(row).toMatchObject({ imageIndex: 2, previewStatus: "ready" })
		const next = await saveExtensionItem(
			services,
			user_a,
			instagramPost({ url: "https://www.instagram.com/p/C1aBcDeF/?img_index=1", imageIndex: 1 }),
			thumbnail_upload,
		)
		expect(next.status).toBe("saved")
		expect(await database.db.$count(item)).toBe(2)
	})

	test("fills in the preview of a social link pasted earlier instead of adding a row", async () => {
		const pasted = await saveLink(services, user_a, {
			url: "https://instagram.com/reel/C1aBcDeF",
		})
		const result = await saveExtensionItem(
			services,
			user_a,
			instagramPost({ postKind: "video", imageIndex: 0, url: "https://instagram.com/p/C1aBcDeF/" }),
			thumbnail_upload,
		)
		expect(result).toMatchObject({ status: "preview_added", itemId: pasted.itemId })
		const page = await listItems(services, user_a, { scope: { kind: "all" } })
		expect(page.items).toHaveLength(1)
		expect(page.items[0]).toMatchObject({ kind: "video", previewStatus: "ready" })
		expect(page.items[0]?.thumbnail?.width).toBe(400)
	})

	test("saves into a folder and reports its name", async () => {
		const target = await createFolder(database.db, user_a, { name: "UI" })
		const result = await saveExtensionItem(
			services,
			user_a,
			{ ...instagramPost(), folderId: target.id },
			thumbnail_upload,
		)
		expect(result).toMatchObject({ folderId: target.id, folderName: "UI" })
	})

	test("refuses another user's folder and leaves no row", async () => {
		const other = await createFolder(database.db, user_b, { name: "Theirs" })
		const attempt = saveExtensionItem(
			services,
			user_a,
			{ ...instagramPost(), folderId: other.id },
			thumbnail_upload,
		)
		await expect(attempt).rejects.toMatchObject({ cause: { code: "23503" } })
		expect(await database.db.$count(item)).toBe(0)
	})

	test("refuses a thumbnail that is not an image", async () => {
		const attempt = saveExtensionItem(
			services,
			user_a,
			instagramPost(),
			new TextEncoder().encode("not an image"),
		)
		await expect(attempt).rejects.toBeInstanceOf(InvalidThumbnailError)
	})

	test("two users can save the same post", async () => {
		await saveExtensionItem(services, user_a, instagramPost(), thumbnail_upload)
		const other = await saveExtensionItem(services, user_b, instagramPost(), thumbnail_upload)
		expect(other.status).toBe("saved")
	})
})

describe("extension error reports", () => {
	const report = {
		host: "www.instagram.com",
		pageUrl: "https://www.instagram.com/p/C1aBcDeF/",
		selector: "article img",
		errorCode: "image_not_found" as const,
		message: "No image in the post",
		extensionVersion: "0.1.0",
	}

	test("the same failure raises the count, and a report after resolving reopens it", async () => {
		await reportExtensionError(database.db, user_a, report, "test-agent")
		await reportExtensionError(database.db, user_a, { ...report, message: "Again" }, "test-agent")
		const [row] = await listExtensionErrors(database.db, user_a)
		expect(row).toMatchObject({ count: 2, message: "Again", resolvedAt: null })

		await resolveExtensionError(database.db, user_a, row!.id)
		await reportExtensionError(database.db, user_a, report, "test-agent")
		const [reopened] = await database.db.select().from(extensionError)
		expect(reopened).toMatchObject({ count: 3, resolvedAt: null })
	})

	test("each user sees only their own reports", async () => {
		await reportExtensionError(database.db, user_a, report, null)
		expect(await listExtensionErrors(database.db, user_b)).toHaveLength(0)
		const [row] = await listExtensionErrors(database.db, user_a)
		await expect(resolveExtensionError(database.db, user_b, row!.id)).rejects.toThrow()
	})
})
