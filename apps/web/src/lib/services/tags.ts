import { and, asc, count, desc, eq, inArray, sql } from "drizzle-orm"

import type { Database, Executor } from "@/lib/db/client"
import { folderTag, item, itemTag, tag } from "@/lib/db/schema"
import { enqueueJob } from "@/lib/services/describe"
import { NotFoundError } from "@/lib/services/folders"

export class InvalidTagError extends Error {
	constructor() {
		super("A tag needs 1 to 40 characters")
		this.name = "InvalidTagError"
	}
}

/** Tags are stored lowercase with single spaces turned into hyphens. */
export function normalizeTagName(name: string): string {
	return name.trim().toLowerCase().replace(/\s+/g, "-")
}

/** Returns the user's tags with these names, creating the missing ones. */
export async function ensureTags(executor: Executor, userId: string, names: string[]) {
	const unique_names = [...new Set(names.map(normalizeTagName))]
	if (unique_names.some((name) => name.length === 0 || name.length > 40)) {
		throw new InvalidTagError()
	}
	if (unique_names.length === 0) return []
	await executor
		.insert(tag)
		.values(unique_names.map((name) => ({ userId, name, createdBy: "user" as const })))
		.onConflictDoNothing({ target: [tag.userId, tag.name] })
	return executor
		.select({ id: tag.id, name: tag.name })
		.from(tag)
		.where(and(eq(tag.userId, userId), inArray(tag.name, unique_names)))
}

export type TagSummary = { id: string; name: string; itemCount: number }

/** Every tag with how many items carry it, most used first; optionally within one folder. */
export async function listTags(
	db: Database,
	userId: string,
	scope: { folderId?: string } = {},
): Promise<TagSummary[]> {
	const item_count = count(itemTag.itemId)
	const query = db
		.select({ id: tag.id, name: tag.name, itemCount: item_count })
		.from(tag)
		.leftJoin(itemTag, eq(itemTag.tagId, tag.id))
		.leftJoin(item, eq(item.id, itemTag.itemId))
		.where(
			scope.folderId
				? and(eq(tag.userId, userId), eq(item.folderId, scope.folderId))
				: eq(tag.userId, userId),
		)
		.groupBy(tag.id)
		.orderBy(desc(item_count), asc(tag.name))
	return query
}

export async function addTagToItem(db: Database, userId: string, itemId: string, name: string) {
	return db.transaction(async (transaction) => {
		const [found] = await ensureTags(transaction, userId, [name])
		await transaction
			.insert(itemTag)
			.values({ userId, itemId, tagId: found!.id, source: "user" })
			.onConflictDoUpdate({
				target: [itemTag.itemId, itemTag.tagId],
				set: { source: "user" },
			})
		return found!
	})
}

export async function removeTagFromItem(
	db: Database,
	userId: string,
	itemId: string,
	tagId: string,
): Promise<void> {
	await db
		.delete(itemTag)
		.where(and(eq(itemTag.userId, userId), eq(itemTag.itemId, itemId), eq(itemTag.tagId, tagId)))
}

export type ItemTagLink = {
	itemId: string
	id: string
	name: string
	source: "user" | "ai" | "import"
}

export async function tagsForItems(
	executor: Executor,
	userId: string,
	itemIds: string[],
): Promise<ItemTagLink[]> {
	if (itemIds.length === 0) return []
	return executor
		.select({ itemId: itemTag.itemId, id: tag.id, name: tag.name, source: itemTag.source })
		.from(itemTag)
		.innerJoin(tag, eq(tag.id, itemTag.tagId))
		.where(and(eq(itemTag.userId, userId), inArray(itemTag.itemId, itemIds)))
		.orderBy(asc(tag.name))
}

export class TagNameTakenError extends Error {
	constructor(
		name: string,
		readonly existingTagId: string,
	) {
		super(`A tag named “${name}” already exists. Merge into it instead.`)
		this.name = "TagNameTakenError"
	}
}

