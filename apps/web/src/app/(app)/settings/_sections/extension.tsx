import { ResolveErrorButton } from "@/components/library/resolve-error-button"
import { Badge } from "@/components/ui/badge"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { getExtensionErrors } from "@/lib/data/library.data"
import { env } from "@/lib/env"

import { CardCount, CardEmpty } from "./parts"

const date_format = new Intl.DateTimeFormat("en", { dateStyle: "medium", timeStyle: "short" })

export async function ExtensionSettings() {
	const errors = await getExtensionErrors()
	const open_count = errors.filter((error) => !error.resolvedAt).length
	return (
		<div className="flex flex-col gap-4">
			<Card>
				<CardHeader>
					<CardTitle>Install the extension</CardTitle>
					<CardDescription>Load it unpacked from this repository.</CardDescription>
				</CardHeader>
				<CardContent className="flex flex-col gap-4">
					<ol className="flex list-decimal flex-col gap-2 pl-5 marker:text-muted-foreground">
						<li>
							Build it with <code className="font-mono text-xs">bun run build:extension</code>.
						</li>
						<li>
							In Chrome or Edge, open the extensions page, turn on Developer mode, choose Load
							unpacked and pick <code className="font-mono text-xs">apps/extension/dist</code>.
						</li>
						<li>Stay signed in to Hyve in the same browser profile.</li>
					</ol>
					<p className="border-t pt-4 text-muted-foreground">
						{env.EXTENSION_ID ? (
							<>
								Hyve accepts saves from extension{" "}
								<code className="font-mono text-xs break-all">{env.EXTENSION_ID}</code>.
							</>
						) : (
							<>
								<code className="font-mono text-xs">EXTENSION_ID</code> is not set, so Hyve refuses
								saves from the extension.
							</>
						)}
					</p>
				</CardContent>
			</Card>

			<Card>
				<CardHeader>
					<CardTitle className="flex items-baseline gap-2">
						Problems reading posts
						<CardCount>{open_count} open</CardCount>
					</CardTitle>
					<CardDescription>
						When a site changes its markup, the extension can stop finding posts. Each kind of
						failure is listed once, with how often it happened.
					</CardDescription>
				</CardHeader>
				{errors.length === 0 ? (
					<CardEmpty>
						No problems so far. Failed saves on X, Instagram or TikTok show up here.
					</CardEmpty>
				) : (
					<CardContent>
						<ul className="flex flex-col divide-y">
							{errors.map((error) => (
								<li
									key={error.id}
									className="flex flex-col gap-1.5 py-3 first:pt-0 last:pb-0 data-[resolved]:opacity-60"
									data-resolved={error.resolvedAt ? "" : undefined}
								>
									<div className="flex flex-wrap items-center gap-2">
										<span className="font-mono text-sm">{error.host}</span>
										<Badge variant="secondary">{error.errorCode.replaceAll("_", " ")}</Badge>
										<span className="font-mono text-xs text-muted-foreground tabular-nums">
											{error.count}× · last {date_format.format(error.lastSeen)}
										</span>
									</div>
									<p className="break-all text-muted-foreground">
										{error.message || "No message"}
										{error.selector && (
											<>
												{" "}
												· <code className="font-mono text-xs">{error.selector}</code>
											</>
										)}
									</p>
									<div className="flex items-center justify-between gap-2">
										<a
											href={error.pageUrl}
											target="_blank"
											rel="noreferrer noopener"
											className="truncate text-xs text-muted-foreground underline-offset-4 hover:underline"
										>
											{error.pageUrl}
										</a>
										{error.resolvedAt ? (
											<span className="text-xs text-muted-foreground">Fixed</span>
										) : (
											<ResolveErrorButton errorId={error.id} />
										)}
									</div>
								</li>
							))}
						</ul>
					</CardContent>
				)}
			</Card>
		</div>
	)
}
