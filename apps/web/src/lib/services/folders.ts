import { and, asc, count, countDistinct, eq, inArray, isNull, or, sql } from "drizzle-orm"

import type { Database, Executor } from "@/lib/db/client"
import { folder, folderTag, importMapping, item, itemTag, tag } from "@/lib/db/schema"
import { ensureTags } from "@/lib/services/tags"

export class FolderNameTakenError extends Error {
	constructor(name: string, under: string | null) {
		super(
			under
				? `“${under}” already has a subfolder named “${name}”`
				: `A folder named “${name}” already exists`,
		)
		this.name = "FolderNameTakenError"
	}
}

export class NotFoundError extends Error {
	constructor(what: string) {
		super(`${what} not found`)
		this.name = "NotFoundError"
	}
}

/** Folders go two levels deep at most: a subfolder cannot hold subfolders. */
export class FolderDepthError extends Error {
	constructor(message: string) {
		super(message)
		this.name = "FolderDepthError"
	}
}

export type FolderInput = {
	name: string
	description?: string | null
	startingTags?: string[]
	/** undefined leaves the parent as it is; null makes it a top-level folder. */
	parentId?: string | null
}

export type FolderSummary = {
	id: string
	name: string
	description: string | null
	parentId: string | null
	/** "K-pop/TWICE" for a subfolder, the name for a top-level folder. */
	path: string
	/** Items in this folder itself. */
	itemCount: number
	/** Items in this folder and its subfolders. */
	totalItemCount: number
	tagCount: number
	subfolderCount: number
}

export const path_separator = "/"

/** Folders in tree order: each top-level folder, then its subfolders, siblings by position and name. */
export async function listFolders(db: Database, userId: string): Promise<FolderSummary[]> {
	const item_counts = db
		.select({ folderId: item.folderId, itemCount: count().as("item_count") })
		.from(item)
		.where(eq(item.userId, userId))
		.groupBy(item.folderId)
		.as("item_counts")
	const tag_counts = db
		.select({
			folderId: item.folderId,
			tagCount: countDistinct(itemTag.tagId).as("tag_count"),
		})
		.from(item)
		.innerJoin(itemTag, eq(itemTag.itemId, item.id))
		.where(eq(item.userId, userId))
		.groupBy(item.folderId)
		.as("tag_counts")

	const rows = await db
		.select({
			id: folder.id,
			name: folder.name,
			description: folder.description,
			parentId: folder.parentId,
			itemCount: sql<number>`coalesce(${item_counts.itemCount}, 0)::int`,
			tagCount: sql<number>`coalesce(${tag_counts.tagCount}, 0)::int`,
		})
		.from(folder)
		.leftJoin(item_counts, eq(item_counts.folderId, folder.id))
		.leftJoin(tag_counts, eq(tag_counts.folderId, folder.id))
		.where(eq(folder.userId, userId))
		.orderBy(asc(folder.position), asc(sql`lower(${folder.name})`))
	return toTree(rows)
}

type FolderRow = Omit<FolderSummary, "path" | "totalItemCount" | "subfolderCount">

/** Orders rows parent-first and fills in paths and totals. Exported for the unit test. */
export function toTree(rows: FolderRow[]): FolderSummary[] {
	const top_level = rows.filter((row) => row.parentId === null)
	const children_of = (parent_id: string) => rows.filter((row) => row.parentId === parent_id)
	return top_level.flatMap((parent) => {
		const children = children_of(parent.id)
		return [
			{
				...parent,
				path: parent.name,
				subfolderCount: children.length,
				totalItemCount:
					parent.itemCount + children.reduce((total, child) => total + child.itemCount, 0),
			},
			...children.map((child) => ({
				...child,
				path: `${parent.name}${path_separator}${child.name}`,
				subfolderCount: 0,
				totalItemCount: child.itemCount,
			})),
		]
	})
}

/** Finds a folder by its path, "K-pop/TWICE" or "K-pop", ignoring case and spaces around "/". */
export function findFolderByPath<T extends { path: string }>(folders: T[], path: string): T | null {
	const wanted = path
		.split(path_separator)
		.map((part) => part.trim().toLowerCase())
		.filter(Boolean)
		.join(path_separator)
	return folders.find((found) => found.path.toLowerCase() === wanted) ?? null
}

