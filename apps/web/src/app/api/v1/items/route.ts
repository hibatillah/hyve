import { extensionSaveInput, InvalidUrlError, listItemsQuery } from "@hyve/contracts"
import type { NextRequest } from "next/server"

import { apiError, apiJson, apiUser } from "@/lib/api"
import { item_services } from "@/lib/app-services"
import { isForeignKeyViolation } from "@/lib/db/errors"
import { describeAfterResponse, expireLibrary } from "@/lib/describe-trigger"
import {
	InvalidThumbnailError,
	max_thumbnail_upload_bytes,
	saveExtensionItem,
} from "@/lib/services/extension"
import { type ItemScope, listItems } from "@/lib/services/items"
import { getUserId } from "@/lib/session"

/** One page of the gallery, for infinite scroll. */
export async function GET(request: NextRequest) {
	const user_id = await getUserId()
	if (!user_id)
		return Response.json({ code: "unauthorized", message: "Sign in first" }, { status: 401 })

	const search = request.nextUrl.searchParams
	const parsed = listItemsQuery.safeParse({
		scope: search.get("scope") ?? undefined,
		folderId: search.get("folderId") ?? undefined,
		tag: search.getAll("tag"),
		cursor: search.get("cursor") ?? undefined,
		own: search.get("own") === "1",
	})
	if (!parsed.success || (parsed.data.scope === "folder" && !parsed.data.folderId)) {
		return Response.json({ code: "invalid_input", message: "Invalid query" }, { status: 400 })
	}

	const scope: ItemScope =
		parsed.data.scope === "folder"
			? { kind: "folder", folderId: parsed.data.folderId!, ownOnly: parsed.data.own }
			: { kind: parsed.data.scope }
	const page = await listItems(item_services, user_id, {
		scope,
		tagIds: parsed.data.tag,
		cursor: parsed.data.cursor,
	})
	return Response.json(page, { headers: { "cache-control": "private, no-store" } })
}

/** Saves a post read by the extension: a "metadata" JSON part and a "thumbnail" image part. */
export async function POST(request: NextRequest) {
	const user = await apiUser(request, { changes: true })
	if ("response" in user) return user.response

	const form = await request.formData().catch(() => null)
	const metadata = form?.get("metadata")
	const thumbnail = form?.get("thumbnail")
	if (typeof metadata !== "string" || !(thumbnail instanceof File)) {
		return apiError(400, "invalid_input", "Send metadata and a thumbnail")
	}
	if (thumbnail.size === 0 || thumbnail.size > max_thumbnail_upload_bytes) {
		return apiError(413, "thumbnail_too_large", "The thumbnail must be under 2 MB")
	}
	let json: unknown
	try {
		json = JSON.parse(metadata)
	} catch {
		return apiError(400, "invalid_input", "The metadata is not JSON")
	}
	const parsed = extensionSaveInput.safeParse(json)
	if (!parsed.success)
		return apiError(400, "invalid_input", parsed.error.issues[0]?.message ?? "Invalid input")

	try {
		const result = await saveExtensionItem(
			item_services,
			user.userId,
			parsed.data,
			new Uint8Array(await thumbnail.arrayBuffer()),
		)
		if (result.status !== "already_saved") describeAfterResponse(user.userId, [result.itemId])
		expireLibrary(user.userId)
		return apiJson(result, result.status === "saved" ? 201 : 200)
	} catch (error) {
		if (error instanceof InvalidUrlError) return apiError(400, "invalid_url", error.message)
		if (error instanceof InvalidThumbnailError)
			return apiError(400, "invalid_thumbnail", error.message)
		if (isForeignKeyViolation(error))
			return apiError(404, "folder_not_found", "That folder no longer exists")
		throw error
	}
}
