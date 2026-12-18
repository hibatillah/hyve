import "server-only"

import { cacheLife } from "next/cache"
import { headers } from "next/headers"
import { redirect } from "next/navigation"
import { cache } from "react"

import { auth } from "@/lib/auth"

/**
 * The signed-in user's id for this request, or null. Server Actions and routes use this one: it
 * reads the session every time.
 */
export const getUserId = cache(async (): Promise<string | null> => {
	const session = await auth.api.getSession({ headers: await headers() })
	return session?.user.id ?? null
})

/**
 * The session as pages see it. A private cache runs on the server for every request, but lets
 * the browser keep the rendered page for 5 minutes, so back and forward navigations are instant.
 */
async function pageSession(): Promise<{ id: string; name: string; email: string } | null> {
	"use cache: private"
	cacheLife({ stale: 300 })
	const session = await auth.api.getSession({ headers: await headers() })
	if (!session) return null
	return { id: session.user.id, name: session.user.name, email: session.user.email }
}

/** For pages: sends a signed-out visitor to the sign-in page. */
export async function requireUserId(): Promise<string> {
	const user = await pageSession()
	if (!user) redirect("/sign-in")
	return user.id
}

/** For pages: the signed-in user's name and email. */
export async function getSessionUser(): Promise<{ name: string; email: string } | null> {
	const user = await pageSession()
	return user ? { name: user.name, email: user.email } : null
}