async function ownTag(executor: Executor, userId: string, tagId: string) {
	const [found] = await executor
		.select({ id: tag.id, name: tag.name })
		.from(tag)
		.where(and(eq(tag.id, tagId), eq(tag.userId, userId)))
	if (!found) throw new NotFoundError("Tag")
	return found
}

/** Renames a tag; its embedding is cleared because it described the old name. */
export async function renameTag(db: Database, userId: string, tagId: string, name: string) {
	const clean = normalizeTagName(name)
	if (clean.length === 0 || clean.length > 40) throw new InvalidTagError()
	await ownTag(db, userId, tagId)
	const [taken] = await db
		.select({ id: tag.id })
		.from(tag)
		.where(and(eq(tag.userId, userId), eq(tag.name, clean)))
	if (taken && taken.id !== tagId) throw new TagNameTakenError(clean, taken.id)
	await db
		.update(tag)
		.set({ name: clean, embedding: null })
		.where(and(eq(tag.id, tagId), eq(tag.userId, userId)))
}

/**
 * Moves every item and folder from one tag to another, then deletes the first. When an item has
 * both, the stronger source wins: a tag the owner added (user) beats import, which beats ai.
 */
export async function mergeTags(
	db: Database,
	userId: string,
	fromId: string,
	intoId: string,
): Promise<{ items: number }> {
	if (fromId === intoId) throw new InvalidTagError()
	return db.transaction(async (transaction) => {
		await ownTag(transaction, userId, fromId)
		await ownTag(transaction, userId, intoId)
		const moved = await transaction.execute<{ item_id: string }>(sql`
			insert into ${itemTag} (user_id, item_id, tag_id, source, created_at)
			select user_id, item_id, ${intoId}, source, created_at from ${itemTag}
			where tag_id = ${fromId} and user_id = ${userId}
			on conflict (item_id, tag_id) do update set source = case
				when ${itemTag.source} = 'user' or excluded.source = 'user' then 'user'::tag_source
				when ${itemTag.source} = 'import' or excluded.source = 'import' then 'import'::tag_source
				else 'ai'::tag_source end
			returning item_id`)
		await transaction.execute(sql`
			insert into ${folderTag} (user_id, folder_id, tag_id)
			select user_id, folder_id, ${intoId} from ${folderTag}
			where tag_id = ${fromId} and user_id = ${userId}
			on conflict do nothing`)
		await transaction.delete(tag).where(and(eq(tag.id, fromId), eq(tag.userId, userId)))
		return { items: moved.rows.length }
	})
}

export type TagDeleteChoice =
	| { kind: "remove" }
	| { kind: "merge"; intoId: string }
	/** Delete the tag, then queue a re-tag of every item that had it (from its folder's tags). */
	| { kind: "retag" }

/** Deletes a tag one of three ways; items are never deleted. Returns the items it touched. */
export async function deleteTag(
	db: Database,
	userId: string,
	tagId: string,
	choice: TagDeleteChoice,
): Promise<{ itemIds: string[] }> {
	if (choice.kind === "merge") {
		const affected = await itemsWithTag(db, userId, tagId)
		await mergeTags(db, userId, tagId, choice.intoId)
		return { itemIds: affected }
	}
	return db.transaction(async (transaction) => {
		await ownTag(transaction, userId, tagId)
		const affected = await itemsWithTag(transaction, userId, tagId)
		await transaction.delete(tag).where(and(eq(tag.id, tagId), eq(tag.userId, userId)))
		if (choice.kind === "retag") {
			for (const item_id of affected) await enqueueJob(transaction, userId, item_id, "retag")
		}
		return { itemIds: affected }
	})
}

async function itemsWithTag(executor: Executor, userId: string, tagId: string) {
	const rows = await executor
		.select({ itemId: itemTag.itemId })
		.from(itemTag)
		.where(and(eq(itemTag.userId, userId), eq(itemTag.tagId, tagId)))
	return rows.map((row) => row.itemId)
}
