import { z } from "zod"

const id = z.string().min(1).max(64)

/** One saved post from the Instagram export, parsed and cleaned in the browser. */
export const importedPost = z.object({
	url: z.url({ protocol: /^https?$/ }),
	caption: z.string().max(5000).nullish(),
	hashtags: z.array(z.string().max(100)).max(60).default([]),
	/** When it was saved on Instagram, ISO 8601. */
	savedAt: z.iso.datetime({ offset: true }).nullish(),
	/** Instagram collections it is in, in export order; the first decides the folder. */
	collections: z.array(z.string().max(200)).max(20).default([]),
})
export type ImportedPost = z.infer<typeof importedPost>

/** POST /api/v1/import/instagram: about 200 posts, under the 4.5 MB request limit. */
export const instagramImportChunk = z.object({
	runId: id,
	/** Position of this chunk, saved as the run's cursor so an interrupted import can resume. */
	chunkIndex: z.number().int().min(0),
	posts: z.array(importedPost).min(1).max(250),
})
export type InstagramImportChunk = z.infer<typeof instagramImportChunk>

export const importChunkResult = z.object({
	created: z.number(),
	skippedDuplicate: z.number(),
	failed: z.number(),
})
export type ImportChunkResult = z.infer<typeof importChunkResult>

/** GET /api/v1/sync/next: posts the extension should fetch a thumbnail for. */
export const syncBatch = z.object({
	items: z.array(z.object({ id, url: z.string(), platform: z.string() })),
	/** When the queue may run again after Instagram refused, or null. */
	pausedUntil: z.string().nullable(),
})
export type SyncBatch = z.infer<typeof syncBatch>

export const syncFailureInput = z.object({ error: z.string().min(1).max(500) })

export const syncPauseInput = z.object({
	reason: z.string().min(1).max(500),
	/** Seconds until Instagram should be tried again, when it said so. */
	retryAfter: z
		.number()
		.int()
		.min(1)
		.max(7 * 24 * 3600)
		.optional(),
})
