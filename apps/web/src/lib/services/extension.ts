import {
	type ExtensionErrorInput,
	extensionErrorInput,
	type ExtensionSaveInput,
	type ExtensionSaveResult,
	normalizeUrl,
} from "@hyve/contracts"
import { createId } from "@paralleldrive/cuid2"
import { and, desc, eq, sql } from "drizzle-orm"

import type { Database, Executor } from "@/lib/db/client"
import { extensionError, folder, item, itemImage, sourcePost } from "@/lib/db/schema"
import { enqueueJob } from "@/lib/services/describe"
import { NotFoundError } from "@/lib/services/folders"
import type { ItemServices } from "@/lib/services/items"
import { thumbnailKey } from "@/lib/storage-client"
import { makeThumbnail } from "@/lib/thumbnail"

/** The largest thumbnail upload accepted; the extension sends about 40 KB. */
export const max_thumbnail_upload_bytes = 2 * 1024 * 1024

export class InvalidThumbnailError extends Error {
	constructor() {
		super("The thumbnail is not an image Hyve can read")
		this.name = "InvalidThumbnailError"
	}
}

const title_length = 120
const excerpt_length = 500

/** The first line of a caption, cut at a word, or "@handle on Instagram" when there is none. */
export function titleFromPost(post: ExtensionSaveInput["post"]): string | null {
	const first_line = post.caption
		?.split("\n")
		.find((line) => line.trim())
		?.trim()
	if (first_line) {
		if (first_line.length <= title_length) return first_line
		const cut = first_line.slice(0, title_length)
		return `${cut.slice(0, Math.max(cut.lastIndexOf(" "), title_length - 20)).trimEnd()}…`
	}
	const platform_name = { x: "X", instagram: "Instagram", tiktok: "TikTok", web: "the web" }[
		post.platform
	]
	return post.authorHandle ? `@${post.authorHandle} on ${platform_name}` : null
}

