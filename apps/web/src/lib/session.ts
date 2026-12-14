import "server-only"

import { headers } from "next/headers"
import { redirect } from "next/navigation"
import { cache } from "react"

import { auth } from "@/lib/auth"

/** The signed-in user's id for this request, or null. */
export const getUserId = cache(async (): Promise<string | null> => {
	const session = await auth.api.getSession({ headers: await headers() })
	return session?.user.id ?? null
})

/** For pages: sends a signed-out visitor to the sign-in page. */
export async function requireUserId(): Promise<string> {
	const user_id = await getUserId()
	if (!user_id) redirect("/sign-in")
	return user_id
}

export const getSessionUser = cache(async () => {
	const session = await auth.api.getSession({ headers: await headers() })
	return session?.user ?? null
})
