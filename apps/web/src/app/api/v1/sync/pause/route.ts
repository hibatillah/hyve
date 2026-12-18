import { syncPauseInput } from "@hyve/contracts"

import { apiError, apiJson, apiUser } from "@/lib/api"
import { db } from "@/lib/db"
import { expireLibrary } from "@/lib/describe-trigger"
import { pauseSync } from "@/lib/services/import"

/** Instagram refused the extension: the queue waits, longer after each refusal in a row. */
export async function POST(request: Request) {
	const user = await apiUser(request, { changes: true })
	if ("response" in user) return user.response
	const parsed = syncPauseInput.safeParse(await request.json().catch(() => null))
	if (!parsed.success) return apiError(400, "invalid_input", "Send a reason")
	const paused_until = await pauseSync(db, user.userId, parsed.data, new Date())
	expireLibrary(user.userId)
	return apiJson({ pausedUntil: paused_until.toISOString() })
}
