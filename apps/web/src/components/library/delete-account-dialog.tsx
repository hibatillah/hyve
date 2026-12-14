"use client"

import { useState } from "react"

import {
	AlertDialog,
	AlertDialogCancel,
	AlertDialogContent,
	AlertDialogDescription,
	AlertDialogFooter,
	AlertDialogHeader,
	AlertDialogTitle,
	AlertDialogTrigger,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import { Field, FieldError, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import { deleteAccountAction } from "@/lib/actions/account.actions"

/** Typing the email back is the confirmation; the button stays off until it matches. */
export function DeleteAccountDialog({ email }: { email: string }) {
	const [typed, setTyped] = useState("")
	const [error, setError] = useState<string | null>(null)
	const [pending, setPending] = useState(false)
	const matches = typed.trim().toLowerCase() === email.toLowerCase()

	async function remove() {
		setPending(true)
		const result = await deleteAccountAction({ email: typed })
		if ("error" in result) {
			setPending(false)
			return setError(result.error)
		}
		// The session was deleted with the account; a full load lands on the sign-in page.
		window.location.assign("/sign-in")
	}

	return (
		<AlertDialog>
			<AlertDialogTrigger render={<Button variant="destructive" />}>
				Delete account…
			</AlertDialogTrigger>
			<AlertDialogContent>
				<AlertDialogHeader>
					<AlertDialogTitle>Delete your Hyve account?</AlertDialogTitle>
					<AlertDialogDescription>
						Everything you saved and every thumbnail is deleted for good.
					</AlertDialogDescription>
				</AlertDialogHeader>
				<Field data-invalid={error ? true : undefined}>
					<FieldLabel htmlFor="confirm-email">Type {email} to confirm</FieldLabel>
					<Input
						id="confirm-email"
						autoComplete="off"
						value={typed}
						onChange={(event) => setTyped(event.target.value)}
					/>
					<FieldError>{error}</FieldError>
				</Field>
				<AlertDialogFooter>
					<AlertDialogCancel>Cancel</AlertDialogCancel>
					<Button variant="destructive" disabled={!matches || pending} onClick={remove}>
						{pending ? "Deleting…" : "Delete account"}
					</Button>
				</AlertDialogFooter>
			</AlertDialogContent>
		</AlertDialog>
	)
}
