import { afterAll, beforeAll, beforeEach, describe, expect, test } from "bun:test"

import { eq, sql } from "drizzle-orm"
import sharp from "sharp"

import type { Embedder, VisionModel } from "../../src/lib/ai/types"
import { ModelBusyError } from "../../src/lib/ai/types"
import { createDatabase } from "../../src/lib/db/client"
import {
	aiUsage,
	item,
	itemDescription,
	itemTag,
	tag,
	user,
	visionJob,
} from "../../src/lib/db/schema"
import {
	claimJobs,
	type DescribeServices,
	drainJobs,
	enqueueJob,
	nextPacificMidnight,
	resolveTagNames,
	sweepStuckJobs,
} from "../../src/lib/services/describe"
import { createFolder } from "../../src/lib/services/folders"
import { type ItemServices, saveLink } from "../../src/lib/services/items"
import { addTagToItem } from "../../src/lib/services/tags"
import { makeThumbnail } from "../../src/lib/thumbnail"
import { resetTestDatabase, test_database_url } from "./test-database"
import { ensureTestBucket, test_storage } from "./test-storage"

let database: ReturnType<typeof createDatabase>
let item_services: ItemServices
const owner = "describe-user"
let vision_answer: () => Promise<string>

// Two fixed directions, so "sidebar" and "side bar" are similar and "beach" is not.
function fakeVector(text: string): number[] {
	const vector = Array.from({ length: 768 }, () => 0)
	vector[/side[ -]?bar|navigation/.test(text) ? 0 : /beach/.test(text) ? 2 : 1] = 1
	return vector
}

const fake_vision: VisionModel = {
	name: "fake-gemma",
	async generate() {
		return vision_answer()
	},
}
const fake_embedder: Embedder = {
	name: "fake-embedding",
	dimensions: 768,
	batchSize: 100,
	async embed(texts) {
		return texts.map(fakeVector)
	},
}

function services(overrides: Partial<DescribeServices> = {}): DescribeServices {
	return {
		db: database.db,
		storage: test_storage,
		vision: fake_vision,
		embedder: fake_embedder,
		embeddingBudget: { dailyLimit: 1000, reserve: 100 },
		...overrides,
	}
}

async function savedItem(url: string, folder_id: string | null = null): Promise<string> {
	const png = await sharp({
		create: { width: 600, height: 400, channels: 3, background: { r: 20, g: 40, b: 200 } },
	})
		.png()
		.toBuffer()
	const thumbnail = await makeThumbnail(png)
	item_services.previewLink = async () => ({
		title: "Page",
		excerpt: null,
		siteName: null,
		sourceImageUrl: null,
		thumbnail,
	})
	const saved = await saveLink(item_services, owner, { url, folderId: folder_id })
	return saved.itemId
}

beforeAll(async () => {
	await resetTestDatabase()
	await ensureTestBucket()
	database = createDatabase(test_database_url)
	item_services = { db: database.db, storage: test_storage, previewLink: async () => null as never }
	await database.db.insert(user).values({ id: owner, name: "D", email: "d@example.com" })
})

beforeEach(async () => {
	await database.db.execute(sql`truncate item, tag, folder, vision_job, ai_usage cascade`)
	vision_answer = async () =>
		JSON.stringify({
			title: "Icon-only sidebar",
			summary: "A dark sidebar with icons only.",
			attributes: { layout: "rail" },
			tags: ["side bar", "dark mode"],
		})
})

afterAll(async () => {
	await database.pool.end()
})

