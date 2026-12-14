import { afterAll, beforeAll, beforeEach, describe, expect, test } from "bun:test"

import { sql } from "drizzle-orm"
import sharp from "sharp"

import { createDatabase } from "../../src/lib/db/client"
import { folder, item, user } from "../../src/lib/db/schema"
import type { LinkPreview, LinkPreviewer } from "../../src/lib/link-preview"
import {
	countInbox,
	createFolder,
	deleteFolder,
	FolderNameTakenError,
	getFolder,
	listFolders,
	NotFoundError,
} from "../../src/lib/services/folders"
import {
	deleteItem,
	type ItemServices,
	listItems,
	moveItem,
	recentThumbnailsByFolder,
	saveLink,
} from "../../src/lib/services/items"
import { addTagToItem, listTags, removeTagFromItem } from "../../src/lib/services/tags"
import { makeThumbnail } from "../../src/lib/thumbnail"
import { resetTestDatabase, test_database_url } from "./test-database"
import { ensureTestBucket, objectExists, test_storage } from "./test-storage"

let database: ReturnType<typeof createDatabase>
let services: ItemServices
let preview_result: LinkPreview
let preview_calls = 0
const user_a = "user-a"
const user_b = "user-b"

const previewLink: LinkPreviewer = async () => {
	preview_calls++
	return preview_result
}

async function previewWithImage(): Promise<LinkPreview> {
	const png = await sharp({
		create: { width: 800, height: 600, channels: 3, background: { r: 200, g: 120, b: 40 } },
	})
		.png()
		.toBuffer()
	return {
		title: "A page",
		excerpt: "About it",
		siteName: null,
		sourceImageUrl: "https://example.com/cover.png",
		thumbnail: await makeThumbnail(png),
	}
}

const empty_preview: LinkPreview = {
	title: null,
	excerpt: null,
	siteName: null,
	sourceImageUrl: null,
	thumbnail: null,
}

beforeAll(async () => {
	await resetTestDatabase()
	await ensureTestBucket()
	database = createDatabase(test_database_url)
	services = { db: database.db, storage: test_storage, previewLink }
	await database.db.insert(user).values([
		{ id: user_a, name: "A", email: "a@example.com" },
		{ id: user_b, name: "B", email: "b@example.com" },
	])
})

afterAll(async () => {
	await database.pool.end()
})

beforeEach(async () => {
	await database.db.execute(sql`truncate table item, folder, tag cascade`)
	preview_result = empty_preview
	preview_calls = 0
})

