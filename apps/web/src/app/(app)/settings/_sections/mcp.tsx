import { RevokeMcpButton } from "@/components/library/revoke-mcp-button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { getMcpSettings } from "@/lib/data/library.data"

import { CardCount, CardEmpty } from "./parts"

const date_format = new Intl.DateTimeFormat("en", { dateStyle: "medium" })

/** A CIMD client id is the URL of its metadata document; its host says where it comes from. */
function clientHost(client_id: string): string {
	try {
		return new URL(client_id).host
	} catch {
		return client_id
	}
}

export async function McpSettings() {
	const { endpoint, connections } = await getMcpSettings()
	return (
		<div className="flex flex-col gap-4">
			<Card>
				<CardHeader>
					<CardTitle>Connect a client</CardTitle>
					<CardDescription>Add this address as a remote (HTTP) MCP server.</CardDescription>
				</CardHeader>
				<CardContent className="flex flex-col gap-4">
					<code className="rounded-lg bg-muted px-3 py-2 font-mono text-xs break-all">
						{endpoint}
					</code>
					<div className="flex flex-col gap-1.5 border-t pt-4">
						<p className="text-muted-foreground">In Claude Code:</p>
						<code className="rounded-lg bg-muted px-3 py-2 font-mono text-xs break-all">
							claude mcp add --transport http hyve {endpoint}
						</code>
					</div>
				</CardContent>
			</Card>

			<Card>
				<CardHeader>
					<CardTitle className="flex items-baseline gap-2">
						Connected clients
						<CardCount>{connections.length}</CardCount>
					</CardTitle>
					<CardDescription>Clients you allowed. Revoking one makes it ask again.</CardDescription>
				</CardHeader>
				{connections.length === 0 ? (
					<CardEmpty>
						No clients yet. A client asks for your permission the first time it connects, then shows
						up here.
					</CardEmpty>
				) : (
					<CardContent>
						<ul className="flex flex-col divide-y">
							{connections.map((connection) => (
								<li
									key={connection.id}
									className="flex items-center justify-between gap-4 py-3 first:pt-0 last:pb-0"
								>
									<div className="flex min-w-0 flex-col gap-0.5">
										<span className="truncate font-medium">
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
					</CardContent>
				)}
			</Card>
		</div>
	)
}
