import { extensionErrorInput } from "@hyve/contracts"

import { apiError, apiUser } from "@/lib/api"
import { db } from "@/lib/db"
import { expireLibrary } from "@/lib/describe-trigger"
import { reportExtensionError } from "@/lib/services/extension"

/** The extension reports a site reader or save failure here; Settings › Extension lists them. */
export async function POST(request: Request) {
	const user = await apiUser(request, { changes: true })
	if ("response" in user) return user.response
	const parsed = extensionErrorInput.safeParse(await request.json().catch(() => null))
	if (!parsed.success) return apiError(400, "invalid_input", "Invalid error report")
	await reportExtensionError(db, user.userId, parsed.data, request.headers.get("user-agent"))
	expireLibrary(user.userId)
	return new Response(null, { status: 204 })
}
