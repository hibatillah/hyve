import { afterAll, beforeAll, beforeEach, describe, expect, test } from "bun:test"

import { and, eq, sql } from "drizzle-orm"

import { createDatabase } from "../../src/lib/db/client"
import { itemTag, tag, user, visionJob } from "../../src/lib/db/schema"
import { type ItemServices, saveLink } from "../../src/lib/services/items"
import {
	addTagToItem,
	deleteTag,
	ensureTags,
	mergeTags,
	renameTag,
	TagNameTakenError,
} from "../../src/lib/services/tags"
import { resetTestDatabase, test_database_url } from "./test-database"
import { ensureTestBucket, test_storage } from "./test-storage"

let database: ReturnType<typeof createDatabase>
let services: ItemServices
const owner = "tags-user"

async function link(path: string) {
	return (await saveLink(services, owner, { url: `https://example.com/${path}` })).itemId
}

async function tagsOf(item_id: string) {
	return database.db
		.select({ name: tag.name, source: itemTag.source })
		.from(itemTag)
		.innerJoin(tag, eq(tag.id, itemTag.tagId))
		.where(eq(itemTag.itemId, item_id))
		.orderBy(tag.name)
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
	await database.db.insert(user).values({ id: owner, name: "T", email: "t@example.com" })
})

beforeEach(async () => {
	await database.db.execute(sql`truncate item, tag, vision_job cascade`)
})

afterAll(async () => {
	await database.pool.end()
})

describe("tag management", () => {
	test("removing a tag leaves its items and their other tags", async () => {
		const item_id = await link("a")
		const rail = await addTagToItem(database.db, owner, item_id, "rail")
		await addTagToItem(database.db, owner, item_id, "sidebar")
		const result = await deleteTag(database.db, owner, rail.id, { kind: "remove" })
		expect(result.itemIds).toEqual([item_id])
		expect(await tagsOf(item_id)).toEqual([{ name: "sidebar", source: "user" }])
	})

	test("merging keeps a hand-added tag as user even when the other one came from AI", async () => {
		const item_id = await link("b")
		const [rail, sidebar] = await ensureTags(database.db, owner, ["rail", "sidebar"])
		await database.db.insert(itemTag).values([
			{ userId: owner, itemId: item_id, tagId: rail!.id, source: "user" },
			{ userId: owner, itemId: item_id, tagId: sidebar!.id, source: "ai" },
		])
		const other = await link("c")
		await database.db
			.insert(itemTag)
			.values({ userId: owner, itemId: other, tagId: rail!.id, source: "ai" })

		const merged = await mergeTags(database.db, owner, rail!.id, sidebar!.id)
		expect(merged.items).toBe(2)
		expect(await tagsOf(item_id)).toEqual([{ name: "sidebar", source: "user" }])
		expect(await tagsOf(other)).toEqual([{ name: "sidebar", source: "ai" }])
		expect(await database.db.$count(tag, eq(tag.name, "rail"))).toBe(0)
	})

	test("deleting with re-tag queues a re-tag job for each item that had it", async () => {
		const first = await link("d")
		const second = await link("e")
		const rail = await addTagToItem(database.db, owner, first, "rail")
		await addTagToItem(database.db, owner, second, "rail")
		await deleteTag(database.db, owner, rail.id, { kind: "retag" })
		const jobs = await database.db
			.select({ itemId: visionJob.itemId })
			.from(visionJob)
			.where(and(eq(visionJob.kind, "retag"), eq(visionJob.status, "queued")))
		expect(jobs.map((job) => job.itemId).sort()).toEqual([first, second].sort())
	})

	test("renaming to a name in use asks for a merge instead", async () => {
		const item_id = await link("f")
		const rail = await addTagToItem(database.db, owner, item_id, "rail")
		await addTagToItem(database.db, owner, item_id, "sidebar")
		await expect(renameTag(database.db, owner, rail.id, "Sidebar")).rejects.toBeInstanceOf(
			TagNameTakenError,
		)
		await renameTag(database.db, owner, rail.id, "Side Rail")
		expect((await tagsOf(item_id)).map((row) => row.name).sort()).toEqual(["side-rail", "sidebar"])
	})
})
