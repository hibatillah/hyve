import type { createAuth } from "@/lib/auth-config"

type Auth = ReturnType<typeof createAuth>

/** Creates an account for an email so it can sign in while sign-up stays closed. */
export async function inviteUser(auth: Auth, email: string, name: string) {
	const context = await auth.$context
	const normalized_email = email.trim().toLowerCase()
	const existing = await context.internalAdapter.findUserByEmail(normalized_email)
	if (existing) return { user: existing.user, created: false }
	const user = await context.internalAdapter.createUser(
		{
			email: normalized_email,
			name,
			emailVerified: false,
		},
		{ method: "invite" },
	)
	return { user, created: true }
}
