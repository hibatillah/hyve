"use client"

import { useState } from "react"

import { Button } from "@/components/ui/button"
import { Field, FieldDescription, FieldError, FieldGroup, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { authClient } from "@/lib/auth-client"

type FormState =
	{ kind: "idle" } | { kind: "sending" } | { kind: "sent" } | { kind: "error"; message: string }

/** With resumesAuthorization, the emailed link comes back here to finish an MCP client's sign-in. */
export function SignInForm({ resumesAuthorization = false }: { resumesAuthorization?: boolean }) {
	const [state, setState] = useState<FormState>({ kind: "idle" })

	async function handleSubmit(event: React.FormEvent<HTMLFormElement>) {
		event.preventDefault()
		const email = String(new FormData(event.currentTarget).get("email") ?? "")
		setState({ kind: "sending" })
		const callback_url = resumesAuthorization
			? `${window.location.pathname}${window.location.search}`
			: "/"
		const { error } = await authClient.signIn.magicLink({ email, callbackURL: callback_url })
		setState(
			error
				? { kind: "error", message: error.message ?? "Could not send the link" }
				: { kind: "sent" },
		)
	}

	if (state.kind === "sent") {
		return (
			<FieldDescription>
				Check your email for a sign-in link. It works once and expires in 5 minutes.
			</FieldDescription>
		)
	}

	return (
		<form onSubmit={handleSubmit}>
			<FieldGroup>
				<Field data-invalid={state.kind === "error" || undefined}>
					<FieldLabel htmlFor="email">Email</FieldLabel>
					<Input
						id="email"
						name="email"
						type="email"
						required
						autoComplete="email"
						aria-invalid={state.kind === "error" || undefined}
					/>
					{state.kind === "error" && <FieldError>{state.message}</FieldError>}
				</Field>
				<Button type="submit" disabled={state.kind === "sending"}>
					{state.kind === "sending" ? "Sending…" : "Send sign-in link"}
				</Button>
			</FieldGroup>
		</form>
	)
}
