import { headers } from "next/headers"
import { redirect } from "next/navigation"
import { Suspense } from "react"

import { auth } from "@/lib/auth"

import { SignOutButton } from "./sign-out-button"

export default function HomePage() {
	return (
		<main className="mx-auto flex min-h-dvh max-w-sm flex-col justify-center gap-4 p-6">
			<h1 className="text-2xl font-semibold">Hyve</h1>
			<Suspense fallback={<p>Loading…</p>}>
				<SignedInUser />
			</Suspense>
		</main>
	)
}

async function SignedInUser() {
	const session = await auth.api.getSession({ headers: await headers() })
	if (!session) redirect("/sign-in")
	return (
		<>
			<p>Signed in as {session.user.email}</p>
			<SignOutButton />
		</>
	)
}
