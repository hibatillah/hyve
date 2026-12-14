import { afterAll, beforeAll, beforeEach, describe, expect, test } from "bun:test"

import { and, eq, sql } from "drizzle-orm"
import sharp from "sharp"

import { createDatabase } from "../../src/lib/db/client"
import { item, itemTag, sourcePost, tag, user, visionJob } from "../../src/lib/db/schema"
import collections_json from "../../src/lib/fixtures/instagram-saved-collections.json"
import posts_json from "../../src/lib/fixtures/instagram-saved-posts.json"
import {
	combineExport,
	parseSavedCollections,
	parseSavedPosts,
} from "../../src/lib/instagram-export"
import { createFolder } from "../../src/lib/services/folders"
import {
	claimSyncBatch,
	completeSync,
	failSync,
	importInstagramChunk,
	pauseSync,
	saveImportMappings,
	startImportRun,
} from "../../src/lib/services/import"
import { resetTestDatabase, test_database_url } from "./test-database"
import { ensureTestBucket, test_storage } from "./test-storage"

let database: ReturnType<typeof createDatabase>
const owner = "import-user"

function exportPosts() {
	return combineExport(parseSavedPosts(posts_json), parseSavedCollections(collections_json))
}

async function importAll() {
	const run = await startImportRun(database.db, owner)
	return importInstagramChunk(database.db, owner, {
		runId: run.id,
		chunkIndex: 0,
		posts: exportPosts(),
	})
}

beforeAll(async () => {
	await resetTestDatabase()
	await ensureTestBucket()
	database = createDatabase(test_database_url)
	await database.db.insert(user).values({ id: owner, name: "I", email: "i@example.com" })
})

beforeEach(async () => {
	await database.db.execute(
		sql`truncate item, folder, tag, source_post, import_run, import_mapping, sync_pause, vision_job cascade`,
	)
})

afterAll(async () => {
	await database.pool.end()
})

describe("Instagram import", () => {
	test("imports the export once, with fixed text, collection folders, import tags and Inbox", async () => {
		const ui = await createFolder(database.db, owner, { name: "UI" })
		const fav = await createFolder(database.db, owner, { name: "Fav" })
		await saveImportMappings(database.db, owner, [
			{ collection: "UI", folderId: ui.id },
			{ collection: "fav", folderId: fav.id },
		])
		expect(await importAll()).toEqual({ created: 3, skippedDuplicate: 0, failed: 0 })

		const rows = await database.db
			.select({ id: item.id, url: item.url, folderId: item.folderId, syncStatus: item.syncStatus })
			.from(item)
		const in_two = rows.find((row) => row.url.includes("AAA111"))!
		expect(in_two.folderId).toBe(ui.id)
		expect(rows.find((row) => row.url.includes("CCC333"))?.folderId).toBeNull()
		expect(rows.every((row) => row.syncStatus === "pending")).toBe(true)

		const tags = await database.db
			.select({ name: tag.name, source: itemTag.source })
			.from(itemTag)
			.innerJoin(tag, eq(tag.id, itemTag.tagId))
			.where(eq(itemTag.itemId, in_two.id))
		expect(tags).toEqual([{ name: "fav", source: "import" }])
		const [post] = await database.db
			.select({ caption: sourcePost.caption, hashtags: sourcePost.hashtags })
			.from(sourcePost)
			.where(eq(sourcePost.canonicalUrl, "https://instagram.com/p/AAA111/"))
		expect(post).toEqual({ caption: "Café interiors #design #Cafe", hashtags: ["design", "cafe"] })

		expect(await importAll()).toEqual({ created: 0, skippedDuplicate: 3, failed: 0 })
		// No description job before a thumbnail exists.
		expect(await database.db.$count(visionJob)).toBe(0)
	})
})

describe("sync queue", () => {
	test("a claim returns at most limit items, highest priority first, skipping leased ones", async () => {
		await importAll()
		const [last] = await database.db
			.select({ id: item.id })
			.from(item)
			.where(sql`url like '%CCC333%'`)
		await database.db.update(item).set({ syncPriority: 10 }).where(eq(item.id, last!.id))
		const now = new Date()
		const first = await claimSyncBatch(database.db, owner, 2, now)
		expect(first.items).toHaveLength(2)
		expect(first.items[0]?.id).toBe(last!.id)
		const second = await claimSyncBatch(database.db, owner, 5, now)
		expect(second.items).toHaveLength(1)
		expect(second.items[0]?.id).not.toBe(last!.id)
	})

	test("two claims at once never take the same item", async () => {
		await importAll()
		const now = new Date()
		const [left, right] = await Promise.all([
			claimSyncBatch(database.db, owner, 2, now),
			claimSyncBatch(database.db, owner, 2, now),
		])
		const ids = [...left.items, ...right.items].map((claimed) => claimed.id)
		expect(new Set(ids).size).toBe(ids.length)
		expect(ids).toHaveLength(3)
	})

	test("a failure raises the attempts and waits before the next try", async () => {
		await importAll()
		const now = new Date()
		const [claimed] = (await claimSyncBatch(database.db, owner, 1, now)).items
		const failed = await failSync(database.db, owner, claimed!.id, "Network", now)
		expect(failed.syncStatus).toBe("pending")
		expect(failed.syncAfter!.getTime()).toBe(now.getTime() + 5 * 60_000)
		const [row] = await database.db.select().from(item).where(eq(item.id, claimed!.id))
		expect(row).toMatchObject({ syncAttempts: 1, lastSyncError: "Network", syncLockedUntil: null })
	})

	test("a fetched thumbnail finishes the item and queues its description", async () => {
		await importAll()
		const [claimed] = (await claimSyncBatch(database.db, owner, 1, new Date())).items
		const image = await sharp({
			create: { width: 500, height: 500, channels: 3, background: { r: 1, g: 2, b: 3 } },
		})
			.webp()
			.toBuffer()
		await completeSync(
			{ db: database.db, storage: test_storage },
			owner,
			claimed!.id,
			new Uint8Array(image),
		)
		const [row] = await database.db.select().from(item).where(eq(item.id, claimed!.id))
		expect(row).toMatchObject({ syncStatus: "done", previewStatus: "ready" })
		expect(
			await database.db.$count(
				visionJob,
				and(eq(visionJob.itemId, claimed!.id), eq(visionJob.kind, "describe")),
			),
		).toBe(1)
	})

	test("a refusal pauses the whole queue, longer each time in a row", async () => {
		await importAll()
		const now = new Date()
		const first = await pauseSync(database.db, owner, { reason: "429" }, now)
		expect(first.getTime()).toBe(now.getTime() + 15 * 60_000)
		expect((await claimSyncBatch(database.db, owner, 5, now)).items).toHaveLength(0)
		const second = await pauseSync(database.db, owner, { reason: "429" }, now)
		expect(second.getTime()).toBe(now.getTime() + 30 * 60_000)
	})
})
