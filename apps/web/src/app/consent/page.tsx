import { headers } from "next/headers"
import { redirect } from "next/navigation"
import { Suspense } from "react"

import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Skeleton } from "@/components/ui/skeleton"
import { auth } from "@/lib/auth"
import { verifiedOAuthQuery } from "@/lib/oauth-query"

import { ConsentButtons } from "./consent-buttons"

export const metadata = { title: "Allow access" }

const scope_labels: Record<string, string> = {
	openid: "Know that it is you",
	profile: "See your name",
	email: "See your email address",
	offline_access: "Stay connected until you remove it",
}

export default function ConsentPage(props: PageProps<"/consent">) {
	return (
		<main className="flex min-h-dvh items-center justify-center p-6">
			<Card className="w-full max-w-md">
				<Suspense fallback={<Skeleton className="m-6 h-40" />}>
					<Consent {...props} />
				</Suspense>
			</Card>
		</main>
	)
}

async function Consent({ searchParams }: PageProps<"/consent">) {
	const query = await verifiedOAuthQuery(await searchParams)
	if (!query) {
		return (
			<CardHeader>
				<CardTitle>This request expired</CardTitle>
				<CardDescription>Start connecting again from your MCP client.</CardDescription>
			</CardHeader>
		)
	}
	const request_headers = await headers()
	const session = await auth.api.getSession({ headers: request_headers })
	if (!session) redirect(`/sign-in?${query.toString()}`)

	const client_id = query.get("client_id") ?? ""
	const client = await auth.api
		.getOAuthClientPublic({ query: { client_id }, headers: request_headers })
		.catch(() => null)
	const redirect_uri = query.get("redirect_uri") ?? ""
	const scopes = (query.get("scope") ?? "").split(" ").filter(Boolean)
	const where = describeUri(redirect_uri)

	return (
		<>
			<CardHeader>
				<CardTitle>Allow an app to use your Hyve library?</CardTitle>
				<CardDescription>
					{/* The name is the client's own claim, so it is shown as such, next to where it really is. */}
					{client?.client_name ? `“${client.client_name}” says it is ` : "An app "}
					at <span className="font-mono text-foreground">{describeUri(client_id)}</span>. It sends
					you back to <span className="font-mono text-foreground">{where}</span>.
				</CardDescription>
			</CardHeader>
			<CardContent className="flex flex-col gap-4">
				<div className="flex flex-col gap-1.5 text-sm">
					<p className="text-xs font-medium text-muted-foreground">It will be able to</p>
					<ul className="flex list-disc flex-col gap-1 pl-5">
						<li>Search your saved items, folders and tags</li>
						<li>Save links into your library</li>
						{scopes
							.filter((scope) => scope_labels[scope])
							.map((scope) => (
								<li key={scope}>{scope_labels[scope]}</li>
							))}
					</ul>
				</div>
				<p className="text-xs text-muted-foreground">
					You can remove its access at any time in Settings › MCP.
				</p>
				<ConsentButtons />
			</CardContent>
		</>
	)
}

/** The host of an https link, or the whole value for anything else (such as an app's own scheme). */
function describeUri(value: string): string {
	try {
		const url = new URL(value)
		return url.protocol === "https:" || url.protocol === "http:" ? url.host : value
	} catch {
		return value
	}
}
