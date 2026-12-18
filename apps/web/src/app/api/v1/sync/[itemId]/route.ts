import { syncFailureInput } from "@hyve/contracts"

import { apiError, apiJson, apiUser } from "@/lib/api"
import { item_services } from "@/lib/app-services"
import { describeAfterResponse, expireLibrary } from "@/lib/describe-trigger"
import { max_thumbnail_upload_bytes } from "@/lib/services/extension"
import { NotFoundError } from "@/lib/services/folders"
import { completeSync, failSync } from "@/lib/services/import"

/** The extension's result for one post: a multipart "thumbnail", or JSON { error }. */
export async function POST(request: Request, context: RouteContext<"/api/v1/sync/[itemId]">) {
	const user = await apiUser(request, { changes: true })
	if ("response" in user) return user.response
	const { itemId: item_id } = await context.params
	try {
		if ((request.headers.get("content-type") ?? "").includes("multipart/form-data")) {
			const thumbnail = (await request.formData().catch(() => null))?.get("thumbnail")
			if (!(thumbnail instanceof File) || thumbnail.size === 0) {
				return apiError(400, "invalid_input", "Send a thumbnail")
			}
			if (thumbnail.size > max_thumbnail_upload_bytes) {
				return apiError(413, "thumbnail_too_large", "The thumbnail must be under 2 MB")
			}
			const result = await completeSync(
				item_services,
				user.userId,
				item_id,
				new Uint8Array(await thumbnail.arrayBuffer()),
			).catch((error: unknown) => {
				if (error instanceof NotFoundError) throw error
				return null
			})
			if (!result)
				return apiError(400, "invalid_thumbnail", "The thumbnail is not an image Hyve can read")
			describeAfterResponse(user.userId, [item_id])
			expireLibrary(user.userId)
			return apiJson(result)
		}
		const parsed = syncFailureInput.safeParse(await request.json().catch(() => null))
		if (!parsed.success) return apiError(400, "invalid_input", "Send a thumbnail or { error }")
		const failed = await failSync(
			item_services.db,
			user.userId,
			item_id,
			parsed.data.error,
			new Date(),
		)
		expireLibrary(user.userId)
		return apiJson({
			syncStatus: failed.syncStatus,
			syncAfter: failed.syncAfter?.toISOString() ?? null,
		})
	} catch (error) {
		if (error instanceof NotFoundError) return apiError(404, "not_found", error.message)
		throw error
	}
}
