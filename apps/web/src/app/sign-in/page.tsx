import { headers } from "next/headers"
import Link from "next/link"
import { redirect } from "next/navigation"
import { Suspense } from "react"

import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { auth } from "@/lib/auth"
import { authorizeUrlFor, verifiedOAuthQuery } from "@/lib/oauth-query"

import { SignInForm } from "./sign-in-form"

export const metadata = { title: "Sign in" }

export default function SignInPage(props: PageProps<"/sign-in">) {
	return (
		<main className="relative flex min-h-dvh items-center justify-center p-6">
			<Card className="w-full max-w-sm">
				<CardHeader>
					<CardTitle>Sign in to Hyve</CardTitle>
					<CardDescription>We'll email you a link to sign in.</CardDescription>
				</CardHeader>
				<CardContent>
					<Suspense fallback={<SignInForm />}>
						<SignInContent {...props} />
					</Suspense>
				</CardContent>
			</Card>
			<p className="absolute bottom-6 text-xs text-muted-foreground">
				<Link href="/privacy" className="hover:text-foreground">
					Privacy
				</Link>{" "}
				·{" "}
				<Link href="/terms" className="hover:text-foreground">
					Terms
				</Link>
			</p>
		</main>
	)
}

/** An MCP client's sign-in: once the magic link signed the user in, resume the authorization. */
async function SignInContent({ searchParams }: PageProps<"/sign-in">) {
	const oauth_query = await verifiedOAuthQuery(await searchParams)
	if (oauth_query) {
		const session = await auth.api.getSession({ headers: await headers() })
		if (session) redirect(authorizeUrlFor(oauth_query))
	}
	return <SignInForm resumesAuthorization={oauth_query !== null} />
}
