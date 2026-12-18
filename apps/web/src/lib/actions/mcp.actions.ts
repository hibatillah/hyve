"use server"

import { and, eq } from "drizzle-orm"
import { updateTag } from "next/cache"
import { headers } from "next/headers"
import { z } from "zod"

import { auth } from "@/lib/auth"
import { libraryTag } from "@/lib/cache-tags"
import { db } from "@/lib/db"
import { oauthAccessToken, oauthConsent, oauthRefreshToken } from "@/lib/db/schema"
import { getUserId } from "@/lib/session"

import { type ActionResult, signed_out } from "./action-result"

/**
 * Removes an MCP client's access: its consent, so the next connection asks again, and its refresh
 * tokens, so it cannot renew. An access token it already holds works until it expires (minutes).
 */
export async function revokeMcpClientAction(consent_id: unknown): Promise<ActionResult<null>> {
	const user_id = await getUserId()
	if (!user_id) return signed_out
	const parsed = z.string().min(1).max(200).safeParse(consent_id)
	if (!parsed.success) return { error: "Invalid connection" }
	const [consent] = await db
		.select({ clientId: oauthConsent.clientId })
		.from(oauthConsent)
		.where(and(eq(oauthConsent.id, parsed.data), eq(oauthConsent.userId, user_id)))
	if (!consent) return { error: "That connection is already gone." }
	await auth.api.deleteOAuthConsent({ body: { id: parsed.data }, headers: await headers() })
	await db
		.delete(oauthRefreshToken)
		.where(
			and(eq(oauthRefreshToken.userId, user_id), eq(oauthRefreshToken.clientId, consent.clientId)),
		)
	await db
		.delete(oauthAccessToken)
		.where(
			and(eq(oauthAccessToken.userId, user_id), eq(oauthAccessToken.clientId, consent.clientId)),
		)
	updateTag(libraryTag(user_id))
	return { data: null }
}
