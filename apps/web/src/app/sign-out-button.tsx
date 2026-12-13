"use client"

import { useRouter } from "next/navigation"

import { authClient } from "@/lib/auth-client"

export function SignOutButton() {
	const router = useRouter()
	return (
		<button
			type="button"
			className="self-start rounded-md border px-3 py-2"
			onClick={async () => {
				await authClient.signOut()
				router.push("/sign-in")
			}}
		>
			Sign out
		</button>
	)
}