describe("saving a link", () => {
	test("stores the thumbnail and gives one row for the same link saved twice", async () => {
		preview_result = await previewWithImage()
		const first = await saveLink(services, user_a, {
			url: "https://www.example.com/post?utm_source=x",
		})
		expect(first.status).toBe("saved")
		const second = await saveLink(services, user_a, { url: "https://example.com/post" })
		expect(second).toEqual({ status: "already_saved", itemId: first.itemId, folderName: null })
		expect(preview_calls).toBe(1)

		const page = await listItems(services, user_a, { scope: { kind: "all" } })
		expect(page.items).toHaveLength(1)
		expect(page.items[0]).toMatchObject({
			title: "A page",
			previewStatus: "ready",
			host: "example.com",
		})
		expect(page.items[0]!.thumbnail).toMatchObject({ width: 400, height: 300 })
		expect(await objectExists(`u/${user_a}/i/${first.itemId}.webp`)).toBe(true)
		const response = await fetch(page.items[0]!.thumbnail!.url)
		expect(response.status).toBe(200)
		expect(response.headers.get("content-type")).toBe("image/webp")
	})

	test("tells which folder holds an already saved link", async () => {
		const ui = await createFolder(database.db, user_a, { name: "UI references" })
		await saveLink(services, user_a, { url: "https://example.com/a", folderId: ui.id })
		const again = await saveLink(services, user_a, { url: "https://example.com/a#top" })
		expect(again).toMatchObject({ status: "already_saved", folderName: "UI references" })
	})

	test("a direct duplicate insert is rejected by the database", async () => {
		const values = {
			userId: user_a,
			url: "https://example.com/x",
			canonicalUrl: "https://example.com/x",
			savedVia: "web" as const,
		}
		await database.db.insert(item).values(values)
		const failure = await database.db
			.insert(item)
			.values(values)
			.catch((error: { cause?: { code?: string } }) => error.cause?.code)
		expect(failure).toBe("23505")
	})

	test("a page that timed out is saved as a text card", async () => {
		preview_result = empty_preview
		const saved = await saveLink(services, user_a, { url: "https://slow.example.com/" })
		const page = await listItems(services, user_a, { scope: { kind: "all" } })
		expect(page.items[0]).toMatchObject({
			id: saved.itemId,
			previewStatus: "missing",
			thumbnail: null,
		})
	})

	test("a social post is saved without fetching the page", async () => {
		const saved = await saveLink(services, user_a, {
			url: "https://www.instagram.com/reel/C1aBcDeF/?igsh=x",
		})
		expect(saved.status).toBe("saved")
		expect(preview_calls).toBe(0)
		const again = await saveLink(services, user_a, { url: "https://instagram.com/p/C1aBcDeF/" })
		expect(again.status).toBe("already_saved")
	})

	test("with the extension asked, a social link saves nothing and names its image", async () => {
		const result = await saveLink(
			services,
			user_a,
			{ url: "https://www.instagram.com/p/C1aBcDeF/?img_index=3" },
			{ askExtension: true },
		)
		expect(result).toEqual({ status: "needs_extension", platform: "instagram", imageIndex: 3 })
		expect(await database.db.$count(item)).toBe(0)
		expect(preview_calls).toBe(0)
	})

	test('folder cards get the three newest thumbnails of each folder, and Inbox\'s under ""', async () => {
		preview_result = await previewWithImage()
		const ui = await createFolder(database.db, user_a, { name: "UI" })
		for (const number of [1, 2, 3, 4]) {
			await saveLink(services, user_a, { url: `https://example.com/ui-${number}`, folderId: ui.id })
		}
		await saveLink(services, user_a, { url: "https://example.com/loose" })
		await saveLink(services, user_b, { url: "https://example.com/other-user", folderId: null })
		const peeks = await recentThumbnailsByFolder(services, user_a)
		expect(peeks.get(ui.id)).toHaveLength(3)
		expect(peeks.get("")).toHaveLength(1)
		expect(peeks.size).toBe(2)
	})

	test("two users can save the same link", async () => {
		await saveLink(services, user_a, { url: "https://example.com/shared" })
		const other = await saveLink(services, user_b, { url: "https://example.com/shared" })
		expect(other.status).toBe("saved")
	})
})

