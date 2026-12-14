import type { Metadata } from "next"

import { LibraryPage, PageHeading } from "@/components/library/library-page"
import { ResolveErrorButton } from "@/components/library/resolve-error-button"
import { Badge } from "@/components/ui/badge"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { getExtensionErrors } from "@/lib/data/library.data"
import { env } from "@/lib/env"

export const metadata: Metadata = { title: "Browser extension" }

const date_format = new Intl.DateTimeFormat("en", { dateStyle: "medium", timeStyle: "short" })

export default function ExtensionSettingsPage() {
	return (
		<LibraryPage title={<PageHeading>Browser extension</PageHeading>}>
			<ExtensionSettings />
		</LibraryPage>
	)
}

async function ExtensionSettings() {
	const errors = await getExtensionErrors()
	const open_count = errors.filter((error) => !error.resolvedAt).length
	return (
		<div className="flex max-w-3xl flex-col gap-4">
			<Card>
				<CardHeader>
					<CardTitle>Set up</CardTitle>
					<CardDescription>
						Save posts from X, Instagram and TikTok, or any page, from the right-click menu.
					</CardDescription>
				</CardHeader>
				<CardContent className="flex flex-col gap-3 text-sm">
					<ol className="flex list-decimal flex-col gap-1.5 pl-5">
						<li>
							Build it with <code className="font-mono text-xs">bun run build:extension</code>.
						</li>
						<li>
							In Chrome or Edge, open the extensions page, turn on Developer mode, choose Load
							unpacked and pick <code className="font-mono text-xs">apps/extension/dist</code>.
						</li>
						<li>Stay signed in to Hyve in the same browser profile.</li>
					</ol>
					<p className="text-muted-foreground">
						{env.EXTENSION_ID ? (
							<>
								Hyve accepts requests from the extension{" "}
								<code className="font-mono text-xs">{env.EXTENSION_ID}</code>.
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

			<section aria-labelledby="extension-errors" className="flex flex-col gap-2">
				<div className="flex items-baseline gap-2.5">
					<h2 id="extension-errors" className="text-base font-semibold">
						Problems reading posts
					</h2>
					<span className="font-mono text-xs text-muted-foreground tabular-nums">
						{open_count} open
					</span>
				</div>
				<p className="text-sm text-muted-foreground">
					When a site changes its page, the extension can stop finding posts. Each kind of failure
					is listed once, with how often it happened.
				</p>
				{errors.length === 0 ? (
					<p className="rounded-lg border border-dashed p-8 text-center text-sm text-muted-foreground">
						No problems reported.
					</p>
				) : (
					<ul className="flex flex-col gap-2">
						{errors.map((error) => (
							<li key={error.id}>
								<Card size="sm" className={error.resolvedAt ? "opacity-60" : undefined}>
									<CardHeader>
										<CardTitle className="flex flex-wrap items-center gap-2">
											<span className="font-mono text-sm">{error.host}</span>
											<Badge variant="secondary">{error.errorCode.replaceAll("_", " ")}</Badge>
											<span className="font-mono text-xs font-normal text-muted-foreground">
												{error.count}× · last {date_format.format(error.lastSeen)}
											</span>
										</CardTitle>
										<CardDescription className="break-all">
											{error.message || "No message"}
											{error.selector && (
												<>
													{" "}
													· <code className="font-mono text-xs">{error.selector}</code>
												</>
											)}
										</CardDescription>
									</CardHeader>
									<CardContent className="flex items-center justify-between gap-2">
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
									</CardContent>
								</Card>
							</li>
						))}
					</ul>
				)}
			</section>
		</div>
	)
}
