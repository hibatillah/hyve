import { instagramImportChunk } from "@hyve/contracts"

import { apiError, apiJson, apiUser } from "@/lib/api"
import { db } from "@/lib/db"
import { NotFoundError } from "@/lib/services/folders"
import { importInstagramChunk } from "@/lib/services/import"

/** One chunk (about 200 posts) of the Instagram export, parsed in the browser. */
export async function POST(request: Request) {
	const user = await apiUser(request, { changes: true })
	if ("response" in user) return user.response
	const parsed = instagramImportChunk.safeParse(await request.json().catch(() => null))
	if (!parsed.success)
		return apiError(400, "invalid_input", parsed.error.issues[0]?.message ?? "Invalid chunk")
	try {
		return apiJson(await importInstagramChunk(db, user.userId, parsed.data))
	} catch (error) {
		if (error instanceof NotFoundError) return apiError(404, "not_found", error.message)
		throw error
	}
}