describe("folders and Inbox", () => {
	test("an item is in one folder, and moving it changes folder_id", async () => {
		const ui = await createFolder(database.db, user_a, { name: "UI" })
		const travel = await createFolder(database.db, user_a, { name: "Travel" })
		const saved = await saveLink(services, user_a, {
			url: "https://example.com/1",
			folderId: ui.id,
		})
		await moveItem(database.db, user_a, saved.itemId, travel.id)
		const in_travel = await listItems(services, user_a, {
			scope: { kind: "folder", folderId: travel.id },
		})
		const in_ui = await listItems(services, user_a, { scope: { kind: "folder", folderId: ui.id } })
		expect(in_travel.items.map((row) => row.id)).toEqual([saved.itemId])
		expect(in_ui.items).toHaveLength(0)
	})

	test("Inbox counts items without a folder", async () => {
		const ui = await createFolder(database.db, user_a, { name: "UI" })
		await saveLink(services, user_a, { url: "https://example.com/1" })
		await saveLink(services, user_a, { url: "https://example.com/2" })
		const filed = await saveLink(services, user_a, {
			url: "https://example.com/3",
			folderId: ui.id,
		})
		expect(await countInbox(database.db, user_a)).toBe(2)
		await moveItem(database.db, user_a, filed.itemId, null)
		expect(await countInbox(database.db, user_a)).toBe(3)
		const inbox = await listItems(services, user_a, { scope: { kind: "inbox" } })
		expect(inbox.items).toHaveLength(3)
	})

	test("folder names are unique per user, ignoring case", async () => {
		await createFolder(database.db, user_a, { name: "Travel" })
		await expect(createFolder(database.db, user_a, { name: "travel" })).rejects.toBeInstanceOf(
			FolderNameTakenError,
		)
		await expect(createFolder(database.db, user_b, { name: "Travel" })).resolves.toBeDefined()
	})

	test("deleting a folder moves its items to Inbox", async () => {
		const ui = await createFolder(database.db, user_a, { name: "UI", startingTags: ["sidebar"] })
		await saveLink(services, user_a, { url: "https://example.com/1", folderId: ui.id })
		await saveLink(services, user_a, { url: "https://example.com/2", folderId: ui.id })
		expect(await deleteFolder(database.db, user_a, ui.id, { moveTo: null })).toEqual({
			movedItems: 2,
			deletedFolders: 1,
		})
		expect(await countInbox(database.db, user_a)).toBe(2)
		expect(await getFolder(database.db, user_a, ui.id)).toBeNull()
		expect((await listTags(database.db, user_a)).map((found) => found.name)).toEqual(["sidebar"])
	})

	test("deleting a folder moves its items to another folder", async () => {
		const ui = await createFolder(database.db, user_a, { name: "UI" })
		const keep = await createFolder(database.db, user_a, { name: "Keep" })
		await saveLink(services, user_a, { url: "https://example.com/1", folderId: ui.id })
		await deleteFolder(database.db, user_a, ui.id, { moveTo: keep.id })
		const folders = await listFolders(database.db, user_a)
		expect(folders).toEqual([expect.objectContaining({ name: "Keep", itemCount: 1 })])
	})

	test("deleting a folder row directly keeps the items, in Inbox", async () => {
		const ui = await createFolder(database.db, user_a, { name: "UI" })
		await saveLink(services, user_a, { url: "https://example.com/1", folderId: ui.id })
		await database.db.delete(folder).where(sql`${folder.id} = ${ui.id}`)
		expect(await countInbox(database.db, user_a)).toBe(1)
	})

	test("user B cannot move user A's item, or file A's item into B's folder", async () => {
		const saved = await saveLink(services, user_a, { url: "https://example.com/1" })
		const folder_of_b = await createFolder(database.db, user_b, { name: "B only" })
		await expect(
			moveItem(database.db, user_b, saved.itemId, folder_of_b.id),
		).rejects.toBeInstanceOf(NotFoundError)
		const failure = await moveItem(database.db, user_a, saved.itemId, folder_of_b.id).catch(
			(error: { cause?: { code?: string } }) => error.cause?.code,
		)
		expect(failure).toBe("23503")
	})

	test("user B cannot delete user A's folder", async () => {
		const ui = await createFolder(database.db, user_a, { name: "UI" })
		await expect(deleteFolder(database.db, user_b, ui.id, { moveTo: null })).rejects.toBeInstanceOf(
			NotFoundError,
		)
	})
})

describe("tags and the gallery", () => {
	test("tags are lowercased, filter the gallery, and count per tag", async () => {
		const first = await saveLink(services, user_a, { url: "https://example.com/1" })
		await saveLink(services, user_a, { url: "https://example.com/2" })
		const sidebar = await addTagToItem(database.db, user_a, first.itemId, "  Sidebar ")
		expect(sidebar.name).toBe("sidebar")
		const filtered = await listItems(services, user_a, {
			scope: { kind: "all" },
			tagIds: [sidebar.id],
		})
		expect(filtered.items.map((row) => row.id)).toEqual([first.itemId])
		expect(filtered.items[0]!.tags).toEqual([{ id: sidebar.id, name: "sidebar", source: "user" }])
		expect(await listTags(database.db, user_a)).toEqual([
			{ id: sidebar.id, name: "sidebar", itemCount: 1 },
		])
		await removeTagFromItem(database.db, user_a, first.itemId, sidebar.id)
		expect((await listTags(database.db, user_a))[0]!.itemCount).toBe(0)
	})

	test("pages through items newest first without gaps or repeats", async () => {
		const ids: string[] = []
		for (let index = 0; index < 7; index++) {
			ids.push((await saveLink(services, user_a, { url: `https://example.com/${index}` })).itemId)
		}
		const seen: string[] = []
		let cursor: string | null = null
		do {
			const page = await listItems(services, user_a, { scope: { kind: "all" }, cursor, limit: 3 })
			seen.push(...page.items.map((row) => row.id))
			cursor = page.nextCursor
		} while (cursor)
		expect(seen).toEqual(ids.toReversed())
	})

	test("deleting an item returns its thumbnail key and never another user's", async () => {
		preview_result = await previewWithImage()
		const saved = await saveLink(services, user_a, { url: "https://example.com/1" })
		await expect(deleteItem(database.db, user_b, saved.itemId)).rejects.toBeInstanceOf(
			NotFoundError,
		)
		const { objectKey } = await deleteItem(database.db, user_a, saved.itemId)
		expect(objectKey).toBe(`u/${user_a}/i/${saved.itemId}.webp`)
	})
})
