import type { ImportChunkResult, InstagramImportChunk } from "@hyve/contracts"
import { InvalidUrlError, normalizeUrl } from "@hyve/contracts"
import { createId } from "@paralleldrive/cuid2"
import { and, asc, desc, eq, inArray, isNull, lte, or, sql } from "drizzle-orm"

import type { Database } from "@/lib/db/client"
import {
	importMapping,
	importRun,
	item,
	itemImage,
	itemTag,
	sourcePost,
	syncPause,
} from "@/lib/db/schema"
import { enqueueJob } from "@/lib/services/describe"
import { hashtagsFrom, titleFromPost } from "@/lib/services/extension"
import { NotFoundError } from "@/lib/services/folders"
import { ensureTags } from "@/lib/services/tags"
import { type Storage, thumbnailKey } from "@/lib/storage-client"
import { makeThumbnail } from "@/lib/thumbnail"

/** A sync claim holds an item for this long, so two browsers never fetch the same post. */
export const sync_lease_ms = 5 * 60 * 1000
export const max_sync_attempts = 5
const excerpt_length = 500

// ---------------------------------------------------------------------------------------------
// Import runs and collection mappings

/** The run to continue (still running), or a new one. */
export async function startImportRun(db: Database, userId: string) {
	const [running] = await db
		.select()
		.from(importRun)
		.where(
			and(
				eq(importRun.userId, userId),
				eq(importRun.platform, "instagram"),
				eq(importRun.status, "running"),
			),
		)
		.orderBy(desc(importRun.startedAt))
		.limit(1)
	if (running) return running
	const [created] = await db
		.insert(importRun)
		.values({ id: createId(), userId, platform: "instagram", cursor: { nextChunk: 0 } })
		.returning()
	return created!
}

export async function finishImportRun(db: Database, userId: string, runId: string) {
	const [finished] = await db
		.update(importRun)
		.set({ status: "done", finishedAt: new Date() })
		.where(and(eq(importRun.id, runId), eq(importRun.userId, userId)))
		.returning()
	if (!finished) throw new NotFoundError("Import run")
	return finished
}

/** Saves which Hyve folder each Instagram collection goes to; null (Inbox) removes the mapping. */
export async function saveImportMappings(
	db: Database,
	userId: string,
	mappings: { collection: string; folderId: string | null }[],
) {
	await db.transaction(async (transaction) => {
		for (const mapping of mappings) {
			if (mapping.folderId) {
				await transaction
					.insert(importMapping)
					.values({
						userId,
						platform: "instagram",
						sourceCollection: mapping.collection,
						folderId: mapping.folderId,
					})
					.onConflictDoUpdate({
						target: [importMapping.userId, importMapping.platform, importMapping.sourceCollection],
						set: { folderId: mapping.folderId },
					})
			} else {
				await transaction
					.delete(importMapping)
					.where(
						and(
							eq(importMapping.userId, userId),
							eq(importMapping.platform, "instagram"),
							eq(importMapping.sourceCollection, mapping.collection),
						),
					)
			}
		}
	})
}

export async function listImportMappings(db: Database, userId: string) {
	return db
		.select({ collection: importMapping.sourceCollection, folderId: importMapping.folderId })
		.from(importMapping)
		.where(and(eq(importMapping.userId, userId), eq(importMapping.platform, "instagram")))
}

/**
 * Imports one chunk of saved posts. Each post goes to the folder of its first collection (or
 * Inbox); its other collections become tags with source = import. Posts are saved without a
 * thumbnail and wait in the sync queue. A post saved before counts as skippedDuplicate, so
 * running the import again creates nothing.
 */
