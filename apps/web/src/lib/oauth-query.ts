import "server-only"

import { verifyOAuthQueryParams } from "@better-auth/oauth-provider"

import { auth } from "@/lib/auth"

/** Parameters Better Auth adds when it signs an authorize request; the rest are the client's own. */
const signing_parameters = ["sig", "exp", "ba_iat", "ba_pl", "ba_param"]

/**
 * The signed authorize query on a login or consent page, verified, or null. Only the signed
 * parameters are kept, so the page's own parameters never break the signature.
 */
export async function verifiedOAuthQuery(
	search: Record<string, string | string[] | undefined>,
): Promise<URLSearchParams | null> {
	const params = new URLSearchParams()
	for (const [key, value] of Object.entries(search)) {
		for (const one of Array.isArray(value) ? value : value === undefined ? [] : [value]) {
			params.append(key, one)
		}
	}
	if (!params.get("sig")) return null
	const signed = new Set(["sig", "ba_param", ...params.getAll("ba_param")])
	const query = new URLSearchParams([...params].filter(([key]) => signed.has(key)))
	// The provider's own before-hook verifies with context.secret; the installed types take that string.
	const { secret } = await auth.$context
	return (await verifyOAuthQueryParams(query.toString(), secret)) ? query : null
}

/**
 * Magic links sign in on a separate page load, which Better Auth's OAuth flow does not resume by
 * itself. Once signed in, the login page sends the browser back to the authorize endpoint with the
 * client's original parameters, and the flow continues to consent.
 */
export function authorizeUrlFor(query: URLSearchParams): string {
	const original = new URLSearchParams(query)
	for (const key of signing_parameters) original.delete(key)
	return `/api/auth/oauth2/authorize?${original.toString()}`
}
