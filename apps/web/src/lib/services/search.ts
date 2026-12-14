import { normalizeUrl } from "@hyve/contracts"
import type { McpItem, SearchItemsInput } from "@hyve/contracts"
import { createId } from "@paralleldrive/cuid2"
import { and, desc, eq, inArray, isNotNull, notInArray, type SQL, sql } from "drizzle-orm"

import type { Embedder } from "@/lib/ai/types"
import { item, itemDescription, itemImage, itemTag, sourcePost, tag } from "@/lib/db/schema"
import {
	cleanTagNames,
	enqueueJob,
	tag_similarity_threshold,
	takeModelRequests,
} from "@/lib/services/describe"
import {
	findFolderByPath,
	type FolderSummary,
	listFolders,
	NotFoundError,
} from "@/lib/services/folders"
import { type ItemServices, saveLink } from "@/lib/services/items"
import { thumbnailKey } from "@/lib/storage-client"
import { makeThumbnail } from "@/lib/thumbnail"

/** Below this cosine similarity a vector match is not shown. */
export const vector_similarity_floor = 0.55

export type SearchServices = Pick<ItemServices, "db" | "storage"> & {
	embedder: Embedder | null
	embeddingBudget: { dailyLimit: number; reserve: number }
	now?: () => Date
}

export class InvalidSearchError extends Error {}

/** A folder id or "K-pop/TWICE" path, to the folder ids searched. */
export function resolveFolderIds(
	folders: FolderSummary[],
	folder: string | undefined,
	include_subfolders: boolean,
): string[] | null {
	if (!folder) return null
	const found = folders.find((option) => option.id === folder) ?? findFolderByPath(folders, folder)
	if (!found) throw new NotFoundError(`Folder "${folder}"`)
	return include_subfolders
		? [
				found.id,
				...folders.filter((option) => option.parentId === found.id).map((option) => option.id),
			]
		: [found.id]
}

