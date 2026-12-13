import { drizzleAdapter } from "@better-auth/drizzle-adapter"
import { betterAuth } from "better-auth"
import { nextCookies } from "better-auth/next-js"
import { magicLink } from "better-auth/plugins"

import type { Database } from "@/lib/db/client"
import * as schema from "@/lib/db/schema"
import type { MailSender } from "@/lib/mail-types"

export type AuthOptions = {
	db: Database
	mailSender: MailSender
	baseURL: string
	secret: string
	trustedOrigins?: string[]
}

/** Builds the Better Auth instance; tests call it with a fake mail sender and a test database. */
export function createAuth({ db, mailSender, baseURL, secret, trustedOrigins = [] }: AuthOptions) {
	return betterAuth({
		baseURL,
		secret,
		trustedOrigins,
		database: drizzleAdapter(db, { provider: "pg", schema }),
		plugins: [
			magicLink({
				// Relatives are invited by email (bun run db:invite); nobody signs up alone.
				disableSignUp: true,
				sendMagicLink: async ({ email, url }, context) => {
					// Skip unknown emails so the form cannot mail arbitrary addresses; the response is the same.
					const existing = await context?.context.internalAdapter.findUserByEmail(email)
					if (!existing) return
					await mailSender.sendMagicLink({ email, url })
				},
			}),
			nextCookies(),
		],
	})
}