export async function getFolder(db: Database, userId: string, folderId: string) {
	const [found] = await db
		.select()
		.from(folder)
		.where(and(eq(folder.id, folderId), eq(folder.userId, userId)))
	if (!found) return null
	const [starting_tags, parents] = await Promise.all([
		db
			.select({ id: tag.id, name: tag.name })
			.from(folderTag)
			.innerJoin(tag, eq(tag.id, folderTag.tagId))
			.where(and(eq(folderTag.folderId, folderId), eq(folderTag.userId, userId)))
			.orderBy(asc(tag.name)),
		found.parentId
			? db
					.select({ id: folder.id, name: folder.name })
					.from(folder)
					.where(and(eq(folder.id, found.parentId), eq(folder.userId, userId)))
			: Promise.resolve([]),
	])
	return { ...found, startingTags: starting_tags, parent: parents[0] ?? null }
}

/** The folder and its subfolders: the ids a folder's gallery shows unless only its own. */
export function folderAndSubfolderIds(executor: Executor, userId: string, folderId: string) {
	return executor
		.select({ id: folder.id })
		.from(folder)
		.where(
			and(eq(folder.userId, userId), or(eq(folder.id, folderId), eq(folder.parentId, folderId))),
		)
}

export async function countInbox(db: Database, userId: string): Promise<number> {
	const [row] = await db
		.select({ total: count() })
		.from(item)
		.where(and(eq(item.userId, userId), isNull(item.folderId)))
	return row?.total ?? 0
}

/** The parent a folder may sit under: one of the user's top-level folders, never itself. */
async function checkParent(
	executor: Executor,
	userId: string,
	parentId: string,
	folderId: string | null,
) {
	if (parentId === folderId) throw new FolderDepthError("A folder can’t be inside itself.")
	const [parent] = await executor
		.select({ id: folder.id, name: folder.name, parentId: folder.parentId })
		.from(folder)
		.where(and(eq(folder.id, parentId), eq(folder.userId, userId)))
	if (!parent) throw new NotFoundError("Parent folder")
	if (parent.parentId) {
		throw new FolderDepthError(`“${parent.name}” is already a subfolder, so it can’t hold folders.`)
	}
	if (folderId) {
		const [child] = await executor
			.select({ id: folder.id })
			.from(folder)
			.where(eq(folder.parentId, folderId))
			.limit(1)
		if (child) {
			throw new FolderDepthError(
				"This folder has subfolders, so it can’t go inside another folder.",
			)
		}
	}
	return parent
}

export async function createFolder(db: Database, userId: string, input: FolderInput) {
	const name = input.name.trim()
	const parent_id = input.parentId ?? null
	let parent_name: string | null = null
	try {
		return await db.transaction(async (transaction) => {
			if (parent_id) parent_name = (await checkParent(transaction, userId, parent_id, null)).name
			const [{ position } = { position: 0 }] = await transaction
				.select({ position: sql<number>`coalesce(max(${folder.position}) + 1, 0)::int` })
				.from(folder)
				.where(
					and(
						eq(folder.userId, userId),
						parent_id ? eq(folder.parentId, parent_id) : isNull(folder.parentId),
					),
				)
			const [created] = await transaction
				.insert(folder)
				.values({
					userId,
					parentId: parent_id,
					name,
					description: input.description?.trim() || null,
					position,
				})
				.returning()
			await replaceStartingTags(transaction, userId, created!.id, input.startingTags ?? [])
			return created!
		})
	} catch (error) {
		throw mapFolderError(error, name, parent_name)
	}
}

