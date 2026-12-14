import { cimd } from "@better-auth/cimd"
import { fetchClientMetadataResource } from "@better-auth/cimd/node"
import { drizzleAdapter } from "@better-auth/drizzle-adapter"
import { mcp } from "@better-auth/mcp"
import { betterAuth } from "better-auth"
import { nextCookies } from "better-auth/next-js"
import { jwt, magicLink } from "better-auth/plugins"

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

/** The MCP endpoint's resource identifier: access tokens for MCP clients are bound to it. */
export function mcpResource(baseURL: string): string {
	return `${baseURL.replace(/\/$/, "")}/api/mcp`
}

/** Builds the Better Auth instance; tests call it with a fake mail sender and a test database. */
export function createAuth({ db, mailSender, baseURL, secret, trustedOrigins = [] }: AuthOptions) {
	return betterAuth({
		baseURL,
		secret,
		trustedOrigins,
		database: drizzleAdapter(db, { provider: "pg", schema }),
		// Clients get tokens from /oauth2/token; the JWT plugin's own /token route would hand out session JWTs.
		disabledPaths: ["/token"],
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
			// Signs MCP access tokens and publishes /jwks; no session JWT header (OAuth provider mode).
			jwt({ disableSettingJwtHeader: true }),
			mcp({
				loginPage: "/sign-in",
				consentPage: "/consent",
				resource: mcpResource(baseURL),
			}),
			// MCP clients identify themselves with a Client ID Metadata Document (no dynamic registration).
			cimd({ fetchClientMetadataResource, metadataProfile: "mcp-2026-07-28" }),
			nextCookies(),
		],
	})
}
