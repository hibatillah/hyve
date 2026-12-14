import { z } from "zod"

import { postKinds } from "./extension"

const id = z.string().min(1).max(64)

/** Input and output of each Hyve MCP tool, shared by the server, its tests and any client. */
export const searchItemsInput = z.object({
	query: z.string().trim().min(1).max(500).describe("What to look for, in plain words or tags"),
	folder: z
		.string()
		.max(200)
		.optional()
		.describe('A folder id, or a path such as "K-pop" or "K-pop/TWICE"'),
	includeSubfolders: z
		.boolean()
		.default(true)
		.describe("With a parent folder, also search its subfolders"),
	tags: z
		.array(z.string().max(40))
		.max(10)
		.optional()
		.describe("Tag names every result must carry"),
	kind: z.enum(["image", "video", "link"]).optional(),
	limit: z.number().int().min(1).max(50).default(20),
	cursor: z.string().max(40).optional().describe("nextCursor from the previous page"),
})
export type SearchItemsInput = z.input<typeof searchItemsInput>

export const mcpItem = z.object({
	id,
	title: z.string().nullable(),
	url: z.string(),
	folder: z.string().nullable().describe('The folder path, such as "K-pop/TWICE"; null for Inbox'),
	tags: z.array(z.string()),
	summary: z.string().nullable(),
	thumbnailUrl: z.string().nullable(),
	matchedBy: z.enum(["tag", "vector", "keyword"]).optional(),
})
export type McpItem = z.infer<typeof mcpItem>

export const searchItemsOutput = z.object({
	items: z.array(mcpItem),
	nextCursor: z.string().nullable(),
})

export const getItemInput = z.object({ id })
export const getItemOutput = mcpItem.extend({
	kind: z.enum(["image", "video", "link"]),
	note: z.string().nullable(),
	attributes: z.record(z.string(), z.string()),
	sourcePost: z
		.object({
			platform: z.string(),
			authorHandle: z.string().nullable(),
			caption: z.string().nullable(),
			postKind: z.enum(postKinds),
		})
		.nullable(),
	savedAt: z.string(),
})

export const listFoldersOutput = z.object({
	folders: z.array(
		z.object({
			id,
			name: z.string(),
			parentId: id.nullable(),
			path: z.string(),
			description: z.string().nullable(),
			itemCount: z.number().describe("Items in this folder itself"),
			totalItemCount: z.number().describe("Items in this folder and its subfolders"),
		}),
	),
})

export const listTagsInput = z.object({
	folder: z.string().max(200).optional().describe("A folder id or path; all tags when missing"),
})
export const listTagsOutput = z.object({
	tags: z.array(z.object({ id, name: z.string(), itemCount: z.number() })),
})

export const saveItemInput = z.object({
	url: z.url({ protocol: /^https?$/ }),
	folderId: id.nullish().describe("A folder id from list_folders; Inbox when missing"),
	tagIds: z.array(id).max(20).optional().describe("Tag ids from list_tags"),
	thumbnail: z
		.string()
		.max(700_000)
		.optional()
		.describe("A small base64 image (WebP or JPEG, under 500 KB) of the post"),
})
export const saveItemOutput = z.object({
	item: mcpItem,
	alreadySaved: z.boolean(),
})
