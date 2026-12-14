import "server-only"

import type { ApiError } from "@hyve/contracts"

import { isAllowedOrigin } from "@/lib/api-origin"
import { env } from "@/lib/env"
import { getUserId } from "@/lib/session"

export function apiError(status: number, code: string, message: string): Response {
	return Response.json({ code, message } satisfies ApiError, { status })
}

const no_store = { "cache-control": "private, no-store" }

export function apiJson(body: unknown, status = 200): Response {
	return Response.json(body, { status, headers: no_store })
}

/** The signed-in user for an API route, or the error response to send instead. */
export async function apiUser(
	request: Request,
	{ changes }: { changes: boolean },
): Promise<{ userId: string } | { response: Response }> {
	if (
		changes &&
		!isAllowedOrigin(request.headers.get("origin"), {
			appUrl: env.BETTER_AUTH_URL,
			extensionId: env.EXTENSION_ID,
		})
	) {
		return { response: apiError(403, "forbidden_origin", "This origin may not change Hyve data") }
	}
	const user_id = await getUserId()
	if (!user_id) return { response: apiError(401, "unauthorized", "Sign in to Hyve first") }
	return { userId: user_id }
}
