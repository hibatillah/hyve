"use client"

import type { ImportedPost } from "@hyve/contracts"
import { useRouter } from "next/navigation"
import { useState } from "react"
import { toast } from "sonner"

import { Button } from "@/components/ui/button"
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card"
import { Field, FieldDescription, FieldError, FieldLabel } from "@/components/ui/field"
import { Input } from "@/components/ui/input"
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select"
import {
	finishInstagramImportAction,
	startInstagramImportAction,
} from "@/lib/actions/import.actions"
import { setExtensionSync } from "@/lib/extension-bridge"
import {
	chunkPosts,
	combineExport,
	parseSavedCollections,
	parseSavedPosts,
} from "@/lib/instagram-export"

import { useExtensionId } from "./extension-context"
import { FolderDialog } from "./folder-dialog"
import { type FolderOption, folderSelectItems, inbox_value, toFolderId } from "./folder-options"

type Parsed = { posts: ImportedPost[]; collections: Map<string, string[]> }
type Progress = { done: number; total: number; created: number; skipped: number; failed: number }

const number_format = new Intl.NumberFormat("en")
const time_format = new Intl.DateTimeFormat("en", { timeStyle: "short", dateStyle: "medium" })

async function readJson(file: File): Promise<unknown> {
	return JSON.parse(await file.text())
}

/**
 * Settings › Import. The browser reads the export (11 MB is fine in a tab), fixes its text and
 * sends it in chunks; each collection goes to the folder picked here. Nothing is created on its own.
 */
