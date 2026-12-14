"use client"

import { useState } from "react"

import { Button } from "@/components/ui/button"
import { FieldError } from "@/components/ui/field"
import { authClient } from "@/lib/auth-client"

/** The OAuth client plugin sends the signed query and follows the redirect back to the app. */
export function ConsentButtons() {
	const [pending, setPending] = useState<"allow" | "deny" | null>(null)
	const [error, setError] = useState<string | null>(null)

	async function decide(accept: boolean) {
		setPending(accept ? "allow" : "deny")
		const result = await authClient.oauth2.consent({ accept })
		if (result.error) {
			setPending(null)
			setError(result.error.message ?? "That didn’t work. Start again from your MCP client.")
		}
	}

	return (
		<div className="flex flex-col gap-2">
			<div className="flex justify-end gap-2">
				<Button variant="outline" disabled={pending !== null} onClick={() => decide(false)}>
					{pending === "deny" ? "Denying…" : "Deny"}
				</Button>
				<Button disabled={pending !== null} onClick={() => decide(true)}>
					{pending === "allow" ? "Allowing…" : "Allow"}
				</Button>
			</div>
			{error && <FieldError>{error}</FieldError>}
		</div>
	)
}
