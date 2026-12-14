import { asc, eq } from "drizzle-orm"

import type { Database } from "@/lib/db/client"
import {
	folder,
	folderTag,
	item,
	itemDescription,
	itemImage,
	itemTag,
	sourcePost,
	tag,
	user,
} from "@/lib/db/schema"
import { listFolders, NotFoundError } from "@/lib/services/folders"
import type { Storage } from "@/lib/storage-client"

export const export_format_version = 1

/**
 * Everything a user saved, as one JSON document: folders (with paths), tags, and every item with
 * its tags, note, description and source post. Thumbnails are links signed for 7 days, so the file
 * stays small; download them before then to keep the pictures.
 */
export async function exportLibrary(
	services: { db: Database; storage: Pick<Storage, "signThumbnailUrl"> },
	userId: string,
) {
	const { db } = services
	const [folders, tags, starting_tags, items, item_tags] = await Promise.all([
		listFolders(db, userId),
		db
			.select({ id: tag.id, name: tag.name })
			.from(tag)
			.where(eq(tag.userId, userId))
			.orderBy(asc(tag.name)),
		db
			.select({ folderId: folderTag.folderId, name: tag.name })
			.from(folderTag)
			.innerJoin(tag, eq(tag.id, folderTag.tagId))
			.where(eq(folderTag.userId, userId)),
		db
			.select({
				item,
				objectKey: itemImage.objectKey,
				summary: itemDescription.summary,
				attributes: itemDescription.attributes,
				platform: sourcePost.platform,
				authorHandle: sourcePost.authorHandle,
				caption: sourcePost.caption,
				hashtags: sourcePost.hashtags,
			})
			.from(item)
			.leftJoin(itemImage, eq(itemImage.itemId, item.id))
			.leftJoin(itemDescription, eq(itemDescription.itemId, item.id))
			.leftJoin(sourcePost, eq(sourcePost.id, item.sourcePostId))
			.where(eq(item.userId, userId))
			.orderBy(asc(item.createdAt)),
		db
			.select({ itemId: itemTag.itemId, name: tag.name, source: itemTag.source })
			.from(itemTag)
			.innerJoin(tag, eq(tag.id, itemTag.tagId))
			.where(eq(itemTag.userId, userId)),
	])
	const paths = new Map(folders.map((found) => [found.id, found.path]))
	return {
		format: "hyve-export",
		version: export_format_version,
		exportedAt: new Date().toISOString(),
		folders: folders.map((found) => ({
			id: found.id,
			path: found.path,
			parentId: found.parentId,
			description: found.description,
			startingTags: starting_tags.filter((row) => row.folderId === found.id).map((row) => row.name),
		})),
		tags: tags.map((row) => row.name),
		items: await Promise.all(
			items.map(async (row) => ({
				id: row.item.id,
				url: row.item.url,
				title: row.item.title,
				note: row.item.note,
				excerpt: row.item.excerpt,
				kind: row.item.kind,
				folder: row.item.folderId ? (paths.get(row.item.folderId) ?? null) : null,
				tags: item_tags
					.filter((tagged) => tagged.itemId === row.item.id)
					.map((tagged) => ({ name: tagged.name, source: tagged.source })),
				description: row.summary ? { summary: row.summary, attributes: row.attributes } : null,
				sourcePost: row.platform
					? {
							platform: row.platform,
							authorHandle: row.authorHandle,
							caption: row.caption,
							hashtags: row.hashtags,
						}
					: null,
				thumbnailUrl: row.objectKey ? await services.storage.signThumbnailUrl(row.objectKey) : null,
				savedAt: (row.item.savedAt ?? row.item.createdAt).toISOString(),
			})),
		),
	}
}

/**
 * Deletes an account for good: every thumbnail under u/{userId}/ first, then the user row, which
 * cascades to sessions, folders, items, tags, jobs, imports and MCP consents and tokens.
 * Storage goes first so a failure leaves the account in place to try again, not orphaned files.
 */
export async function deleteAccount(
	services: { db: Database; storage: Pick<Storage, "deletePrefix"> },
	userId: string,
	confirmEmail: string,
): Promise<{ deletedObjects: number }> {
	const [found] = await services.db
		.select({ email: user.email })
		.from(user)
		.where(eq(user.id, userId))
	if (!found) throw new NotFoundError("Account")
	if (found.email.trim().toLowerCase() !== confirmEmail.trim().toLowerCase()) {
		throw new ConfirmationMismatchError()
	}
	const deleted_objects = await services.storage.deletePrefix(`u/${userId}/`)
	await services.db.delete(user).where(eq(user.id, userId))
	return { deletedObjects: deleted_objects }
}

export class ConfirmationMismatchError extends Error {
	constructor() {
		super("Type your account’s email address to confirm")
		this.name = "ConfirmationMismatchError"
	}
}

/** What the account holds, for the delete dialog. */
export async function accountCounts(db: Database, userId: string) {
	const [items, folders] = await Promise.all([
		db.$count(item, eq(item.userId, userId)),
		db.$count(folder, eq(folder.userId, userId)),
	])
	return { items, folders }
}
