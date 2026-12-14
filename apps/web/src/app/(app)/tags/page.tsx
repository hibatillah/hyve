import type { Metadata } from "next"
import Link from "next/link"

import { LibraryPage, PageHeading } from "@/components/library/library-page"
import { TagRowActions } from "@/components/library/tag-row-actions"
import { getSidebarData } from "@/lib/data/library.data"

export const metadata: Metadata = { title: "Tags" }

export default function TagsPage() {
	return (
		<LibraryPage title={<PageHeading>Tags</PageHeading>}>
			<TagList />
		</LibraryPage>
	)
}

async function TagList() {
	const { tags } = await getSidebarData()
	return (
		<div className="flex max-w-3xl flex-col gap-3">
			<p className="-mt-2 text-sm text-muted-foreground">
				Tags are shared by every folder. Rename one, merge two that mean the same, or delete one:
				its items are never deleted.
			</p>
			{tags.length === 0 ? (
				<p className="rounded-lg border border-dashed p-8 text-center text-sm text-muted-foreground">
					No tags yet.
				</p>
			) : (
				<ul className="flex flex-col divide-y rounded-lg bg-surface ring-1 ring-foreground/6">
					{tags.map((tag) => (
						<li key={tag.id} className="flex items-center justify-between gap-4 px-3 py-2">
							<Link
								href={`/?tag=${tag.id}`}
								className="flex min-w-0 items-baseline gap-2 hover:underline"
							>
								<span className="truncate text-sm font-medium">{tag.name}</span>
								<span className="font-mono text-xs text-muted-foreground tabular-nums">
									{tag.itemCount} {tag.itemCount === 1 ? "item" : "items"}
								</span>
							</Link>
							<TagRowActions tag={tag} tags={tags} />
						</li>
					))}
				</ul>
			)}
		</div>
	)
}
