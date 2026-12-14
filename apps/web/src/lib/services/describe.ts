import { createId } from "@paralleldrive/cuid2"
import { and, asc, eq, inArray, isNotNull, isNull, lte, sql } from "drizzle-orm"
import { alias } from "drizzle-orm/pg-core"
import { z } from "zod"

import type { Embedder, VisionModel } from "@/lib/ai/types"
import { ModelBusyError } from "@/lib/ai/types"
import type { Database, Executor } from "@/lib/db/client"
import {
	aiUsage,
	folder,
	folderTag,
	item,
	itemDescription,
	itemImage,
	itemTag,
	sourcePost,
	tag,
	type VisionJob,
	visionJob,
} from "@/lib/db/schema"
import type { Storage } from "@/lib/storage-client"

export const prompt_version = 1
/** Cosine similarity above which a proposed tag is taken to mean an existing one. */
export const tag_similarity_threshold = 0.86
const max_vocabulary = 200
const stuck_after_ms = 10 * 60 * 1000

export type DescribeServices = {
	db: Database
	storage: Pick<Storage, "getObjectBytes">
	vision: VisionModel | null
	embedder: Embedder | null
	/** Embedding requests per Pacific day, and how many of them stay for searches and new tags. */
	embeddingBudget: { dailyLimit: number; reserve: number }
	now?: () => Date
}

const clock = (services: Pick<DescribeServices, "now">) => services.now?.() ?? new Date()

// ---------------------------------------------------------------------------------------------
// Prompt and answer

export const describedImage = z.object({
	title: z.string().trim().min(1).max(120),
	summary: z.string().trim().max(1200).default(""),
	attributes: z
		.record(z.string(), z.union([z.string(), z.number(), z.boolean()]))
		.default({})
		.transform((values) =>
			Object.fromEntries(
				Object.entries(values)
					.slice(0, 8)
					.map(([key, value]) => [key.slice(0, 40), String(value).slice(0, 200)]),
			),
		),
	tags: z.array(z.string()).default([]),
})
export type DescribedImage = z.infer<typeof describedImage>

/** The JSON object in a model answer, tolerating prose or a code fence around it. */
export function parseModelJson<T>(text: string, schema: z.ZodType<T>): T {
	const start = text.indexOf("{")
	const end = text.lastIndexOf("}")
	if (start < 0 || end <= start) throw new Error("The model answer has no JSON object")
	return schema.parse(JSON.parse(text.slice(start, end + 1)))
}

