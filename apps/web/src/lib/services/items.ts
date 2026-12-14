import { normalizeUrl } from "@hyve/contracts"
import { createId } from "@paralleldrive/cuid2"
import { and, desc, eq, inArray, isNull, lt, lte, or, sql } from "drizzle-orm"

import type { Database } from "@/lib/db/client"
import { folder, item, itemDescription, itemImage, itemTag } from "@/lib/db/schema"
import type { LinkPreviewer } from "@/lib/link-preview"
import { enqueueJob } from "@/lib/services/describe"
import { folderAndSubfolderIds, NotFoundError } from "@/lib/services/folders"
import { type ItemTagLink, tagsForItems } from "@/lib/services/tags"
import { type Storage, thumbnailKey } from "@/lib/storage-client"

export type ItemServices = {
	db: Database
	storage: Pick<Storage, "putThumbnail" | "deleteObject" | "signThumbnailUrl">
	previewLink: LinkPreviewer
}

export type SavedLinkResult =
	| { status: "saved"; itemId: string }
	| { status: "already_saved"; itemId: string; folderName: string | null }

export type SaveLinkResult =
	| SavedLinkResult
	/** A social post the extension should read first; nothing was saved. */
	| { status: "needs_extension"; platform: "x" | "instagram" | "tiktok"; imageIndex: number }

/**
 * Saves a pasted link. The same link (after normalizeUrl) is never stored twice: the
 * dedupe key is a database constraint, so a race ends in "already saved" as well.
 */
export async function saveLink(
	services: ItemServices,
	userId: string,
	input: { url: string; folderId?: string | null },
): Promise<SavedLinkResult>
export async function saveLink(
	services: ItemServices,
	userId: string,
	input: { url: string; folderId?: string | null },
	options: { askExtension: boolean },
): Promise<SaveLinkResult>
export async function saveLink(
	services: ItemServices,
	userId: string,
	input: { url: string; folderId?: string | null },
	options: { askExtension?: boolean } = {},
): Promise<SaveLinkResult> {
	const normalized = normalizeUrl(input.url)
	const existing = await findByLink(
		services.db,
		userId,
		normalized.canonical_url,
		normalized.image_index,
	)
	if (existing) return { status: "already_saved", ...existing }

	if (options.askExtension && normalized.platform !== "web") {
		return {
			status: "needs_extension",
			platform: normalized.platform,
			imageIndex: normalized.image_index,
		}
	}

	// Without the extension's read, a social post is saved without a preview for it to fill later.
	const preview =
		normalized.platform === "web" ? await services.previewLink(input.url.trim()) : null
	const item_id = createId()
	const object_key = thumbnailKey(userId, item_id)
	const thumbnail = preview?.thumbnail ?? null
	if (thumbnail) await services.storage.putThumbnail(object_key, thumbnail.body)

	const inserted = await services.db.transaction(async (transaction) => {
		const [row] = await transaction
			.insert(item)
			.values({
				id: item_id,
				userId,
				folderId: input.folderId ?? null,
				url: input.url.trim(),
				canonicalUrl: normalized.canonical_url,
				imageIndex: normalized.image_index,
				kind: normalized.platform === "web" ? "link" : "image",
				title: preview?.title ?? null,
				excerpt: preview?.excerpt ?? null,
				previewStatus: thumbnail ? "ready" : "missing",
				savedVia: "web",
			})
			.onConflictDoNothing({ target: [item.userId, item.canonicalUrl, item.imageIndex] })
			.returning({ id: item.id })
		if (row && thumbnail) {
			await transaction.insert(itemImage).values({
				itemId: row.id,
				objectKey: object_key,
				width: thumbnail.width,
				height: thumbnail.height,
				bytes: thumbnail.body.byteLength,
				dominantColor: thumbnail.dominantColor,
				sourceImageUrl: preview?.sourceImageUrl ?? null,
			})
			await enqueueJob(transaction, userId, row.id, "describe")
		}
		return row
	})

	if (inserted) return { status: "saved", itemId: inserted.id }
	if (thumbnail) await services.storage.deleteObject(object_key)
	const raced = await findByLink(
		services.db,
		userId,
		normalized.canonical_url,
		normalized.image_index,
	)
	if (!raced) throw new Error("Saving the link failed")
	return { status: "already_saved", ...raced }
}