/** Words and two-word phrases of a query, as tag names to try ("icon only" as well as "icon"). */
export function queryTerms(query: string): string[] {
	const words = query
		.toLowerCase()
		.split(/[\s,;]+/)
		.map((word) => word.replace(/^#/, "").trim())
		.filter(Boolean)
	const pairs = words.slice(1).map((word, position) => `${words[position]} ${word}`)
	return cleanTagNames([query, ...pairs, ...words], 30)
}

type Candidate = { id: string; matchedBy: NonNullable<McpItem["matchedBy"]> }

/**
 * Tag pass first: items carrying tags the query names (exact name, then similar tags by
 * embedding), ranked by how many they carry and then by similarity to the query. If that leaves
 * room, a vector pass over the descriptions; with no embedder, a keyword pass instead.
 */
export async function searchItems(
	services: SearchServices,
	userId: string,
	input: SearchItemsInput & { limit: number },
): Promise<{ items: McpItem[]; nextCursor: string | null }> {
	const { db } = services
	const folders = await listFolders(db, userId)
	const folder_ids = resolveFolderIds(folders, input.folder, input.includeSubfolders ?? true)
	const offset = Number(input.cursor ?? 0) || 0
	const wanted = offset + input.limit + 1

	const base: SQL[] = [eq(item.userId, userId)]
	if (folder_ids) base.push(inArray(item.folderId, folder_ids))
	if (input.kind) base.push(eq(item.kind, input.kind))
	for (const name of cleanTagNames(input.tags ?? [], 10)) {
		base.push(
			inArray(
				item.id,
				db
					.select({ itemId: itemTag.itemId })
					.from(itemTag)
					.innerJoin(tag, eq(tag.id, itemTag.tagId))
					.where(and(eq(itemTag.userId, userId), eq(tag.name, name))),
			),
		)
	}

	// One embedding request per search, counted against the full day (the reserve is for this).
	let query_vector: number[] | null = null
	if (
		services.embedder &&
		(await takeModelRequests(
			db,
			services.embedder.name,
			1,
			services.embeddingBudget.dailyLimit,
			services.now?.() ?? new Date(),
		))
	) {
		query_vector =
			(await services.embedder.embed([input.query], "query").catch(() => null))?.[0] ?? null
	}
	const vector_literal = query_vector ? JSON.stringify(query_vector) : null

	const terms = queryTerms(input.query)
	const exact = await db
		.select({ id: tag.id })
		.from(tag)
		.where(and(eq(tag.userId, userId), inArray(tag.name, terms)))
	const tag_ids = new Set(exact.map((row) => row.id))
	if (vector_literal) {
		const similar = await db
			.select({ id: tag.id })
			.from(tag)
			.where(
				and(
					eq(tag.userId, userId),
					isNotNull(tag.embedding),
					sql`1 - (${tag.embedding} <=> ${vector_literal}::vector) >= ${tag_similarity_threshold}`,
				),
			)
			.limit(10)
		for (const row of similar) tag_ids.add(row.id)
	}

	const candidates: Candidate[] = []
	if (tag_ids.size > 0) {
		const matched_count = sql<number>`count(distinct ${itemTag.tagId})::int`
		const similarity = vector_literal
			? sql<number>`coalesce(max(1 - (${itemDescription.embedding} <=> ${vector_literal}::vector)), 0)`
			: sql<number>`0`
		const rows = await db
			.select({ id: item.id })
			.from(item)
			.innerJoin(itemTag, eq(itemTag.itemId, item.id))
			.leftJoin(itemDescription, eq(itemDescription.itemId, item.id))
			.where(and(...base, inArray(itemTag.tagId, [...tag_ids])))
			.groupBy(item.id)
			.orderBy(desc(matched_count), desc(similarity), desc(item.createdAt))
			.limit(wanted)
		candidates.push(...rows.map((row) => ({ id: row.id, matchedBy: "tag" as const })))
	}

	if (candidates.length < wanted) {
		const seen = candidates.map((candidate) => candidate.id)
		const not_seen = seen.length > 0 ? [notInArray(item.id, seen)] : []
		if (vector_literal) {
			const distance = sql`${itemDescription.embedding} <=> ${vector_literal}::vector`
			const rows = await db
				.select({ id: item.id })
				.from(item)
				.innerJoin(itemDescription, eq(itemDescription.itemId, item.id))
				.where(
					and(
						...base,
						...not_seen,
						isNotNull(itemDescription.embedding),
						sql`1 - (${distance}) >= ${vector_similarity_floor}`,
					),
				)
				.orderBy(distance)
				.limit(wanted - candidates.length)
			candidates.push(...rows.map((row) => ({ id: row.id, matchedBy: "vector" as const })))
		} else {
			const ts_query = sql`plainto_tsquery('simple', ${input.query})`
			const like = `%${input.query.replace(/[%_\\]/g, (character) => `\\${character}`)}%`
			// Items not described yet still match by title, excerpt or link.
			const rows = await db
				.select({ id: item.id })
				.from(item)
				.leftJoin(itemDescription, eq(itemDescription.itemId, item.id))
				.where(
					and(
						...base,
						...not_seen,
						sql`(${itemDescription.searchText} @@ ${ts_query} or ${item.title} ilike ${like} or ${item.excerpt} ilike ${like} or ${item.url} ilike ${like})`,
					),
				)
				.orderBy(
					desc(sql`coalesce(ts_rank(${itemDescription.searchText}, ${ts_query}), 0)`),
					desc(item.createdAt),
				)
				.limit(wanted - candidates.length)
			candidates.push(...rows.map((row) => ({ id: row.id, matchedBy: "keyword" as const })))
		}
	}

	const page = candidates.slice(offset, offset + input.limit)
	const details = await itemsForMcp(
		services,
		userId,
		folders,
		page.map((candidate) => candidate.id),
	)
	return {
		items: page.flatMap((candidate) => {
			const found = details.get(candidate.id)
			return found ? [{ ...found, matchedBy: candidate.matchedBy }] : []
		}),
		nextCursor: candidates.length > offset + input.limit ? String(offset + input.limit) : null,
	}
}

/** Items as MCP returns them: folder path, tag names, summary and a day-stable thumbnail URL. */
async function itemsForMcp(
	services: Pick<ItemServices, "db" | "storage">,
	userId: string,
	folders: FolderSummary[],
	item_ids: string[],
): Promise<Map<string, McpItem>> {
	if (item_ids.length === 0) return new Map()
	const rows = await services.db
		.select({
			id: item.id,
			title: item.title,
			url: item.url,
			folderId: item.folderId,
			summary: itemDescription.summary,
			objectKey: itemImage.objectKey,
			tags: sql<
				string[]
			>`coalesce(array_agg(${tag.name} order by ${tag.name}) filter (where ${tag.name} is not null), '{}')`,
		})
		.from(item)
		.leftJoin(itemDescription, eq(itemDescription.itemId, item.id))
		.leftJoin(itemImage, eq(itemImage.itemId, item.id))
		.leftJoin(itemTag, eq(itemTag.itemId, item.id))
		.leftJoin(tag, eq(tag.id, itemTag.tagId))
		.where(and(eq(item.userId, userId), inArray(item.id, item_ids)))
		.groupBy(item.id, itemDescription.itemId, itemImage.itemId)
	const paths = new Map(folders.map((folder) => [folder.id, folder.path]))
	const entries = await Promise.all(
		rows.map(
			async (row) =>
				[
					row.id,
					{
						id: row.id,
						title: row.title,
						url: row.url,
						folder: row.folderId ? (paths.get(row.folderId) ?? null) : null,
						tags: row.tags,
						summary: row.summary || null,
						thumbnailUrl: row.objectKey
							? await services.storage.signThumbnailUrl(row.objectKey)
							: null,
					},
				] as const,
		),
	)
	return new Map(entries)
}

export async function getItemForMcp(
	services: Pick<ItemServices, "db" | "storage">,
	userId: string,
	itemId: string,
) {
	const folders = await listFolders(services.db, userId)
	const base = (await itemsForMcp(services, userId, folders, [itemId])).get(itemId)
	if (!base) throw new NotFoundError("Item")
	const [row] = await services.db
		.select({
			kind: item.kind,
			note: item.note,
			createdAt: item.createdAt,
			savedAt: item.savedAt,
			attributes: itemDescription.attributes,
			platform: sourcePost.platform,
			authorHandle: sourcePost.authorHandle,
			caption: sourcePost.caption,
			postKind: sourcePost.postKind,
		})
		.from(item)
		.leftJoin(itemDescription, eq(itemDescription.itemId, item.id))
		.leftJoin(sourcePost, eq(sourcePost.id, item.sourcePostId))
		.where(and(eq(item.id, itemId), eq(item.userId, userId)))
	return {
		...base,
		kind: row!.kind,
		note: row!.note,
		attributes: row!.attributes ?? {},
		sourcePost: row!.platform
			? {
					platform: row!.platform,
					authorHandle: row!.authorHandle,
					caption: row!.caption,
					postKind: row!.postKind!,
				}
			: null,
		savedAt: (row!.savedAt ?? row!.createdAt).toISOString(),
	}
}

/**
 * save_item: the same dedupe and normalizeUrl() as every other way in. With a thumbnail the item is
 * stored with it and queued for a description; without one, a web page gets its preview like a
 * pasted link and a social post waits for the extension.
 */
export async function saveItemFromMcp(
	services: ItemServices,
	userId: string,
	input: { url: string; folderId?: string | null; tagIds?: string[]; thumbnail?: string },
): Promise<{ item: McpItem; alreadySaved: boolean }> {
	const { db } = services
	const normalized = normalizeUrl(input.url)
	const [existing] = await db
		.select({ id: item.id })
		.from(item)
		.where(
			and(
				eq(item.userId, userId),
				eq(item.canonicalUrl, normalized.canonical_url),
				eq(item.imageIndex, normalized.image_index),
			),
		)
	let item_id = existing?.id ?? null
	if (!item_id && input.thumbnail) {
		const thumbnail = await makeThumbnail(
			new Uint8Array(Buffer.from(input.thumbnail, "base64")),
		).catch(() => {
			throw new InvalidSearchError("The thumbnail is not an image Hyve can read")
		})
		const new_id = createId()
		const object_key = thumbnailKey(userId, new_id)
		await services.storage.putThumbnail(object_key, thumbnail.body)
		await db.transaction(async (transaction) => {
			await transaction.insert(item).values({
				id: new_id,
				userId,
				folderId: input.folderId ?? null,
				url: input.url,
				canonicalUrl: normalized.canonical_url,
				imageIndex: normalized.image_index,
				kind: normalized.platform === "web" ? "link" : "image",
				previewStatus: "ready",
				savedVia: "mcp",
			})
			await transaction.insert(itemImage).values({
				itemId: new_id,
				objectKey: object_key,
				width: thumbnail.width,
				height: thumbnail.height,
				bytes: thumbnail.body.byteLength,
				dominantColor: thumbnail.dominantColor,
			})
			await enqueueJob(transaction, userId, new_id, "describe")
		})
		item_id = new_id
	} else if (!item_id) {
		const saved = await saveLink(services, userId, { url: input.url, folderId: input.folderId })
		item_id = saved.itemId
		if (saved.status === "already_saved") {
			return { item: await mcpItemFor(services, userId, item_id), alreadySaved: true }
		}
		await db.update(item).set({ savedVia: "mcp" }).where(eq(item.id, item_id))
	} else {
		return { item: await mcpItemFor(services, userId, item_id), alreadySaved: true }
	}

	if (input.tagIds && input.tagIds.length > 0) {
		await db
			.insert(itemTag)
			.values(
				input.tagIds.map((tag_id) => ({
					userId,
					itemId: item_id!,
					tagId: tag_id,
					source: "import" as const,
				})),
			)
			.onConflictDoNothing()
	}
	return { item: await mcpItemFor(services, userId, item_id), alreadySaved: false }
}

async function mcpItemFor(services: ItemServices, userId: string, item_id: string) {
	const folders = await listFolders(services.db, userId)
	const found = (await itemsForMcp(services, userId, folders, [item_id])).get(item_id)
	if (!found) throw new NotFoundError("Item")
	return found
}
