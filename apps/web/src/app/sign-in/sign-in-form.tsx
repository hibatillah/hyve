"use client"

import { useState } from "react"

import { authClient } from "@/lib/auth-client"

type FormState =
	{ kind: "idle" } | { kind: "sending" } | { kind: "sent" } | { kind: "error"; message: string }

export function SignInForm() {
	const [state, setState] = useState<FormState>({ kind: "idle" })

	async function handleSubmit(event: React.FormEvent<HTMLFormElement>) {
		event.preventDefault()
		const email = String(new FormData(event.currentTarget).get("email") ?? "")
		setState({ kind: "sending" })
		const { error } = await authClient.signIn.magicLink({ email, callbackURL: "/" })
		setState(
			error
				? { kind: "error", message: error.message ?? "Could not send the link" }
				: { kind: "sent" },
		)
	}

	if (state.kind === "sent") {
		return <p>Check your email for a sign-in link. It works once and expires in 5 minutes.</p>
	}

	return (
		<form onSubmit={handleSubmit} className="flex flex-col gap-3">
			<label htmlFor="email" className="text-sm">
				Email
			</label>
			<input
				id="email"
				name="email"
				type="email"
				required
				autoComplete="email"
				className="rounded-md border px-3 py-2"
			/>
			<button
				type="submit"
				disabled={state.kind === "sending"}
				className="rounded-md bg-black px-3 py-2 text-white disabled:opacity-50"
			>
				{state.kind === "sending" ? "Sending…" : "Send sign-in link"}
			</button>
			{state.kind === "error" && <p className="text-sm text-red-600">{state.message}</p>}
		</form>
	)
}