/** Hashtags written in a caption, lowercase, without the #. Stored as text, never as Hyve tags. */
export function hashtagsFrom(caption: string | null | undefined): string[] {
	const found = caption?.matchAll(/#([\p{L}\p{N}_]+)/gu) ?? []
	return [...new Set([...found].map((match) => match[1]!.toLowerCase()))].slice(0, 50)
}

/**
 * Saves one post read by the extension, with the thumbnail it made in the browser. A post that
 * was pasted earlier without a preview gets the thumbnail instead of a second row.
 */
export async function saveExtensionItem(
	services: Pick<ItemServices, "db" | "storage">,
	userId: string,
	input: ExtensionSaveInput,
	thumbnail_upload: Uint8Array,
): Promise<ExtensionSaveResult> {
	const { post } = input
	const normalized = normalizeUrl(post.url)
	const image_index = post.postKind === "carousel" ? post.imageIndex : 0
	// A carousel link pasted without an image number was stored at index 0 with no preview; the
	// first image picked for it fills that row instead of adding a second one.
	const pasted_without_index =
		image_index > 0 ? await findItem(services.db, userId, normalized.canonical_url, 0) : null
	const existing =
		(await findItem(services.db, userId, normalized.canonical_url, image_index)) ??
		(pasted_without_index?.previewStatus === "missing" ? pasted_without_index : null)
	if (existing?.previewStatus === "ready") {
		return { status: "already_saved", ...pickResult(existing) }
	}

	const thumbnail = await makeThumbnail(thumbnail_upload).catch(() => {
		throw new InvalidThumbnailError()
	})
	const item_id = existing?.itemId ?? createId()
	const object_key = thumbnailKey(userId, item_id)
	await services.storage.putThumbnail(object_key, thumbnail.body)
	const image_values = {
		itemId: item_id,
		objectKey: object_key,
		width: thumbnail.width,
		height: thumbnail.height,
		bytes: thumbnail.body.byteLength,
		dominantColor: thumbnail.dominantColor,
		sourceImageUrl: input.sourceImageUrl ?? post.imageUrls[Math.max(image_index - 1, 0)] ?? null,
	}

	const saved = await services.db.transaction(async (transaction) => {
		const source_post_id = await upsertSourcePost(
			transaction,
			userId,
			post,
			normalized.canonical_url,
		)
		if (existing) {
			await transaction.insert(itemImage).values(image_values).onConflictDoNothing()
			await transaction
				.update(item)
				.set({
					sourcePostId: source_post_id,
					imageIndex: image_index,
					url: post.url,
					previewStatus: "ready",
					kind: post.postKind === "video" ? "video" : "image",
					title: sql`coalesce(${item.title}, ${titleFromPost(post)})`,
					excerpt: sql`coalesce(${item.excerpt}, ${post.caption?.slice(0, excerpt_length) ?? null})`,
				})
				.where(and(eq(item.id, existing.itemId), eq(item.userId, userId)))
			await enqueueJob(transaction, userId, existing.itemId, "describe")
			return true
		}
		const [row] = await transaction
			.insert(item)
			.values({
				id: item_id,
				userId,
				folderId: input.folderId ?? null,
				sourcePostId: source_post_id,
				url: post.url,
				canonicalUrl: normalized.canonical_url,
				imageIndex: image_index,
				kind: post.postKind === "video" ? "video" : "image",
				title: titleFromPost(post),
				excerpt: post.caption?.slice(0, excerpt_length) ?? null,
				previewStatus: "ready",
				savedVia: "extension",
			})
			.onConflictDoNothing({ target: [item.userId, item.canonicalUrl, item.imageIndex] })
			.returning({ id: item.id })
		if (row) {
			await transaction.insert(itemImage).values(image_values)
			await enqueueJob(transaction, userId, row.id, "describe")
		}
		return Boolean(row)
	})

	const current = await findItem(services.db, userId, normalized.canonical_url, image_index)
	if (!current) throw new Error("Saving the post failed")
	if (!saved) {
		await services.storage.deleteObject(object_key)
		return { status: "already_saved", ...pickResult(current) }
	}
	return { status: existing ? "preview_added" : "saved", ...pickResult(current) }
}

async function upsertSourcePost(
	executor: Executor,
	userId: string,
	post: ExtensionSaveInput["post"],
	canonical_url: string,
): Promise<string> {
	const values = {
		platform: post.platform,
		authorHandle: post.authorHandle ?? null,
		authorName: post.authorName ?? null,
		caption: post.caption ?? null,
		hashtags: hashtagsFrom(post.caption),
		postKind: post.postKind,
		imageCount: post.imageUrls.length,
		fetchedAt: new Date(),
		rawMeta: { imageUrls: post.imageUrls, url: post.url },
	}
	const [row] = await executor
		.insert(sourcePost)
		.values({ userId, canonicalUrl: canonical_url, ...values })
		.onConflictDoUpdate({ target: [sourcePost.userId, sourcePost.canonicalUrl], set: values })
		.returning({ id: sourcePost.id })
	return row!.id
}

async function findItem(db: Database, userId: string, canonical_url: string, image_index: number) {
	const [found] = await db
		.select({
			itemId: item.id,
			previewStatus: item.previewStatus,
			folderId: item.folderId,
			folderName: folder.name,
		})
		.from(item)
		.leftJoin(folder, eq(folder.id, item.folderId))
		.where(
			and(
				eq(item.userId, userId),
				eq(item.canonicalUrl, canonical_url),
				eq(item.imageIndex, image_index),
			),
		)
	return found ?? null
}

function pickResult(found: { itemId: string; folderId: string | null; folderName: string | null }) {
	return { itemId: found.itemId, folderId: found.folderId, folderName: found.folderName }
}

/** Records a failure; the same failure again only raises the count and reopens it. */
export async function reportExtensionError(
	db: Database,
	userId: string,
	input: ExtensionErrorInput,
	user_agent: string | null,
): Promise<void> {
	const report = extensionErrorInput.parse(input)
	await db
		.insert(extensionError)
		.values({ userId, ...report, userAgent: user_agent })
		.onConflictDoUpdate({
			target: [
				extensionError.userId,
				extensionError.host,
				extensionError.selector,
				extensionError.errorCode,
				extensionError.extensionVersion,
			],
			set: {
				count: sql`${extensionError.count} + 1`,
				lastSeen: new Date(),
				pageUrl: report.pageUrl,
				message: report.message,
				userAgent: user_agent,
				resolvedAt: null,
			},
		})
}

export async function listExtensionErrors(db: Database, userId: string, limit = 100) {
	return db
		.select()
		.from(extensionError)
		.where(eq(extensionError.userId, userId))
		.orderBy(sql`${extensionError.resolvedAt} is not null`, desc(extensionError.lastSeen))
		.limit(limit)
}

export async function resolveExtensionError(
	db: Database,
	userId: string,
	errorId: string,
): Promise<void> {
	const updated = await db
		.update(extensionError)
		.set({ resolvedAt: new Date() })
		.where(and(eq(extensionError.id, errorId), eq(extensionError.userId, userId)))
		.returning({ id: extensionError.id })
	if (updated.length === 0) throw new NotFoundError("Error report")
}
