import { afterAll, beforeAll, beforeEach, describe, expect, test } from "bun:test"

import { eq, sql } from "drizzle-orm"

import { createDatabase } from "../../src/lib/db/client"
import { folder, item, user } from "../../src/lib/db/schema"
import {
	createFolder,
	deleteFolder,
	FolderDepthError,
	FolderNameTakenError,
	listFolders,
	updateFolder,
} from "../../src/lib/services/folders"
import { type ItemServices, listItems, saveLink } from "../../src/lib/services/items"
import { resetTestDatabase, test_database_url } from "./test-database"
import { ensureTestBucket, test_storage } from "./test-storage"

let database: ReturnType<typeof createDatabase>
let services: ItemServices
const owner = "folders-user"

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
	await database.db.insert(user).values({ id: owner, name: "F", email: "f@example.com" })
})

beforeEach(async () => {
	await database.db.execute(sql`truncate item, folder, tag cascade`)
})

afterAll(async () => {
	await database.pool.end()
})

describe("two-level folders", () => {
	test("a subfolder cannot hold folders: the service and the database both refuse", async () => {
		const kpop = await createFolder(database.db, owner, { name: "K-pop" })
		const twice = await createFolder(database.db, owner, { name: "TWICE", parentId: kpop.id })
		await expect(
			createFolder(database.db, owner, { name: "Nayeon", parentId: twice.id }),
		).rejects.toBeInstanceOf(FolderDepthError)
		// Straight to the database, past the service: the trigger refuses too.
		const failure = await database.db
			.insert(folder)
			.values({ userId: owner, name: "Nayeon", parentId: twice.id })
			.catch((error: { cause?: { code?: string } }) => error.cause?.code)
		expect(failure).toBe("23514")
	})

	test("a folder with subfolders cannot move inside another folder", async () => {
		const kpop = await createFolder(database.db, owner, { name: "K-pop" })
		await createFolder(database.db, owner, { name: "TWICE", parentId: kpop.id })
		const music = await createFolder(database.db, owner, { name: "Music" })
		await expect(
			updateFolder(database.db, owner, kpop.id, { name: "K-pop", parentId: music.id }),
		).rejects.toBeInstanceOf(FolderDepthError)
	})

	test("the same name is fine under different parents, refused under the same one", async () => {
		const kpop = await createFolder(database.db, owner, { name: "K-pop" })
		const jpop = await createFolder(database.db, owner, { name: "J-pop" })
		await createFolder(database.db, owner, { name: "Live", parentId: kpop.id })
		await createFolder(database.db, owner, { name: "Live", parentId: jpop.id })
		await createFolder(database.db, owner, { name: "Live" })
		await expect(
			createFolder(database.db, owner, { name: "live", parentId: kpop.id }),
		).rejects.toBeInstanceOf(FolderNameTakenError)
		const paths = (await listFolders(database.db, owner)).map((found) => found.path)
		expect(paths).toContain("K-pop/Live")
		expect(paths).toContain("J-pop/Live")
	})

	test("a parent's gallery includes its subfolders' items unless only its own", async () => {
		const kpop = await createFolder(database.db, owner, { name: "K-pop" })
		const twice = await createFolder(database.db, owner, { name: "TWICE", parentId: kpop.id })
		await saveLink(services, owner, { url: "https://example.com/own", folderId: kpop.id })
		await saveLink(services, owner, { url: "https://example.com/twice", folderId: twice.id })
		const all = await listItems(services, owner, { scope: { kind: "folder", folderId: kpop.id } })
		expect(all.items).toHaveLength(2)
		const own = await listItems(services, owner, {
			scope: { kind: "folder", folderId: kpop.id, ownOnly: true },
		})
		expect(own.items.map((found) => found.url)).toEqual(["https://example.com/own"])
		const [summary] = (await listFolders(database.db, owner)).filter(
			(found) => found.id === kpop.id,
		)
		expect(summary).toMatchObject({ itemCount: 1, totalItemCount: 2, subfolderCount: 1 })
	})

	test("deleting a parent moves its subfolders to the top level by default", async () => {
		const kpop = await createFolder(database.db, owner, { name: "K-pop" })
		const twice = await createFolder(database.db, owner, { name: "TWICE", parentId: kpop.id })
		await saveLink(services, owner, { url: "https://example.com/a", folderId: kpop.id })
		await saveLink(services, owner, { url: "https://example.com/b", folderId: twice.id })
		const result = await deleteFolder(database.db, owner, kpop.id, { moveTo: null })
		expect(result).toEqual({ movedItems: 1, deletedFolders: 1 })
		const [kept] = await database.db.select().from(folder).where(eq(folder.id, twice.id))
		expect(kept?.parentId).toBeNull()
		expect(await database.db.$count(item, eq(item.folderId, twice.id))).toBe(1)
	})

	test("deleting a parent with its subfolders sends all their items to the same place", async () => {
		const kpop = await createFolder(database.db, owner, { name: "K-pop" })
		const twice = await createFolder(database.db, owner, { name: "TWICE", parentId: kpop.id })
		const keep = await createFolder(database.db, owner, { name: "Keep" })
		await saveLink(services, owner, { url: "https://example.com/a", folderId: kpop.id })
		await saveLink(services, owner, { url: "https://example.com/b", folderId: twice.id })
		const result = await deleteFolder(database.db, owner, kpop.id, {
			moveTo: keep.id,
			subfolders: "delete",
		})
		expect(result).toEqual({ movedItems: 2, deletedFolders: 2 })
		expect(await database.db.$count(item, eq(item.folderId, keep.id))).toBe(2)
		expect(await database.db.$count(folder)).toBe(1)
	})

	test("items cannot be sent into a subfolder that is being deleted", async () => {
		const kpop = await createFolder(database.db, owner, { name: "K-pop" })
		const twice = await createFolder(database.db, owner, { name: "TWICE", parentId: kpop.id })
		await expect(
			deleteFolder(database.db, owner, kpop.id, { moveTo: twice.id, subfolders: "delete" }),
		).rejects.toBeInstanceOf(FolderDepthError)
		expect(await database.db.$count(folder)).toBe(2)
	})
})
