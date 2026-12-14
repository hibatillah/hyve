import { afterAll, beforeAll, beforeEach, describe, expect, test } from "bun:test"

import { requireMcpAuth } from "@better-auth/mcp"
import { eq, sql } from "drizzle-orm"

import type { Embedder } from "../../src/lib/ai/types"
import { createAuth, mcpResource } from "../../src/lib/auth-config"
import { createDatabase } from "../../src/lib/db/client"
import { itemDescription, user } from "../../src/lib/db/schema"
import { createFolder } from "../../src/lib/services/folders"
import { type ItemServices, saveLink } from "../../src/lib/services/items"
import { saveItemFromMcp, searchItems, type SearchServices } from "../../src/lib/services/search"
import { addTagToItem } from "../../src/lib/services/tags"
import { resetTestDatabase, test_database_url } from "./test-database"
import { ensureTestBucket, test_storage } from "./test-storage"

let database: ReturnType<typeof createDatabase>
let item_services: ItemServices
let search_services: SearchServices
const owner = "mcp-user"
const stranger = "mcp-stranger"

// "sidebar" points one way, everything else another, so similarity is predictable.
function fakeVector(text: string): number[] {
	const vector = Array.from({ length: 768 }, () => 0)
	vector[/sidebar|rail|navigation/i.test(text) ? 0 : 1] = 1
	return vector
}
const fake_embedder: Embedder = {
	name: "fake-embedding",
	dimensions: 768,
	batchSize: 100,
	async embed(texts) {
		return texts.map(fakeVector)
	},
}

async function describedLink(
	user_id: string,
	url: string,
	summary: string,
	folder_id: string | null = null,
) {
	const saved = await saveLink(item_services, user_id, { url, folderId: folder_id })
	await database.db
		.insert(itemDescription)
		.values({ itemId: saved.itemId, userId: user_id, summary, embedding: fakeVector(summary) })
	return saved.itemId
}

beforeAll(async () => {
	await resetTestDatabase()
	await ensureTestBucket()
	database = createDatabase(test_database_url)
	item_services = {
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
	search_services = {
		db: database.db,
		storage: test_storage,
		embedder: fake_embedder,
		embeddingBudget: { dailyLimit: 1000, reserve: 100 },
	}
	await database.db.insert(user).values([
		{ id: owner, name: "M", email: "m@example.com" },
		{ id: stranger, name: "S", email: "s@example.com" },
	])
})

beforeEach(async () => {
	await database.db.execute(sql`truncate item, folder, tag, ai_usage cascade`)
})

afterAll(async () => {
	await database.pool.end()
})

describe("search_items", () => {
	test("items carrying the named tag come first, then similar descriptions", async () => {
		const tagged = await describedLink(owner, "https://example.com/tagged", "A pricing table")
		await addTagToItem(database.db, owner, tagged, "sidebar")
		const similar = await describedLink(owner, "https://example.com/similar", "A navigation rail")
		await describedLink(owner, "https://example.com/unrelated", "A beach at sunset")

		const result = await searchItems(search_services, owner, { query: "sidebar", limit: 20 })
		expect(result.items.map((found) => [found.id, found.matchedBy])).toEqual([
			[tagged, "tag"],
			[similar, "vector"],
		])
	})

	test("never returns another user's items", async () => {
		const own = await describedLink(owner, "https://example.com/mine", "A sidebar")
		await describedLink(stranger, "https://example.com/theirs", "A sidebar")
		const result = await searchItems(search_services, owner, { query: "sidebar", limit: 20 })
		expect(result.items.map((found) => found.id)).toEqual([own])
	})

	test("a parent folder path includes its subfolders unless told not to", async () => {
		const kpop = await createFolder(database.db, owner, { name: "K-pop" })
		const twice = await createFolder(database.db, owner, { name: "TWICE", parentId: kpop.id })
		const in_twice = await describedLink(owner, "https://example.com/t", "A sidebar", twice.id)
		await describedLink(owner, "https://example.com/elsewhere", "A sidebar")

		const all = await searchItems(search_services, owner, {
			query: "sidebar",
			folder: "K-pop",
			limit: 20,
		})
		expect(all.items.map((found) => [found.id, found.folder])).toEqual([[in_twice, "K-pop/TWICE"]])
		const own = await searchItems(search_services, owner, {
			query: "sidebar",
			folder: "k-pop",
			includeSubfolders: false,
			limit: 20,
		})
		expect(own.items).toHaveLength(0)
	})

	test("without an embedder it falls back to keywords in the descriptions", async () => {
		const found = await describedLink(owner, "https://example.com/k", "Icon-only sidebar on dark")
		const result = await searchItems({ ...search_services, embedder: null }, owner, {
			query: "icon-only",
			limit: 20,
		})
		expect(result.items.map((item) => [item.id, item.matchedBy])).toEqual([[found, "keyword"]])
	})
})

describe("save_item", () => {
	test("saves through the same dedupe as every other way in", async () => {
		const first = await saveItemFromMcp(item_services, owner, {
			url: "https://www.example.com/a?utm_source=x",
		})
		expect(first.alreadySaved).toBe(false)
		const again = await saveItemFromMcp(item_services, owner, { url: "https://example.com/a" })
		expect(again).toMatchObject({ alreadySaved: true, item: { id: first.item.id } })
		const [row] = await database.db
			.select({ savedVia: sql<string>`saved_via` })
			.from(sql`item`)
			.where(eq(sql`id`, first.item.id))
		expect(row?.savedVia).toBe("mcp")
	})
})

describe("/api/mcp", () => {
	test("a call with no access token gets a 401 that points to the authorization server", async () => {
		const auth = createAuth({
			db: database.db,
			mailSender: { async sendMagicLink() {} },
			baseURL: "http://localhost:3000",
			secret: "integration-test-secret-0000000000000000",
		})
		const handler = requireMcpAuth(auth, async () => new Response("reached"), {
			resource: mcpResource("http://localhost:3000"),
		})
		const response = await handler(
			new Request("http://localhost:3000/api/mcp", {
				method: "POST",
				headers: { "content-type": "application/json" },
				body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/list" }),
			}),
		)
		expect(response.status).toBe(401)
		expect(response.headers.get("www-authenticate")).toContain("resource_metadata")
	})
})
