import { z } from "zod"

const id = z.string().min(1).max(64)
const tag_name = z.string().trim().min(1, "Enter a tag").max(40, "Use 40 characters or fewer")

export const saveLinkInput = z.object({
	url: z.url({ protocol: /^https?$/, error: "Paste a link that starts with http:// or https://" }),
	folderId: id.nullish(),
	/** Save a social post without a preview instead of asking for the extension's read. */
	withoutPreview: z.boolean().optional(),
})
export type SaveLinkInput = z.infer<typeof saveLinkInput>

export const folderInput = z.object({
	name: z.string().trim().min(1, "Enter a name").max(60, "Use 60 characters or fewer"),
	description: z.string().trim().max(1000, "Use 1,000 characters or fewer").nullish(),
	startingTags: z.array(tag_name).max(30).default([]),
	/** The parent folder, for a subfolder; null or missing for a top-level folder. Two levels at most. */
	parentId: id.nullish(),
})
export type FolderInput = z.input<typeof folderInput>

export const deleteFolderInput = z.object({
	folderId: id,
	/** null moves the items to Inbox. */
	moveTo: id.nullable(),
	/** What happens to its subfolders: promoted to the top level, or deleted (their items follow moveTo). */
	subfolders: z.enum(["promote", "delete"]).default("promote"),
})

export const moveItemInput = z.object({ itemId: id, folderId: id.nullable() })

export const updateItemTextInput = z.object({
	itemId: id,
	title: z.string().max(300).nullish(),
	note: z.string().max(5000).nullish(),
})

export const itemTagInput = z.object({ itemId: id, name: tag_name })
export const removeItemTagInput = z.object({ itemId: id, tagId: id })

export const listItemsQuery = z.object({
	scope: z.enum(["all", "inbox", "folder"]).default("all"),
	folderId: id.optional(),
	tag: z.array(id).max(10).default([]),
	/** For a folder: leave out its subfolders' items ("Only this folder"). */
	own: z.boolean().default(false),
	cursor: z.string().max(200).optional(),
})