describe("vision queue", () => {
	test("saving a link with a thumbnail queues a describe job", async () => {
		const item_id = await savedItem("https://example.com/a")
		const jobs = await database.db.select().from(visionJob).where(eq(visionJob.itemId, item_id))
		expect(jobs).toMatchObject([{ kind: "describe", status: "queued" }])
	})

	test("two workers claiming at once never get the same job", async () => {
		for (const number of [1, 2, 3, 4, 5, 6]) await savedItem(`https://example.com/${number}`)
		const now = new Date()
		const [first, second] = await Promise.all([
			claimJobs(database.db, { limit: 4, kinds: ["describe"], now }),
			claimJobs(database.db, { limit: 4, kinds: ["describe"], now }),
		])
		const ids = [...first, ...second].map((job) => job.id)
		expect(new Set(ids).size).toBe(ids.length)
		expect(ids).toHaveLength(6)
	})

	test("a described item gets its title, summary, AI tags and an embedding", async () => {
		const ui = await createFolder(database.db, owner, { name: "UI", startingTags: ["sidebar"] })
		const item_id = await savedItem("https://example.com/ui", ui.id)
		const result = await drainJobs(services(), { limit: 5, deadline: Date.now() + 30_000 })
		expect(result.done).toBe(2)

		const [row] = await database.db.select().from(item).where(eq(item.id, item_id))
		expect(row).toMatchObject({ title: "Icon-only sidebar", describeStatus: "done" })
		const [description] = await database.db
			.select()
			.from(itemDescription)
			.where(eq(itemDescription.itemId, item_id))
		expect(description?.summary).toBe("A dark sidebar with icons only.")
		expect(description?.embedding).toHaveLength(768)

		const tags = await database.db
			.select({ name: tag.name, source: itemTag.source })
			.from(itemTag)
			.innerJoin(tag, eq(tag.id, itemTag.tagId))
			.where(eq(itemTag.itemId, item_id))
		// The starting tag "sidebar" has no embedding yet, so "side bar" becomes the new tag "side-bar".
		expect(tags.map((row) => row.name).sort()).toEqual(["dark-mode", "side-bar"])
		expect(tags.every((row) => row.source === "ai")).toBe(true)
	})

	test("a proposed tag close to an existing embedded tag reuses it", async () => {
		const [existing] = await database.db
			.insert(tag)
			.values({
				id: "tag-sidebar",
				userId: owner,
				name: "sidebar",
				embedding: fakeVector("sidebar"),
			})
			.returning()
		const ids = await resolveTagNames(services(), owner, ["side bar", "beach"])
		expect(ids[0]).toBe(existing!.id)
		expect(ids).toHaveLength(2)
	})

	test("tags the owner added survive describing and re-tagging", async () => {
		const item_id = await savedItem("https://example.com/kept")
		await addTagToItem(database.db, owner, item_id, "favourite")
		await drainJobs(services(), { limit: 5, deadline: Date.now() + 30_000 })
		await enqueueJob(database.db, owner, item_id, "retag")
		vision_answer = async () => JSON.stringify({ tags: ["beach"] })
		await drainJobs(services(), { limit: 5, deadline: Date.now() + 30_000 })
		const tags = await database.db
			.select({ name: tag.name, source: itemTag.source })
			.from(itemTag)
			.innerJoin(tag, eq(tag.id, itemTag.tagId))
			.where(eq(itemTag.itemId, item_id))
		expect(tags).toContainEqual({ name: "favourite", source: "user" })
		expect(tags.filter((row) => row.source === "ai").map((row) => row.name)).toEqual(["beach"])
	})

	test("a 429 puts the job back in the queue for later without using up an attempt", async () => {
		const item_id = await savedItem("https://example.com/busy")
		vision_answer = async () => {
			throw new ModelBusyError("429", 120)
		}
		const before = Date.now()
		const result = await drainJobs(services(), { limit: 5, deadline: Date.now() + 30_000 })
		expect(result.retried).toBe(1)
		const [job] = await database.db.select().from(visionJob).where(eq(visionJob.itemId, item_id))
		expect(job?.status).toBe("queued")
		expect(job?.attempts).toBe(0)
		expect(job!.runAfter.getTime()).toBeGreaterThanOrEqual(before + 119_000)
	})

	test("after max_attempts failures the job is dead and the item shows failed", async () => {
		const item_id = await savedItem("https://example.com/broken")
		vision_answer = async () => "not json"
		await database.db.update(visionJob).set({ maxAttempts: 2 })
		for (let round = 0; round < 2; round += 1) {
			await database.db.update(visionJob).set({ runAfter: new Date(0) })
			await drainJobs(services(), { limit: 5, deadline: Date.now() + 30_000 })
		}
		const [job] = await database.db.select().from(visionJob).where(eq(visionJob.itemId, item_id))
		expect(job?.status).toBe("dead")
		const [row] = await database.db.select().from(item).where(eq(item.id, item_id))
		expect(row?.describeStatus).toBe("failed")
	})

	test("past the daily budget, embed jobs wait for midnight Pacific", async () => {
		await savedItem("https://example.com/late")
		const now = new Date()
		const { pacificDay } = await import("../../src/lib/services/describe")
		await database.db
			.insert(aiUsage)
			.values({ day: pacificDay(now), model: "fake-embedding", requests: 900 })
		await drainJobs(services(), { limit: 5, deadline: Date.now() + 30_000 })
		const [embed_job] = await database.db
			.select()
			.from(visionJob)
			.where(eq(visionJob.kind, "embed"))
		expect(embed_job?.status).toBe("queued")
		expect(embed_job?.runAfter.toISOString()).toBe(nextPacificMidnight(now).toISOString())
	})

	test("a job left running by a dead worker goes back to the queue", async () => {
		await savedItem("https://example.com/stuck")
		await claimJobs(database.db, { limit: 1, kinds: ["describe"], now: new Date() })
		await database.db.update(visionJob).set({ lockedAt: new Date(Date.now() - 11 * 60_000) })
		expect(await sweepStuckJobs(database.db, new Date())).toBe(1)
	})
})
