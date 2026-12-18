import { patchItemInput } from "@hyve/contracts"

import { apiError, apiJson, apiUser } from "@/lib/api"
import { db } from "@/lib/db"
import { isForeignKeyViolation } from "@/lib/db/errors"
import { expireLibrary } from "@/lib/describe-trigger"
import { NotFoundError } from "@/lib/services/folders"
import { moveItem } from "@/lib/services/items"

/** Moves an item to a folder, or to Inbox with folderId null; used by the extension's Change. */
export async function PATCH(request: Request, context: RouteContext<"/api/v1/items/[itemId]">) {
	const user = await apiUser(request, { changes: true })
	if ("response" in user) return user.response
	const { itemId: item_id } = await context.params
	const parsed = patchItemInput.safeParse(await request.json().catch(() => null))
	if (!parsed.success) return apiError(400, "invalid_input", "Send folderId, or null for Inbox")
	try {
		await moveItem(db, user.userId, item_id, parsed.data.folderId)
		expireLibrary(user.userId)
		return apiJson({ itemId: item_id, folderId: parsed.data.folderId })
	} catch (error) {
		if (error instanceof NotFoundError)
			return apiError(404, "not_found", "That item no longer exists")
		if (isForeignKeyViolation(error))
			return apiError(404, "folder_not_found", "That folder no longer exists")
		throw error
	}
}
