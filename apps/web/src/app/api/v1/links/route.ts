import { InvalidUrlError, saveLinkInput } from "@hyve/contracts"

import { apiError, apiJson, apiUser } from "@/lib/api"
import { item_services } from "@/lib/app-services"
import { isForeignKeyViolation } from "@/lib/db/errors"
import { describeAfterResponse, expireLibrary } from "@/lib/describe-trigger"
import { saveLink } from "@/lib/services/items"

/** Saves a plain web page from the extension; the server reads its preview like a pasted link. */
export async function POST(request: Request) {
	const user = await apiUser(request, { changes: true })
	if ("response" in user) return user.response
	const parsed = saveLinkInput.safeParse(await request.json().catch(() => null))
	if (!parsed.success)
		return apiError(400, "invalid_input", parsed.error.issues[0]?.message ?? "Invalid link")
	try {
		const result = await saveLink(item_services, user.userId, parsed.data)
		if (result.status === "saved") describeAfterResponse(user.userId, [result.itemId])
		expireLibrary(user.userId)
		return apiJson(result, result.status === "saved" ? 201 : 200)
	} catch (error) {
		if (error instanceof InvalidUrlError) return apiError(400, "invalid_url", error.message)
		if (isForeignKeyViolation(error))
			return apiError(404, "folder_not_found", "That folder no longer exists")
		throw error
	}
}
