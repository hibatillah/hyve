import { XIcon } from "lucide-react"
import Link from "next/link"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"

export function searchParamList(value: string | string[] | undefined): string[] {
	if (!value) return []
	return Array.isArray(value) ? value : [value]
}

function hrefWithTags(base_path: string, tag_ids: string[]): string {
	const search = new URLSearchParams()
	for (const tag_id of tag_ids) search.append("tag", tag_id)
	return search.size > 0 ? `${base_path}?${search}` : base_path
}

/** Tag chips that toggle a ?tag= filter on the current page. */
export function TagChips({
	basePath,
	tags,
	activeTagIds,
}: {
	basePath: string
	tags: { id: string; name: string; itemCount: number }[]
	activeTagIds: string[]
}) {
	if (tags.length === 0) return null
	return (
		<nav aria-label="Filter by tag" className="flex flex-wrap items-center gap-1.5">
			{tags.map((tag) => {
				const active = activeTagIds.includes(tag.id)
				const next = active
					? activeTagIds.filter((tag_id) => tag_id !== tag.id)
					: [...activeTagIds, tag.id]
				return (
					<Button
						key={tag.id}
						size="sm"
						variant={active ? "default" : "secondary"}
						render={<Link href={hrefWithTags(basePath, next)} aria-pressed={active} />}
					>
						{tag.name}
						<span className="font-mono text-xs opacity-70">{tag.itemCount}</span>
					</Button>
				)
			})}
			{activeTagIds.length > 0 && (
				<Button size="sm" variant="ghost" render={<Link href={basePath} />}>
					Clear
				</Button>
			)}
		</nav>
	)
}

/** The active filters on All items, each with a remove link. */
export function ActiveTagFilters({
	basePath,
	tags,
}: {
	basePath: string
	tags: { id: string; name: string }[]
}) {
	if (tags.length === 0) return null
	const ids = tags.map((tag) => tag.id)
	return (
		<div className="flex flex-wrap items-center gap-1.5">
			{tags.map((tag) => (
				<Badge key={tag.id} variant="outline" className="gap-1 bg-surface pr-0.5">
					tag: {tag.name}
					<Button
						size="icon-xs"
						variant="ghost"
						aria-label={`Remove filter ${tag.name}`}
						render={
							<Link
								href={hrefWithTags(
									basePath,
									ids.filter((id) => id !== tag.id),
								)}
							/>
						}
					>
						<XIcon />
					</Button>
				</Badge>
			))}
			<Button size="sm" variant="ghost" render={<Link href={basePath} />}>
				Clear
			</Button>
		</div>
	)
}