export async function updateFolder(
	db: Database,
	userId: string,
	folderId: string,
	input: FolderInput,
) {
	const name = input.name.trim()
	let parent_name: string | null = null
	try {
		return await db.transaction(async (transaction) => {
			if (input.parentId) {
				parent_name = (await checkParent(transaction, userId, input.parentId, folderId)).name
			}
			const [updated] = await transaction
				.update(folder)
				.set({
					name,
					description: input.description?.trim() || null,
					...(input.parentId === undefined ? {} : { parentId: input.parentId }),
				})
				.where(and(eq(folder.id, folderId), eq(folder.userId, userId)))
				.returning()
			if (!updated) throw new NotFoundError("Folder")
			if (input.startingTags) {
				await replaceStartingTags(transaction, userId, folderId, input.startingTags)
			}
			return updated
		})
	} catch (error) {
		throw mapFolderError(error, name, parent_name)
	}
}

/**
 * Deletes a folder in one transaction. Its items move to Inbox (moveTo null) or another folder.
 * Its subfolders are promoted to the top level, or deleted with their items following moveTo.
 * Import mappings follow the items; with Inbox as the target they are dropped.
 */
export async function deleteFolder(
	db: Database,
	userId: string,
	folderId: string,
	options: { moveTo: string | null; subfolders?: "promote" | "delete" },
): Promise<{ movedItems: number; deletedFolders: number }> {
	const move_to = options.moveTo
	const subfolder_choice = options.subfolders ?? "promote"
	return db.transaction(async (transaction) => {
		const children = await transaction
			.select({ id: folder.id, name: folder.name })
			.from(folder)
			.where(and(eq(folder.parentId, folderId), eq(folder.userId, userId)))
		const removed_ids = [
			folderId,
			...(subfolder_choice === "delete" ? children.map((child) => child.id) : []),
		]
		if (move_to && removed_ids.includes(move_to)) {
			throw new FolderDepthError("Pick a folder that isn’t being deleted for the items.")
		}

		if (subfolder_choice === "promote" && children.length > 0) {
			try {
				await transaction
					.update(folder)
					.set({ parentId: null })
					.where(and(eq(folder.parentId, folderId), eq(folder.userId, userId)))
			} catch (error) {
				throw mapFolderError(error, children.map((child) => child.name).join(", "), null)
			}
		}

		const moved = await transaction
			.update(item)
			.set({ folderId: move_to })
			.where(and(inArray(item.folderId, removed_ids), eq(item.userId, userId)))
			.returning({ id: item.id })
		if (move_to) {
			await transaction
				.update(importMapping)
				.set({ folderId: move_to })
				.where(and(inArray(importMapping.folderId, removed_ids), eq(importMapping.userId, userId)))
		}

		const removed_children = removed_ids.filter((id) => id !== folderId)
		if (removed_children.length > 0) {
			await transaction
				.delete(folder)
				.where(and(inArray(folder.id, removed_children), eq(folder.userId, userId)))
		}
		const deleted = await transaction
			.delete(folder)
			.where(and(eq(folder.id, folderId), eq(folder.userId, userId)))
			.returning({ id: folder.id })
		if (deleted.length === 0) throw new NotFoundError("Folder")
		return { movedItems: moved.length, deletedFolders: removed_ids.length }
	})
}

async function replaceStartingTags(
	transaction: Executor,
	userId: string,
	folderId: string,
	names: string[],
) {
	await transaction
		.delete(folderTag)
		.where(and(eq(folderTag.folderId, folderId), eq(folderTag.userId, userId)))
	const tags = await ensureTags(transaction, userId, names)
	if (tags.length === 0) return
	await transaction
		.insert(folderTag)
		.values(tags.map((found) => ({ userId, folderId, tagId: found.id })))
		.onConflictDoNothing()
}

function mapFolderError(error: unknown, name: string, parent_name: string | null): unknown {
	if (error instanceof FolderDepthError || error instanceof NotFoundError) return error
	const cause = ((error as { cause?: unknown }).cause ?? error) as {
		code?: string
		constraint?: string
		message?: string
	}
	if (cause.code === "23505" && cause.constraint === "folder_user_parent_name_unique") {
		return new FolderNameTakenError(name, parent_name)
	}
	if (cause.code === "23514" && cause.constraint === "folder_depth_check") {
		return new FolderDepthError(cause.message ?? "Folders go two levels deep at most.")
	}
	return error
}