/** Like normalizeTagName: lowercase, no "#", spaces and underscores as hyphens, 40 characters at most. */
export function cleanTagNames(names: string[], limit = 6): string[] {
	const cleaned = names
		.map((name) =>
			name
				.toLowerCase()
				.replace(/^#+/, "")
				.trim()
				.replace(/[_\s]+/g, "-")
				.slice(0, 40),
		)
		.filter(Boolean)
	return [...new Set(cleaned)].slice(0, limit)
}

/** The item's folder path, top level first ("K-pop", then "TWICE"); empty for Inbox. */
type FolderContext = { name: string; description: string | null }[]

function contextLines(folder_path: FolderContext): string[] {
	if (folder_path.length === 0) {
		return ["The item is in the Inbox: it has no folder yet, so describe it in general terms."]
	}
	const path = folder_path.map((level) => level.name).join(" / ")
	return [
		`The item was saved in the folder "${path}".`,
		...folder_path
			.filter((level) => level.description)
			.map((level) => `What "${level.name}" is for, in the owner's words: ${level.description}`),
		"Describe it with that folder as the context: what makes it useful there.",
	]
}

function vocabularyLine(vocabulary: string[]): string {
	return vocabulary.length > 0
		? `Choose tags from this list: ${vocabulary.join(", ")}. Propose a new tag only if none of them fits.`
		: "There are no tags yet; propose fitting ones."
}

export function buildDescribePrompt(input: {
	folder: FolderContext
	vocabulary: string[]
	caption: string | null
}): string {
	return [
		"You describe one saved image for a personal library of visual references.",
		...contextLines(input.folder),
		input.caption ? `Caption of the original post: "${input.caption.slice(0, 600)}"` : "",
		"Answer in English with only one JSON object, no other text and no code fence:",
		'{"title": "...", "summary": "...", "attributes": {"key": "value"}, "tags": ["..."]}',
		"- title: 3 to 8 words naming what the image shows.",
		"- summary: 1 to 3 plain sentences on what it shows and what is worth keeping it for.",
		"- attributes: 2 to 6 short facts that fit the folder, such as layout, components, colors, place or style.",
		"- tags: 3 to 6 lowercase singular tags.",
		vocabularyLine(input.vocabulary),
	]
		.filter(Boolean)
		.join("\n")
}

export function buildRetagPrompt(input: {
	folder: FolderContext
	vocabulary: string[]
	title: string | null
	summary: string
	attributes: Record<string, string>
}): string {
	return [
		"You tag one saved item in a personal library of visual references, from its description.",
		...contextLines(input.folder),
		`Title: ${input.title ?? "(none)"}`,
		`Description: ${input.summary}`,
		`Facts: ${Object.entries(input.attributes)
			.map(([key, value]) => `${key}: ${value}`)
			.join("; ")}`,
		'Answer with only one JSON object, no other text: {"tags": ["..."]}',
		"Give 3 to 6 lowercase singular tags.",
		vocabularyLine(input.vocabulary),
	].join("\n")
}

// ---------------------------------------------------------------------------------------------
// Daily embedding budget (the API's limit resets at midnight Pacific)

const pacific_date = new Intl.DateTimeFormat("en-CA", {
	timeZone: "America/Los_Angeles",
	year: "numeric",
	month: "2-digit",
	day: "2-digit",
})

/** YYYY-MM-DD in Pacific time. */
export function pacificDay(moment: Date): string {
	return pacific_date.format(moment)
}

function pacificOffsetMinutes(moment: Date): number {
	const name =
		new Intl.DateTimeFormat("en-US", {
			timeZone: "America/Los_Angeles",
			timeZoneName: "shortOffset",
		})
			.formatToParts(moment)
			.find((part) => part.type === "timeZoneName")?.value ?? "GMT-8"
	const match = name.match(/GMT([+-])(\d+)(?::(\d+))?/)
	if (!match) return -480
	const minutes = Number(match[2]) * 60 + Number(match[3] ?? 0)
	return match[1] === "-" ? -minutes : minutes
}

/** The next midnight in Pacific time, when the daily request limits reset. */
export function nextPacificMidnight(moment: Date): Date {
	const [year, month, day] = pacificDay(moment).split("-").map(Number) as [number, number, number]
	const midnight_as_utc = Date.UTC(year, month - 1, day + 1)
	const guess = new Date(midnight_as_utc - pacificOffsetMinutes(moment) * 60_000)
	// Correct once for a DST change between now and midnight.
	return new Date(midnight_as_utc - pacificOffsetMinutes(guess) * 60_000)
}

/**
 * Counts `count` requests against today's usage of a model, only if that keeps it at or under
 * `limit`. Returns false, and counts nothing, when it would go over.
 */
export async function takeModelRequests(
	db: Database,
	model: string,
	count: number,
	limit: number,
	now: Date,
): Promise<boolean> {
	const day = pacificDay(now)
	if (count > limit) return false
	await db.insert(aiUsage).values({ day, model, requests: 0 }).onConflictDoNothing()
	const updated = await db
		.update(aiUsage)
		.set({ requests: sql`${aiUsage.requests} + ${count}` })
		.where(
			and(
				eq(aiUsage.day, day),
				eq(aiUsage.model, model),
				lte(sql`${aiUsage.requests} + ${count}`, limit),
			),
		)
		.returning({ requests: aiUsage.requests })
	return updated.length > 0
}

export async function embeddingRequestsToday(db: Database, model: string, now: Date) {
	const [row] = await db
		.select({ requests: aiUsage.requests })
		.from(aiUsage)
		.where(and(eq(aiUsage.day, pacificDay(now)), eq(aiUsage.model, model)))
	return row?.requests ?? 0
}

// ---------------------------------------------------------------------------------------------
// Queue

/** Queues a job for an item; a job of the same kind already waiting or running is kept instead. */
export async function enqueueJob(
	executor: Executor,
	userId: string,
	itemId: string,
	kind: VisionJob["kind"],
	runAfter?: Date,
): Promise<void> {
	await executor
		.insert(visionJob)
		.values({ id: createId(), userId, itemId, kind, runAfter: runAfter ?? new Date() })
		.onConflictDoNothing()
	if (kind === "describe") {
		await executor
			.update(item)
			.set({ describeStatus: "waiting" })
			.where(and(eq(item.id, itemId), eq(item.userId, userId)))
	}
}

/** Queues describe jobs for every item of a user that has a thumbnail and no description yet. */
export async function enqueueWaitingItems(db: Database, userId: string): Promise<number> {
	const waiting = await db
		.select({ id: item.id })
		.from(item)
		.innerJoin(itemImage, eq(itemImage.itemId, item.id))
		.leftJoin(
			visionJob,
			and(
				eq(visionJob.itemId, item.id),
				eq(visionJob.kind, "describe"),
				inArray(visionJob.status, ["queued", "running"]),
			),
		)
		.where(and(eq(item.userId, userId), eq(item.describeStatus, "waiting"), isNull(visionJob.id)))
	for (const row of waiting) await enqueueJob(db, userId, row.id, "describe")
	return waiting.length
}

/**
 * Claims up to `limit` queued jobs whose time has come. FOR UPDATE SKIP LOCKED means two workers
 * running at once never get the same job.
 */
export async function claimJobs(
	db: Database,
	options: {
		limit: number
		kinds: VisionJob["kind"][]
		itemId?: string
		userId?: string
		now: Date
	},
): Promise<VisionJob[]> {
	return db.transaction(async (transaction) => {
		const ids = transaction
			.select({ id: visionJob.id })
			.from(visionJob)
			.where(
				and(
					eq(visionJob.status, "queued"),
					lte(visionJob.runAfter, options.now),
					inArray(visionJob.kind, options.kinds),
					options.itemId ? eq(visionJob.itemId, options.itemId) : undefined,
					options.userId ? eq(visionJob.userId, options.userId) : undefined,
				),
			)
			.orderBy(asc(visionJob.runAfter))
			.limit(options.limit)
			.for("update", { skipLocked: true })
		return transaction
			.update(visionJob)
			.set({
				status: "running",
				lockedAt: options.now,
				attempts: sql`${visionJob.attempts} + 1`,
			})
			.where(inArray(visionJob.id, ids))
			.returning()
	})
}

/** Back off 1, 2, 4, 8… minutes, at most 6 hours. */
export function backoffDelayMs(attempts: number): number {
	return Math.min(60_000 * 2 ** Math.max(attempts - 1, 0), 6 * 60 * 60 * 1000)
}

async function finishJob(db: Database, job: VisionJob, model: string | null, now: Date) {
	await db
		.update(visionJob)
		.set({ status: "done", finishedAt: now, lastError: null, modelUsed: model })
		.where(eq(visionJob.id, job.id))
}

/** A refusal for now: back to the queue without using up an attempt. */
async function requeue(db: Database, job: VisionJob, run_after: Date, reason: string) {
	await db
		.update(visionJob)
		.set({
			status: "queued",
			runAfter: run_after,
			lockedAt: null,
			lastError: reason.slice(0, 500),
			attempts: sql`greatest(${visionJob.attempts} - 1, 0)`,
		})
		.where(eq(visionJob.id, job.id))
}

/** A failure: retried with backoff, or dead after max_attempts. */
async function failJob(db: Database, job: VisionJob, error: unknown, now: Date) {
	const message = (error instanceof Error ? error.message : String(error)).slice(0, 500)
	const dead = job.attempts >= job.maxAttempts
	await db
		.update(visionJob)
		.set({
			status: dead ? "dead" : "queued",
			runAfter: new Date(now.getTime() + backoffDelayMs(job.attempts)),
			lockedAt: null,
			lastError: message,
			finishedAt: dead ? now : null,
		})
		.where(eq(visionJob.id, job.id))
	if (dead && job.kind === "describe") {
		await db.update(item).set({ describeStatus: "failed" }).where(eq(item.id, job.itemId))
	}
}

/** Jobs left "running" by a worker that died go back to the queue. */
export async function sweepStuckJobs(db: Database, now: Date): Promise<number> {
	const released = await db
		.update(visionJob)
		.set({ status: "queued", lockedAt: null })
		.where(
			and(
				eq(visionJob.status, "running"),
				lte(visionJob.lockedAt, new Date(now.getTime() - stuck_after_ms)),
			),
		)
		.returning({ id: visionJob.id })
	return released.length
}

/** Puts a dead job back in the queue with fresh attempts (Settings › Descriptions › Retry). */
export async function retryDeadJob(db: Database, userId: string, jobId: string): Promise<void> {
	await db
		.update(visionJob)
		.set({ status: "queued", attempts: 0, runAfter: new Date(), lastError: null, finishedAt: null })
		.where(and(eq(visionJob.id, jobId), eq(visionJob.userId, userId), eq(visionJob.status, "dead")))
}

// ---------------------------------------------------------------------------------------------
// Vocabulary and tagging

/**
 * The tags the tagger may pick: starting tags of the folder and its parent, plus tags already used
 * in either. Inbox uses all of the user's tags.
 */
export async function folderVocabulary(
	executor: Executor,
	userId: string,
	folderId: string | null,
): Promise<string[]> {
	if (!folderId) {
		const all = await executor
			.select({ name: tag.name })
			.from(tag)
			.where(eq(tag.userId, userId))
			.orderBy(asc(tag.name))
			.limit(max_vocabulary)
		return all.map((row) => row.name)
	}
	const [found] = await executor
		.select({ parentId: folder.parentId })
		.from(folder)
		.where(and(eq(folder.id, folderId), eq(folder.userId, userId)))
	const folder_ids = found?.parentId ? [folderId, found.parentId] : [folderId]
	const starting = executor
		.select({ name: tag.name })
		.from(folderTag)
		.innerJoin(tag, eq(tag.id, folderTag.tagId))
		.where(and(eq(folderTag.userId, userId), inArray(folderTag.folderId, folder_ids)))
	const used = executor
		.selectDistinct({ name: tag.name })
		.from(itemTag)
		.innerJoin(item, eq(item.id, itemTag.itemId))
		.innerJoin(tag, eq(tag.id, itemTag.tagId))
		.where(and(eq(itemTag.userId, userId), inArray(item.folderId, folder_ids)))
	const [starting_rows, used_rows] = await Promise.all([starting, used])
	return [...new Set([...starting_rows, ...used_rows].map((row) => row.name))]
		.sort()
		.slice(0, max_vocabulary)
}

/**
 * Turns proposed tag names into tag ids: an exact name first, then the most similar existing tag
 * by embedding above the threshold, and only then a new tag (created_by = ai).
 */
export async function resolveTagNames(
	services: Pick<DescribeServices, "db" | "embedder" | "embeddingBudget" | "now">,
	userId: string,
	names: string[],
): Promise<string[]> {
	const { db } = services
	const cleaned = cleanTagNames(names)
	if (cleaned.length === 0) return []
	const existing = await db
		.select({ id: tag.id, name: tag.name })
		.from(tag)
		.where(and(eq(tag.userId, userId), inArray(tag.name, cleaned)))
	const by_name = new Map(existing.map((row) => [row.name, row.id]))
	const ids = cleaned.flatMap((name) => (by_name.has(name) ? [by_name.get(name)!] : []))
	const unmatched = cleaned.filter((name) => !by_name.has(name))
	if (unmatched.length === 0) return ids

	let vectors: number[][] | null = null
	const { embedder } = services
	if (
		embedder &&
		(await takeModelRequests(
			db,
			embedder.name,
			1,
			services.embeddingBudget.dailyLimit,
			clock(services),
		))
	) {
		vectors = await embedder.embed(unmatched, "similarity").catch(() => null)
	}

	for (const [position, name] of unmatched.entries()) {
		const vector = vectors?.[position] ?? null
		if (vector) {
			const [nearest] = await db
				.select({
					id: tag.id,
					similarity: sql<number>`1 - (${tag.embedding} <=> ${JSON.stringify(vector)}::vector)`,
				})
				.from(tag)
				.where(and(eq(tag.userId, userId), isNotNull(tag.embedding)))
				.orderBy(sql`${tag.embedding} <=> ${JSON.stringify(vector)}::vector`)
				.limit(1)
			if (nearest && Number(nearest.similarity) >= tag_similarity_threshold) {
				ids.push(nearest.id)
				continue
			}
		}
		const [created] = await db
			.insert(tag)
			.values({ id: createId(), userId, name, createdBy: "ai", embedding: vector })
			.onConflictDoUpdate({ target: [tag.userId, tag.name], set: { name } })
			.returning({ id: tag.id })
		ids.push(created!.id)
	}
	return [...new Set(ids)]
}

/** Replaces the item's AI tags; tags the owner added (source = user or import) are never touched. */
export async function replaceAiTags(
	db: Database,
	userId: string,
	itemId: string,
	tagIds: string[],
): Promise<void> {
	await db.transaction(async (transaction) => {
		await transaction
			.delete(itemTag)
			.where(and(eq(itemTag.itemId, itemId), eq(itemTag.userId, userId), eq(itemTag.source, "ai")))
		if (tagIds.length === 0) return
		await transaction
			.insert(itemTag)
			.values(tagIds.map((tag_id) => ({ userId, itemId, tagId: tag_id, source: "ai" as const })))
			.onConflictDoNothing()
	})
}

// ---------------------------------------------------------------------------------------------
// Steps

const parent_folder = alias(folder, "parent_folder")

async function loadItemContext(db: Database, job: VisionJob) {
	const [row] = await db
		.select({
			item,
			objectKey: itemImage.objectKey,
			folderName: folder.name,
			folderDescription: folder.description,
			parentName: parent_folder.name,
			parentDescription: parent_folder.description,
			caption: sourcePost.caption,
		})
		.from(item)
		.leftJoin(itemImage, eq(itemImage.itemId, item.id))
		.leftJoin(folder, eq(folder.id, item.folderId))
		.leftJoin(parent_folder, eq(parent_folder.id, folder.parentId))
		.leftJoin(sourcePost, eq(sourcePost.id, item.sourcePostId))
		.where(and(eq(item.id, job.itemId), eq(item.userId, job.userId)))
	if (!row) return null
	const folder_path: FolderContext = []
	if (row.parentName) folder_path.push({ name: row.parentName, description: row.parentDescription })
	if (row.folderName) folder_path.push({ name: row.folderName, description: row.folderDescription })
	return { ...row, folderPath: folder_path }
}

class PermanentJobError extends Error {}

async function describeStep(services: DescribeServices, job: VisionJob) {
	const { db, vision } = services
	if (!vision) throw new ModelBusyError("No vision model is configured")
	const context = await loadItemContext(db, job)
	if (!context) throw new PermanentJobError("The item is gone")
	if (!context.objectKey) throw new PermanentJobError("The item has no thumbnail to describe")
	await db.update(item).set({ describeStatus: "running" }).where(eq(item.id, job.itemId))

	const folder_context = context.folderPath
	const vocabulary = await folderVocabulary(db, job.userId, context.item.folderId)
	const image = await services.storage.getObjectBytes(context.objectKey)
	const answer = await vision.generate({
		prompt: buildDescribePrompt({ folder: folder_context, vocabulary, caption: context.caption }),
		image: { bytes: image, mimeType: "image/webp" },
	})
	const described = parseModelJson(answer, describedImage)

	const values = {
		summary: described.summary,
		attributes: described.attributes,
		visionModel: vision.name,
		promptVersion: prompt_version,
		folderIdAtDescribe: context.item.folderId,
		embedding: null,
		generatedAt: clock(services),
	}
	await db
		.insert(itemDescription)
		.values({ itemId: job.itemId, userId: job.userId, ...values })
		.onConflictDoUpdate({ target: itemDescription.itemId, set: values })
	if (context.item.titleSource === "auto") {
		await db.update(item).set({ title: described.title }).where(eq(item.id, job.itemId))
	}
	const tag_ids = await resolveTagNames(services, job.userId, described.tags)
	await replaceAiTags(db, job.userId, job.itemId, tag_ids)
	await db.update(item).set({ describeStatus: "done" }).where(eq(item.id, job.itemId))
	await enqueueJob(db, job.userId, job.itemId, "embed")
	return vision.name
}

async function retagStep(services: DescribeServices, job: VisionJob) {
	const { db, vision } = services
	if (!vision) throw new ModelBusyError("No vision model is configured")
	const context = await loadItemContext(db, job)
	if (!context) throw new PermanentJobError("The item is gone")
	const [description] = await db
		.select()
		.from(itemDescription)
		.where(eq(itemDescription.itemId, job.itemId))
	if (!description) {
		// Nothing to re-tag from yet: describe it instead, which tags it too.
		await enqueueJob(db, job.userId, job.itemId, "describe")
		return null
	}
	const vocabulary = await folderVocabulary(db, job.userId, context.item.folderId)
	const answer = await vision.generate({
		prompt: buildRetagPrompt({
			folder: context.folderPath,
			vocabulary,
			title: context.item.title,
			summary: description.summary,
			attributes: description.attributes,
		}),
	})
	const { tags } = parseModelJson(answer, z.object({ tags: z.array(z.string()).default([]) }))
	await replaceAiTags(db, job.userId, job.itemId, await resolveTagNames(services, job.userId, tags))
	await enqueueJob(db, job.userId, job.itemId, "embed")
	return vision.name
}

/** The text an item is searched by: title, summary, facts and tags. */
async function embeddingTexts(db: Database, item_ids: string[]): Promise<Map<string, string>> {
	const rows = await db
		.select({
			itemId: item.id,
			title: item.title,
			summary: itemDescription.summary,
			attributes: itemDescription.attributes,
			tags: sql<
				string[]
			>`coalesce(array_agg(${tag.name}) filter (where ${tag.name} is not null), '{}')`,
		})
		.from(item)
		.innerJoin(itemDescription, eq(itemDescription.itemId, item.id))
		.leftJoin(itemTag, eq(itemTag.itemId, item.id))
		.leftJoin(tag, eq(tag.id, itemTag.tagId))
		.where(inArray(item.id, item_ids))
		.groupBy(item.id, itemDescription.itemId)
	return new Map(
		rows.map((row) => [
			row.itemId,
			[
				row.title ?? "",
				row.summary,
				Object.entries(row.attributes)
					.map(([key, value]) => `${key}: ${value}`)
					.join("; "),
				row.tags.length > 0 ? `Tags: ${row.tags.join(", ")}` : "",
			]
				.filter(Boolean)
				.join("\n"),
		]),
	)
}

/** One embedding request for many items; past the day's budget the jobs wait for midnight Pacific. */
async function embedBatch(services: DescribeServices, jobs: VisionJob[]) {
	const { db, embedder } = services
	const now = clock(services)
	if (jobs.length === 0) return { done: 0, retried: 0, dead: 0 }
	if (!embedder) {
		for (const job of jobs)
			await requeue(db, job, new Date(now.getTime() + 3600_000), "No embedder")
		return { done: 0, retried: jobs.length, dead: 0 }
	}
	const { dailyLimit: daily_limit, reserve } = services.embeddingBudget
	if (!(await takeModelRequests(db, embedder.name, 1, daily_limit - reserve, now))) {
		const midnight = nextPacificMidnight(now)
		for (const job of jobs) await requeue(db, job, midnight, "Daily embedding budget used")
		return { done: 0, retried: jobs.length, dead: 0 }
	}
	const texts = await embeddingTexts(
		db,
		jobs.map((job) => job.itemId),
	)
	const ready = jobs.filter((job) => texts.has(job.itemId))
	try {
		const vectors = await embedder.embed(
			ready.map((job) => texts.get(job.itemId)!),
			"document",
		)
		for (const [position, job] of ready.entries()) {
			await db
				.update(itemDescription)
				.set({ embedding: vectors[position]!, embedModel: embedder.name })
				.where(eq(itemDescription.itemId, job.itemId))
		}
		for (const job of jobs) await finishJob(db, job, embedder.name, now)
		return { done: jobs.length, retried: 0, dead: 0 }
	} catch (error) {
		let retried = 0
		let dead = 0
		for (const job of jobs) {
			if (error instanceof ModelBusyError) {
				await requeue(
					db,
					job,
					new Date(now.getTime() + backoffDelayMs(job.attempts)),
					error.message,
				)
				retried += 1
			} else {
				await failJob(db, job, error, now)
				if (job.attempts >= job.maxAttempts) dead += 1
				else retried += 1
			}
		}
		return { done: 0, retried, dead }
	}
}

async function runOne(services: DescribeServices, job: VisionJob) {
	const now = clock(services)
	try {
		const model =
			job.kind === "describe" ? await describeStep(services, job) : await retagStep(services, job)
		await finishJob(services.db, job, model, now)
		return "done" as const
	} catch (error) {
		if (error instanceof ModelBusyError) {
			const delay = error.retryAfterSeconds
				? error.retryAfterSeconds * 1000
				: backoffDelayMs(job.attempts)
			await requeue(services.db, job, new Date(now.getTime() + delay), error.message)
			if (job.kind === "describe") {
				await services.db
					.update(item)
					.set({ describeStatus: "waiting" })
					.where(eq(item.id, job.itemId))
			}
			return "retried" as const
		}
		if (error instanceof PermanentJobError) {
			await services.db
				.update(visionJob)
				.set({ status: "failed", lastError: error.message, finishedAt: now })
				.where(eq(visionJob.id, job.id))
			return "dead" as const
		}
		await failJob(services.db, job, error, now)
		return job.attempts >= job.maxAttempts ? ("dead" as const) : ("retried" as const)
	}
}

export type DrainResult = { done: number; retried: number; dead: number }

/**
 * Works through queued jobs until `limit` describe/retag jobs ran or the deadline passed, then
 * embeds whatever is waiting in batches. Used by after(), the Settings button and the cron.
 */
export async function drainJobs(
	services: DescribeServices,
	options: { limit: number; deadline: number; itemId?: string; userId?: string },
): Promise<DrainResult> {
	const result: DrainResult = { done: 0, retried: 0, dead: 0 }
	let ran = 0
	while (ran < options.limit && Date.now() < options.deadline) {
		const [job] = await claimJobs(services.db, {
			limit: 1,
			kinds: ["describe", "retag"],
			itemId: options.itemId,
			userId: options.userId,
			now: clock(services),
		})
		if (!job) break
		result[await runOne(services, job)] += 1
		ran += 1
	}
	const batch_size = services.embedder?.batchSize ?? 100
	while (Date.now() < options.deadline) {
		const jobs = await claimJobs(services.db, {
			limit: batch_size,
			kinds: ["embed"],
			itemId: options.itemId,
			userId: options.userId,
			now: clock(services),
		})
		if (jobs.length === 0) break
		const embedded = await embedBatch(services, jobs)
		result.done += embedded.done
		result.retried += embedded.retried
		result.dead += embedded.dead
		if (embedded.done === 0) break
	}
	return result
}

export type DescriptionCounts = Record<VisionJob["status"], number> & { waitingItems: number }

export async function descriptionCounts(db: Database, userId: string): Promise<DescriptionCounts> {
	const rows = await db
		.select({ status: visionJob.status, count: sql<number>`count(*)::int` })
		.from(visionJob)
		.where(eq(visionJob.userId, userId))
		.groupBy(visionJob.status)
	const counts: DescriptionCounts = {
		queued: 0,
		running: 0,
		done: 0,
		failed: 0,
		dead: 0,
		waitingItems: await db.$count(
			item,
			and(eq(item.userId, userId), eq(item.describeStatus, "waiting")),
		),
	}
	for (const row of rows) counts[row.status] = row.count
	return counts
}

export async function listStoppedJobs(db: Database, userId: string) {
	return db
		.select({
			id: visionJob.id,
			itemId: visionJob.itemId,
			kind: visionJob.kind,
			status: visionJob.status,
			lastError: visionJob.lastError,
			title: item.title,
			url: item.url,
			finishedAt: visionJob.finishedAt,
		})
		.from(visionJob)
		.innerJoin(item, eq(item.id, visionJob.itemId))
		.where(and(eq(visionJob.userId, userId), inArray(visionJob.status, ["dead", "failed"])))
		.orderBy(sql`${visionJob.finishedAt} desc nulls last`)
		.limit(50)
}
