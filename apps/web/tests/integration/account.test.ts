import { afterAll, beforeAll, describe, expect, test } from "bun:test"

import { ListObjectsV2Command } from "@aws-sdk/client-s3"
import { eq } from "drizzle-orm"
import sharp from "sharp"

import { createDatabase } from "../../src/lib/db/client"
import {
	folder,
	item,
	itemImage,
	itemTag,
	session,
	sourcePost,
	tag,
	user,
} from "../../src/lib/db/schema"
import {
	ConfirmationMismatchError,
	deleteAccount,
	exportLibrary,
} from "../../src/lib/services/account"
import { createFolder } from "../../src/lib/services/folders"
import { type ItemServices, saveLink } from "../../src/lib/services/items"
import { addTagToItem } from "../../src/lib/services/tags"
import { makeThumbnail } from "../../src/lib/thumbnail"
import { resetTestDatabase, test_database_url } from "./test-database"
import { ensureTestBucket, objectExists, test_storage } from "./test-storage"

let database: ReturnType<typeof createDatabase>
let services: ItemServices
const leaving = "account-leaving"
const staying = "account-staying"

async function objectsUnder(prefix: string) {
	const page = await test_storage.client.send(
		new ListObjectsV2Command({ Bucket: test_storage.bucket, Prefix: prefix }),
	)
	return (page.Contents ?? []).map((object) => object.Key)
}

beforeAll(async () => {
	await resetTestDatabase()
	await ensureTestBucket()
	database = createDatabase(test_database_url)
	const png = await sharp({
		create: { width: 400, height: 300, channels: 3, background: { r: 9, g: 9, b: 9 } },
	})
		.png()
		.toBuffer()
	const thumbnail = await makeThumbnail(png)
	services = {
		db: database.db,
		storage: test_storage,
		previewLink: async () => ({
			title: "Page",
			excerpt: null,
			siteName: null,
			sourceImageUrl: null,
			thumbnail,
		}),
	}
	await database.db.insert(user).values([
		{ id: leaving, name: "L", email: "leaving@example.com" },
		{ id: staying, name: "S", email: "staying@example.com" },
	])
})

afterAll(async () => {
	await database.pool.end()
})

describe("account", () => {
	test("export holds folders by path, items with tags and day-signed thumbnail links", async () => {
		const kpop = await createFolder(database.db, leaving, {
			name: "K-pop",
			startingTags: ["stage"],
		})
		const twice = await createFolder(database.db, leaving, { name: "TWICE", parentId: kpop.id })
		const saved = await saveLink(services, leaving, {
			url: "https://example.com/a",
			folderId: twice.id,
		})
		await addTagToItem(database.db, leaving, saved.itemId, "nayeon")

		const data = await exportLibrary(services, leaving)
		expect(data.folders.map((found) => found.path)).toEqual(["K-pop", "K-pop/TWICE"])
		expect(data.folders[0]?.startingTags).toEqual(["stage"])
		expect(data.items).toHaveLength(1)
		expect(data.items[0]).toMatchObject({
			url: "https://example.com/a",
			folder: "K-pop/TWICE",
			tags: [{ name: "nayeon", source: "user" }],
		})
		expect(data.items[0]?.thumbnailUrl).toContain("X-Amz-Signature")
	})

	test("a wrong confirmation deletes nothing", async () => {
		await expect(
			deleteAccount({ db: database.db, storage: test_storage }, leaving, "someone@example.com"),
		).rejects.toBeInstanceOf(ConfirmationMismatchError)
		expect(await database.db.$count(user, eq(user.id, leaving))).toBe(1)
	})

	test("deleting removes every row and every thumbnail of that user, and nobody else's", async () => {
		await saveLink(services, staying, { url: "https://example.com/kept" })
		await database.db.insert(session).values({
			id: "session-leaving",
			userId: leaving,
			token: "token-leaving",
			expiresAt: new Date(Date.now() + 3600_000),
			createdAt: new Date(),
			updatedAt: new Date(),
		})
		const before = await objectsUnder(`u/${leaving}/`)
		expect(before.length).toBeGreaterThan(0)

		const result = await deleteAccount(
			{ db: database.db, storage: test_storage },
			leaving,
			" Leaving@Example.com ",
		)
		expect(result.deletedObjects).toBe(before.length)
		expect(await objectsUnder(`u/${leaving}/`)).toEqual([])
		for (const table of [item, folder, tag, sourcePost, itemTag, session]) {
			expect(await database.db.$count(table, eq(table.userId, leaving))).toBe(0)
		}
		expect(await database.db.$count(itemImage)).toBe(1)
		const [kept] = await database.db.select({ key: itemImage.objectKey }).from(itemImage)
		expect(await objectExists(kept!.key)).toBe(true)
	})
})
