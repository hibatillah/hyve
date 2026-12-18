import {
	getItemInput,
	getItemOutput,
	InvalidUrlError,
	listFoldersOutput,
	listTagsInput,
	listTagsOutput,
	saveItemInput,
	saveItemOutput,
	searchItemsInput,
	searchItemsOutput,
} from "@hyve/contracts"
import { McpServer } from "@modelcontextprotocol/server"

import { isForeignKeyViolation } from "@/lib/db/errors"
import { BlockedAddressError } from "@/lib/public-fetch"
import { listFolders, NotFoundError } from "@/lib/services/folders"
import type { ItemServices } from "@/lib/services/items"
import {
	getItemForMcp,
	InvalidSearchError,
	resolveFolderIds,
	saveItemFromMcp,
	searchItems,
	type SearchServices,
} from "@/lib/services/search"
import { listTags } from "@/lib/services/tags"

export type McpDependencies = {
	items: ItemServices
	search: SearchServices
	/** Called after a tool changed the user's library, so cached pages read it fresh. */
	onLibraryChange?: (user_id: string) => void
}

/** A tool answer: the JSON as text for any client, plus structuredContent for clients that read it. */
function answer<T extends Record<string, unknown>>(value: T) {
	return {
		content: [{ type: "text" as const, text: JSON.stringify(value) }],
		structuredContent: value,
	}
}

function toolError(code: string, message: string) {
	return {
		content: [{ type: "text" as const, text: JSON.stringify({ code, message }) }],
		isError: true,
	}
}

async function guarded<T>(run: () => Promise<T>) {
	try {
		return await run()
	} catch (error) {
		if (error instanceof NotFoundError) return toolError("not_found", error.message)
		if (error instanceof InvalidUrlError || error instanceof InvalidSearchError) {
			return toolError("invalid_input", error.message)
		}
		if (error instanceof BlockedAddressError) {
			return toolError("invalid_input", "Links to private network addresses can’t be saved")
		}
		if (isForeignKeyViolation(error))
			return toolError("not_found", "That folder or tag doesn’t exist")
		throw error
	}
}

/**
 * Hyve's MCP tools for one signed-in user. userId comes from the verified access token, never
 * from tool input, so a tool cannot reach another user's library.
 */
export function createHyveMcpServer(userId: string, dependencies: McpDependencies): McpServer {
	const server = new McpServer({ name: "hyve", version: "1.0.0" })

	server.registerTool(
		"search_items",
		{
			title: "Search saved references",
			description:
				'Find saved images, posts and pages in the user\'s Hyve library by meaning or tag, for example "sidebar, icon only". Returns titles, links, folders, tags, summaries and thumbnail URLs.',
			inputSchema: searchItemsInput,
			outputSchema: searchItemsOutput,
			annotations: { readOnlyHint: true },
		},
		async (input) =>
			guarded(async () =>
				answer(
					await searchItems(dependencies.search, userId, { ...input, limit: input.limit ?? 20 }),
				),
			),
	)

	server.registerTool(
		"get_item",
		{
			title: "Get one saved item",
			description:
				"Get one item from the Hyve library by id, with its description, facts, tags, folder and source post.",
			inputSchema: getItemInput,
			outputSchema: getItemOutput,
			annotations: { readOnlyHint: true },
		},
		async ({ id }) =>
			guarded(async () => answer(await getItemForMcp(dependencies.items, userId, id))),
	)

	server.registerTool(
		"list_folders",
		{
			title: "List folders",
			description:
				"List the user's Hyve folders (two levels, such as K-pop/TWICE) with descriptions and item counts.",
			outputSchema: listFoldersOutput,
			annotations: { readOnlyHint: true },
		},
		async () =>
			guarded(async () => {
				const folders = await listFolders(dependencies.items.db, userId)
				return answer({
					folders: folders.map(
						({ id, name, parentId, path, description, itemCount, totalItemCount }) => ({
							id,
							name,
							parentId,
							path,
							description,
							itemCount,
							totalItemCount,
						}),
					),
				})
			}),
	)

	server.registerTool(
		"list_tags",
		{
			title: "List tags",
			description:
				"List the user's Hyve tags with how many items carry each, for all folders or one.",
			inputSchema: listTagsInput,
			outputSchema: listTagsOutput,
			annotations: { readOnlyHint: true },
		},
		async ({ folder }) =>
			guarded(async () => {
				const folders = await listFolders(dependencies.items.db, userId)
				const [folder_id] = resolveFolderIds(folders, folder, false) ?? []
				const tags = await listTags(
					dependencies.items.db,
					userId,
					folder_id ? { folderId: folder_id } : {},
				)
				return answer({ tags: tags.map(({ id, name, itemCount }) => ({ id, name, itemCount })) })
			}),
	)

	server.registerTool(
		"save_item",
		{
			title: "Save a link",
			description:
				"Save a post or page link to the user's Hyve library, in a folder and with tags picked from list_folders and list_tags. A link already saved is returned with alreadySaved = true.",
			inputSchema: saveItemInput,
			outputSchema: saveItemOutput,
			annotations: { readOnlyHint: false, idempotentHint: true },
		},
		async (input) =>
			guarded(async () => {
				const result = await saveItemFromMcp(dependencies.items, userId, input)
				dependencies.onLibraryChange?.(userId)
				return answer(result)
			}),
	)

	return server
}