export async function importInstagramChunk(
	db: Database,
	userId: string,
	chunk: InstagramImportChunk,
): Promise<ImportChunkResult> {
	const [run] = await db
		.select()
		.from(importRun)
		.where(and(eq(importRun.id, chunk.runId), eq(importRun.userId, userId)))
	if (!run) throw new NotFoundError("Import run")
	const mappings = new Map(
		(await listImportMappings(db, userId)).map((mapping) => [mapping.collection, mapping.folderId]),
	)
	const result: ImportChunkResult = { created: 0, skippedDuplicate: 0, failed: 0 }

	for (const post of chunk.posts) {
		let normalized: ReturnType<typeof normalizeUrl>
		try {
			normalized = normalizeUrl(post.url)
		} catch (error) {
			if (error instanceof InvalidUrlError) {
				result.failed += 1
				continue
			}
			throw error
		}
		if (normalized.platform !== "instagram") {
			result.failed += 1
			continue
		}
		const [first_collection, ...other_collections] = post.collections
		const folder_id = first_collection ? (mappings.get(first_collection) ?? null) : null
		const caption = post.caption ?? null
		const hashtags = post.hashtags.length > 0 ? post.hashtags : hashtagsFrom(caption)
		const read_post = {
			platform: "instagram" as const,
			url: post.url,
			imageUrls: [],
			imageIndex: 0,
			postKind: "single" as const,
			caption,
		}

		const created = await db.transaction(async (transaction) => {
			const [source] = await transaction
				.insert(sourcePost)
				.values({
					userId,
					platform: "instagram",
					canonicalUrl: normalized.canonical_url,
					caption,
					hashtags: hashtags.map((hashtag) => hashtag.replace(/^#/, "").toLowerCase()),
					postKind: "single",
					rawMeta: { import: "instagram", url: post.url },
				})
				.onConflictDoUpdate({
					target: [sourcePost.userId, sourcePost.canonicalUrl],
					set: { caption: sql`coalesce(${sourcePost.caption}, excluded.caption)` },
				})
				.returning({ id: sourcePost.id })
			// A carousel from the export gets its first image only, like any import without a picker.
			const [row] = await transaction
				.insert(item)
				.values({
					id: createId(),
					userId,
					folderId: folder_id,
					sourcePostId: source!.id,
					url: post.url,
					canonicalUrl: normalized.canonical_url,
					imageIndex: 0,
					kind: "image",
					title: titleFromPost(read_post),
					excerpt: caption?.slice(0, excerpt_length) ?? null,
					previewStatus: "missing",
					syncStatus: "pending",
					savedVia: "import",
					savedAt: post.savedAt ? new Date(post.savedAt) : null,
					importRunId: run.id,
				})
				.onConflictDoNothing({ target: [item.userId, item.canonicalUrl, item.imageIndex] })
				.returning({ id: item.id })
			if (!row) return false
			if (other_collections.length > 0) {
				const tags = await ensureTags(transaction, userId, other_collections)
				await transaction
					.insert(itemTag)
					.values(
						tags.map((found) => ({
							userId,
							itemId: row.id,
							tagId: found.id,
							source: "import" as const,
						})),
					)
					.onConflictDoNothing()
			}
			return true
		})
		if (created) result.created += 1
		else result.skippedDuplicate += 1
	}

	await db
		.update(importRun)
		.set({
			seen: sql`${importRun.seen} + ${chunk.posts.length}`,
			created: sql`${importRun.created} + ${result.created}`,
			skippedDuplicate: sql`${importRun.skippedDuplicate} + ${result.skippedDuplicate}`,
			failed: sql`${importRun.failed} + ${result.failed}`,
			cursor: { nextChunk: chunk.chunkIndex + 1 },
		})
		.where(eq(importRun.id, run.id))
	return result
}

// ---------------------------------------------------------------------------------------------
// Extension sync queue

export async function syncPausedUntil(
	db: Database,
	userId: string,
	now: Date,
): Promise<Date | null> {
	const [pause] = await db.select().from(syncPause).where(eq(syncPause.userId, userId))
	return pause && pause.pausedUntil > now ? pause.pausedUntil : null
}

/**
 * Claims up to `limit` pending items, highest priority first, skipping ones another browser
 * holds. FOR UPDATE SKIP LOCKED keeps two claims at once from overlapping.
 */
export async function claimSyncBatch(
	db: Database,
	userId: string,
	limit: number,
	now: Date,
): Promise<{ items: { id: string; url: string; platform: string }[]; pausedUntil: Date | null }> {
	const paused_until = await syncPausedUntil(db, userId, now)
	if (paused_until) return { items: [], pausedUntil: paused_until }
	const claimed = await db.transaction(async (transaction) => {
		const ids = transaction
			.select({ id: item.id })
			.from(item)
			.where(
				and(
					eq(item.userId, userId),
					eq(item.syncStatus, "pending"),
					or(isNull(item.syncAfter), lte(item.syncAfter, now)),
					or(isNull(item.syncLockedUntil), lte(item.syncLockedUntil, now)),
				),
			)
			.orderBy(desc(item.syncPriority), asc(item.createdAt))
			.limit(limit)
			.for("update", { skipLocked: true })
		return transaction
			.update(item)
			.set({ syncLockedUntil: new Date(now.getTime() + sync_lease_ms) })
			.where(inArray(item.id, ids))
			.returning({
				id: item.id,
				url: item.url,
				priority: item.syncPriority,
				createdAt: item.createdAt,
			})
	})
	claimed.sort(
		(left, right) =>
			right.priority - left.priority || left.createdAt.getTime() - right.createdAt.getTime(),
	)
	return {
		items: claimed.map(({ id, url }) => ({ id, url, platform: normalizeUrl(url).platform })),
		pausedUntil: null,
	}
}

/** The extension fetched the post's image: store the thumbnail, finish the item, queue its description. */
export async function completeSync(
	services: { db: Database; storage: Pick<Storage, "putThumbnail"> },
	userId: string,
	itemId: string,
	upload: Uint8Array,
) {
	const { db } = services
	const [found] = await db
		.select({ id: item.id, syncStatus: item.syncStatus })
		.from(item)
		.where(and(eq(item.id, itemId), eq(item.userId, userId)))
	if (!found) throw new NotFoundError("Item")
	if (found.syncStatus === "done") return { syncStatus: "done" as const }
	const thumbnail = await makeThumbnail(upload)
	const object_key = thumbnailKey(userId, itemId)
	await services.storage.putThumbnail(object_key, thumbnail.body)
	await db.transaction(async (transaction) => {
		await transaction
			.insert(itemImage)
			.values({
				itemId,
				objectKey: object_key,
				width: thumbnail.width,
				height: thumbnail.height,
				bytes: thumbnail.body.byteLength,
				dominantColor: thumbnail.dominantColor,
			})
			.onConflictDoNothing()
		await transaction
			.update(item)
			.set({
				previewStatus: "ready",
				syncStatus: "done",
				syncLockedUntil: null,
				lastSyncError: null,
			})
			.where(eq(item.id, itemId))
		// The description waits until now: before the thumbnail there was nothing to describe.
		await enqueueJob(transaction, userId, itemId, "describe")
		await transaction.update(syncPause).set({ consecutive: 0 }).where(eq(syncPause.userId, userId))
	})
	return { syncStatus: "done" as const }
}

/** A failed fetch: try again later with growing backoff, or give up after max_sync_attempts. */
export async function failSync(
	db: Database,
	userId: string,
	itemId: string,
	error: string,
	now: Date,
) {
	const [updated] = await db
		.update(item)
		.set({
			syncAttempts: sql`${item.syncAttempts} + 1`,
			syncStatus: sql`case when ${item.syncAttempts} + 1 >= ${max_sync_attempts} then 'failed'::sync_status else ${item.syncStatus} end`,
			syncAfter: sql`${now.toISOString()}::timestamptz + make_interval(mins => 5 * power(2, ${item.syncAttempts})::int)`,
			syncLockedUntil: null,
			lastSyncError: error.slice(0, 500),
		})
		.where(and(eq(item.id, itemId), eq(item.userId, userId), eq(item.syncStatus, "pending")))
		.returning({ syncStatus: item.syncStatus, syncAfter: item.syncAfter })
	if (!updated) throw new NotFoundError("Pending item")
	return updated
}

/**
 * Instagram refused: the whole queue waits. The wait doubles with each refusal in a row (15 minutes,
 * 30, 60…, at most a day) unless Instagram said how long.
 */
export async function pauseSync(
	db: Database,
	userId: string,
	input: { reason: string; retryAfter?: number },
	now: Date,
): Promise<Date> {
	const [current] = await db.select().from(syncPause).where(eq(syncPause.userId, userId))
	const consecutive = (current?.consecutive ?? 0) + 1
	const wait_ms = input.retryAfter
		? input.retryAfter * 1000
		: Math.min(15 * 60_000 * 2 ** (consecutive - 1), 24 * 3600_000)
	const paused_until = new Date(now.getTime() + wait_ms)
	await db
		.insert(syncPause)
		.values({ userId, pausedUntil: paused_until, reason: input.reason, consecutive })
		.onConflictDoUpdate({
			target: syncPause.userId,
			set: { pausedUntil: paused_until, reason: input.reason, consecutive },
		})
	// Release the claimed items so the next run takes them first.
	await db
		.update(item)
		.set({ syncLockedUntil: null })
		.where(and(eq(item.userId, userId), eq(item.syncStatus, "pending")))
	return paused_until
}

/** A post being looked at right now jumps the queue. */
export async function prioritizeSync(db: Database, userId: string, itemId: string) {
	await db
		.update(item)
		.set({ syncPriority: 10 })
		.where(and(eq(item.id, itemId), eq(item.userId, userId), eq(item.syncStatus, "pending")))
}

export async function syncCounts(db: Database, userId: string, now: Date) {
	const rows = await db
		.select({ status: item.syncStatus, count: sql<number>`count(*)::int` })
		.from(item)
		.where(eq(item.userId, userId))
		.groupBy(item.syncStatus)
	const counts = { pending: 0, done: 0, failed: 0 }
	for (const row of rows) counts[row.status] = row.count
	return { ...counts, pausedUntil: await syncPausedUntil(db, userId, now) }
}