async function findByLink(
	db: Database,
	userId: string,
	canonical_url: string,
	image_index: number,
) {
	const [found] = await db
		.select({ itemId: item.id, folderName: folder.name })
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

export type ItemScope =
	| { kind: "all" }
	| { kind: "inbox" }
	/** A folder with its subfolders' items, or only its own when ownOnly. */
	| { kind: "folder"; folderId: string; ownOnly?: boolean }

export type GalleryItem = {
	id: string
	title: string | null
	url: string
	host: string
	excerpt: string | null
	note: string | null
	kind: "image" | "video" | "link"
	folderId: string | null
	folderName: string | null
	previewStatus: "ready" | "missing"
	/** Items picked from the same carousel share it ("From the same post"). */
	sourcePostId: string | null
	describeStatus: "waiting" | "running" | "done" | "failed"
	/** What the vision model wrote about the item, once described. */
	summary: string | null
	createdAt: string
	thumbnail: { url: string; width: number; height: number; dominantColor: string | null } | null
	tags: Omit<ItemTagLink, "itemId">[]
}

export type ItemPage = { items: GalleryItem[]; nextCursor: string | null }

/** One page of the masonry, newest first, with signed thumbnail URLs and tags. */
export async function listItems(
	services: Pick<ItemServices, "db" | "storage">,
	userId: string,
	options: { scope: ItemScope; tagIds?: string[]; cursor?: string | null; limit?: number },
): Promise<ItemPage> {
	const limit = Math.min(options.limit ?? 40, 100)
	const filters = [eq(item.userId, userId)]
	if (options.scope.kind === "inbox") filters.push(isNull(item.folderId))
	if (options.scope.kind === "folder") {
		filters.push(
			options.scope.ownOnly
				? eq(item.folderId, options.scope.folderId)
				: inArray(
						item.folderId,
						folderAndSubfolderIds(services.db, userId, options.scope.folderId),
					),
		)
	}
	for (const tag_id of options.tagIds ?? []) {
		const tagged = services.db
			.select({ itemId: itemTag.itemId })
			.from(itemTag)
			.where(and(eq(itemTag.userId, userId), eq(itemTag.tagId, tag_id)))
		filters.push(inArray(item.id, tagged))
	}
	const cursor = decodeCursor(options.cursor)
	if (cursor) {
		filters.push(
			or(
				lt(item.createdAt, cursor.createdAt),
				and(eq(item.createdAt, cursor.createdAt), lt(item.id, cursor.id)),
			)!,
		)
	}

	const rows = await services.db
		.select({
			item,
			image: itemImage,
			folderName: folder.name,
			summary: itemDescription.summary,
		})
		.from(item)
		.leftJoin(itemImage, eq(itemImage.itemId, item.id))
		.leftJoin(itemDescription, eq(itemDescription.itemId, item.id))
		.leftJoin(folder, eq(folder.id, item.folderId))
		.where(and(...filters))
		.orderBy(desc(item.createdAt), desc(item.id))
		.limit(limit + 1)

	const page = rows.slice(0, limit)
	const tags = await tagsForItems(
		services.db,
		userId,
		page.map((row) => row.item.id),
	)
	const items = await Promise.all(
		page.map(async ({ item: row, image, folderName, summary }) => ({
			id: row.id,
			title: row.title,
			url: row.url,
			host: new URL(row.url).hostname.replace(/^www\./, ""),
			excerpt: row.excerpt,
			note: row.note,
			kind: row.kind,
			folderId: row.folderId,
			folderName,
			previewStatus: row.previewStatus,
			sourcePostId: row.sourcePostId,
			describeStatus: row.describeStatus,
			summary: summary || null,
			createdAt: row.createdAt.toISOString(),
			thumbnail: image
				? {
						url: await services.storage.signThumbnailUrl(image.objectKey),
						width: image.width,
						height: image.height,
						dominantColor: image.dominantColor,
					}
				: null,
			tags: tags
				.filter((link) => link.itemId === row.id)
				.map(({ id, name, source }) => ({ id, name, source })),
		})),
	)
	const last = page.at(-1)
	return {
		items,
		nextCursor:
			rows.length > limit && last ? encodeCursor(last.item.createdAt, last.item.id) : null,
	}
}

/**
 * The newest thumbnails of every folder, keyed by folder id ("" for Inbox), for the folder cards.
 * With rollUp, a subfolder's items count toward its top-level folder instead.
 */
export async function recentThumbnailsByFolder(
	services: Pick<ItemServices, "db" | "storage">,
	userId: string,
	options: { perFolder?: number; rollUp?: boolean } = {},
): Promise<Map<string, string[]>> {
	const group = options.rollUp
		? sql`coalesce(${folder.parentId}, ${item.folderId})`
		: sql`${item.folderId}`
	const ranked = services.db
		.select({
			groupId: sql<string | null>`${group}`.as("group_id"),
			objectKey: itemImage.objectKey,
			position:
				sql<number>`row_number() over (partition by ${group} order by ${item.createdAt} desc, ${item.id} desc)`.as(
					"position",
				),
		})
		.from(item)
		.innerJoin(itemImage, eq(itemImage.itemId, item.id))
		.leftJoin(folder, eq(folder.id, item.folderId))
		.where(eq(item.userId, userId))
		.as("ranked")
	const rows = await services.db
		.select()
		.from(ranked)
		.where(lte(ranked.position, options.perFolder ?? 3))
		.orderBy(ranked.groupId, ranked.position)
	const by_folder = new Map<string, string[]>()
	for (const row of rows) {
		const key = row.groupId ?? ""
		const urls = by_folder.get(key) ?? []
		urls.push(await services.storage.signThumbnailUrl(row.objectKey))
		by_folder.set(key, urls)
	}
	return by_folder
}

export async function countItems(db: Database, userId: string): Promise<number> {
	return db.$count(item, eq(item.userId, userId))
}

/** Moves an item to a folder, or to Inbox with null. The composite key rejects another user's folder. */
export async function moveItem(
	db: Database,
	userId: string,
	itemId: string,
	folderId: string | null,
): Promise<void> {
	const moved = await db
		.update(item)
		.set({ folderId })
		.where(and(eq(item.id, itemId), eq(item.userId, userId)))
		.returning({ id: item.id })
	if (moved.length === 0) throw new NotFoundError("Item")
}

export async function updateItemText(
	db: Database,
	userId: string,
	itemId: string,
	input: { title?: string | null; note?: string | null },
): Promise<void> {
	const changes: Partial<typeof item.$inferInsert> = {}
	if (input.title !== undefined) {
		changes.title = input.title?.trim() || null
		changes.titleSource = "user"
	}
	if (input.note !== undefined) changes.note = input.note?.trim() || null
	const updated = await db
		.update(item)
		.set(changes)
		.where(and(eq(item.id, itemId), eq(item.userId, userId)))
		.returning({ id: item.id })
	if (updated.length === 0) throw new NotFoundError("Item")
}

/** Deletes the row and returns the thumbnail key, which the caller removes from storage. */
export async function deleteItem(
	db: Database,
	userId: string,
	itemId: string,
): Promise<{ objectKey: string | null }> {
	return db.transaction(async (transaction) => {
		const [image] = await transaction
			.select({ objectKey: itemImage.objectKey })
			.from(itemImage)
			.innerJoin(item, eq(item.id, itemImage.itemId))
			.where(and(eq(item.id, itemId), eq(item.userId, userId)))
		const deleted = await transaction
			.delete(item)
			.where(and(eq(item.id, itemId), eq(item.userId, userId)))
			.returning({ id: item.id })
		if (deleted.length === 0) throw new NotFoundError("Item")
		return { objectKey: image?.objectKey ?? null }
	})
}

function encodeCursor(created_at: Date, id: string): string {
	return Buffer.from(JSON.stringify([created_at.toISOString(), id])).toString("base64url")
}

function decodeCursor(cursor: string | null | undefined): { createdAt: Date; id: string } | null {
	if (!cursor) return null
	try {
		const [created_at, id] = JSON.parse(Buffer.from(cursor, "base64url").toString()) as [
			string,
			string,
		]
		const date = new Date(created_at)
		return Number.isNaN(date.getTime()) || typeof id !== "string" ? null : { createdAt: date, id }
	} catch {
		return null
	}
}
