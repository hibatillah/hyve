import type { Metadata } from "next"

import { LibraryPage, PageHeading } from "@/components/library/library-page"
import { RevokeMcpButton } from "@/components/library/revoke-mcp-button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { getMcpSettings } from "@/lib/data/library.data"

export const metadata: Metadata = { title: "MCP" }

const date_format = new Intl.DateTimeFormat("en", { dateStyle: "medium" })

export default function McpSettingsPage() {
	return (
		<LibraryPage title={<PageHeading>MCP</PageHeading>}>
			<McpSettings />
		</LibraryPage>
	)
}

/** A CIMD client id is the URL of its metadata document; its host says where it comes from. */
function clientHost(client_id: string): string {
	try {
		return new URL(client_id).host
	} catch {
		return client_id
	}
}

async function McpSettings() {
	const { endpoint, connections } = await getMcpSettings()
	return (
		<div className="flex max-w-3xl flex-col gap-4">
			<p className="-mt-2 text-sm text-muted-foreground">
				Coding agents and other MCP clients can search your library, list folders and tags, and save
				links. Each one asks for your permission the first time.
			</p>
			<Card>
				<CardHeader>
					<CardTitle>Connect a client</CardTitle>
					<CardDescription>Add this address as a remote (HTTP) MCP server.</CardDescription>
				</CardHeader>
				<CardContent className="flex flex-col gap-3 text-sm">
					<code className="rounded-lg bg-muted px-3 py-2 font-mono text-xs break-all">
						{endpoint}
					</code>
					<p className="text-muted-foreground">
						In Claude Code, for example:{" "}
						<code className="font-mono text-xs">
							claude mcp add --transport http hyve {endpoint}
						</code>
					</p>
				</CardContent>
			</Card>

			<section aria-labelledby="mcp-connections" className="flex flex-col gap-2">
				<h2 id="mcp-connections" className="text-base font-semibold">
					Connected clients
				</h2>
				{connections.length === 0 ? (
					<p className="rounded-lg border border-dashed p-8 text-center text-sm text-muted-foreground">
						No clients yet.
					</p>
				) : (
					<ul className="flex flex-col gap-2">
						{connections.map((connection) => (
							<li
								key={connection.id}
								className="flex items-center justify-between gap-4 rounded-lg bg-surface p-3 ring-1 ring-foreground/6"
							>
								<div className="flex min-w-0 flex-col gap-0.5">
									<span className="truncate text-sm font-medium">
										{connection.clientName ?? clientHost(connection.clientId)}
									</span>
									<span className="text-xs text-muted-foreground">
										{clientHost(connection.clientId)} · allowed{" "}
										{date_format.format(connection.createdAt)}
									</span>
								</div>
								<RevokeMcpButton consentId={connection.id} />
							</li>
						))}
					</ul>
				)}
			</section>
		</div>
	)
}