export function InstagramImport({
	folders,
	savedMappings: saved_mappings,
	sync,
}: {
	folders: FolderOption[]
	savedMappings: { collection: string; folderId: string }[]
	sync: { pending: number; done: number; failed: number; pausedUntil: string | null }
}) {
	const router = useRouter()
	const extension_id = useExtensionId()
	const [posts_file, setPostsFile] = useState<File | null>(null)
	const [collections_file, setCollectionsFile] = useState<File | null>(null)
	const [parsed, setParsed] = useState<Parsed | null>(null)
	const [targets, setTargets] = useState<Record<string, string>>({})
	const [error, setError] = useState<string | null>(null)
	const [progress, setProgress] = useState<Progress | null>(null)
	const [running, setRunning] = useState(false)
	const folder_items = folderSelectItems(folders)

	async function read(next_posts: File | null, next_collections: File | null) {
		setError(null)
		setParsed(null)
		if (!next_posts) return
		try {
			const posts = parseSavedPosts(await readJson(next_posts))
			const collections = next_collections
				? parseSavedCollections(await readJson(next_collections))
				: new Map<string, string[]>()
			if (posts.length === 0) {
				setError("No saved posts found. Pick saved_posts.json from your_instagram_activity/saved/.")
				return
			}
			setParsed({ posts: combineExport(posts, collections), collections })
			// Keep earlier choices; otherwise a folder with the collection's name, otherwise Inbox.
			const initial: Record<string, string> = {}
			for (const name of collections.keys()) {
				const saved = saved_mappings.find((mapping) => mapping.collection === name)
				const same_name = folders.find((folder) => folder.name.toLowerCase() === name.toLowerCase())
				initial[name] = saved?.folderId ?? same_name?.id ?? inbox_value
			}
			setTargets(initial)
		} catch {
			setError("That file isn’t the Instagram export JSON.")
		}
	}

	async function runImport() {
		if (!parsed) return
		setRunning(true)
		setError(null)
		const started = await startInstagramImportAction({
			mappings: [...parsed.collections.keys()].map((collection) => ({
				collection,
				folderId: toFolderId(targets[collection] ?? inbox_value),
			})),
		})
		if ("error" in started) {
			setRunning(false)
			return setError(started.error)
		}
		const chunks = chunkPosts(parsed.posts)
		const totals: Progress = {
			done: 0,
			total: parsed.posts.length,
			created: 0,
			skipped: 0,
			failed: 0,
		}
		// An interrupted run continues from its saved cursor; the server skips duplicates anyway.
		for (const [index, chunk] of chunks.entries()) {
			if (index < started.data.nextChunk) {
				totals.done += chunk.length
				continue
			}
			const response = await fetch("/api/v1/import/instagram", {
				method: "POST",
				headers: { "content-type": "application/json" },
				body: JSON.stringify({ runId: started.data.runId, chunkIndex: index, posts: chunk }),
			}).catch(() => null)
			if (!response?.ok) {
				setRunning(false)
				setProgress({ ...totals })
				return setError(
					"The import stopped. Pick the same files and press Import again to continue.",
				)
			}
			const result = (await response.json()) as {
				created: number
				skippedDuplicate: number
				failed: number
			}
			totals.done += chunk.length
			totals.created += result.created
			totals.skipped += result.skippedDuplicate
			totals.failed += result.failed
			setProgress({ ...totals })
		}
		await finishInstagramImportAction(started.data.runId)
		setRunning(false)
		toast.success(`Imported ${number_format.format(totals.created)} posts`)
		router.refresh()
	}

	async function toggleSync(enabled: boolean) {
		if (!extension_id) return toast.error("Install the Hyve extension first.")
		const status = await setExtensionSync(extension_id, enabled)
		if (!status) return toast.error("The extension didn’t answer. Reload it and try again.")
		toast.success(enabled ? "Sync started in the extension" : "Sync stopped")
	}

	return (
		<div className="flex max-w-3xl flex-col gap-4">
			<Card>
				<CardHeader className="flex flex-row items-start justify-between gap-4">
					<div className="flex flex-col gap-1">
						<CardTitle>Instagram saves</CardTitle>
						<CardDescription>
							From your Instagram data export, folder your_instagram_activity/saved/. Posts come in
							without pictures; the extension fetches them afterwards.
						</CardDescription>
					</div>
					<FolderDialog
						folders={folders}
						trigger={
							<Button variant="outline" size="sm">
								New folder
							</Button>
						}
					/>
				</CardHeader>
				<CardContent className="flex flex-col gap-5">
					<div className="grid gap-4 sm:grid-cols-2">
						<Field>
							<FieldLabel htmlFor="saved-posts">saved_posts.json</FieldLabel>
							<Input
								id="saved-posts"
								type="file"
								accept="application/json,.json"
								onChange={(event) => {
									const file = event.target.files?.[0] ?? null
									setPostsFile(file)
									void read(file, collections_file)
								}}
							/>
						</Field>
						<Field>
							<FieldLabel htmlFor="saved-collections">saved_collections.json</FieldLabel>
							<Input
								id="saved-collections"
								type="file"
								accept="application/json,.json"
								onChange={(event) => {
									const file = event.target.files?.[0] ?? null
									setCollectionsFile(file)
									void read(posts_file, file)
								}}
							/>
							<FieldDescription>Optional: without it, every post goes to Inbox.</FieldDescription>
						</Field>
					</div>

					{parsed && (
						<>
							<p className="text-sm">
								{number_format.format(parsed.posts.length)} posts,{" "}
								{number_format.format(
									parsed.posts.filter((post) => post.collections.length === 0).length,
								)}{" "}
								of them in no collection (they go to Inbox).
							</p>
							{parsed.collections.size > 0 && (
								<div className="flex flex-col gap-2">
									<p className="text-xs font-medium text-muted-foreground">
										Where each collection goes. A post in two collections goes to the first; the
										other becomes a tag.
									</p>
									<ul className="flex flex-col gap-2">
										{[...parsed.collections.entries()].map(([name, links]) => (
											<li key={name} className="flex items-center justify-between gap-4">
												<span className="min-w-0 truncate text-sm">
													{name}{" "}
													<span className="font-mono text-xs text-muted-foreground tabular-nums">
														{links.length}
													</span>
												</span>
												<Select
													items={folder_items}
													value={targets[name] ?? inbox_value}
													onValueChange={(value) =>
														setTargets((current) => ({ ...current, [name]: value ?? inbox_value }))
													}
												>
													<SelectTrigger className="w-60" aria-label={`Folder for ${name}`}>
														<SelectValue />
													</SelectTrigger>
													<SelectContent>
														{folder_items.map((option) => (
															<SelectItem key={option.value} value={option.value}>
																{option.label}
															</SelectItem>
														))}
													</SelectContent>
												</Select>
											</li>
										))}
									</ul>
								</div>
							)}
							<div className="flex items-center justify-between gap-4">
								<p className="text-xs text-muted-foreground" aria-live="polite">
									{progress
										? `${number_format.format(progress.done)} of ${number_format.format(progress.total)} sent · ${number_format.format(progress.created)} new · ${number_format.format(progress.skipped)} already saved · ${number_format.format(progress.failed)} failed`
										: "Running it again later creates nothing twice."}
								</p>
								<Button disabled={running} onClick={runImport}>
									{running
										? "Importing…"
										: `Import ${number_format.format(parsed.posts.length)} posts`}
								</Button>
							</div>
						</>
					)}
					{error && <FieldError>{error}</FieldError>}
				</CardContent>
			</Card>

			<Card>
				<CardHeader className="flex flex-row items-start justify-between gap-4">
					<div className="flex flex-col gap-1">
						<CardTitle>Thumbnail sync</CardTitle>
						<CardDescription>
							The extension fetches a few posts at a time with your Instagram login, with pauses in
							between. Keep the browser open and signed in to Instagram.
						</CardDescription>
					</div>
					<div className="flex gap-2">
						<Button variant="outline" size="sm" onClick={() => toggleSync(false)}>
							Stop
						</Button>
						<Button size="sm" disabled={sync.pending === 0} onClick={() => toggleSync(true)}>
							Start sync
						</Button>
					</div>
				</CardHeader>
				<CardContent className="flex flex-col gap-2 text-sm">
					<p>
						{number_format.format(sync.pending)} waiting · {number_format.format(sync.done)} done ·{" "}
						{number_format.format(sync.failed)} failed
					</p>
					{sync.pausedUntil && (
						<p className="text-muted-foreground">
							Instagram refused for now; the queue waits until{" "}
							{time_format.format(new Date(sync.pausedUntil))}.
						</p>
					)}
				</CardContent>
			</Card>
		</div>
	)
}
