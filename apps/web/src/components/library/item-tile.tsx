"use client"

import { ExternalLinkIcon } from "lucide-react"
import Image from "next/image"

import { Button } from "@/components/ui/button"
import type { GalleryItem } from "@/lib/services/items"
import { cn } from "@/lib/utils"

/** A click opens the item's details; the corner link opens the original post. */
export function ItemTile({
	item,
	selected,
	onSelect,
}: {
	item: GalleryItem
	selected: boolean
	onSelect: () => void
}) {
	const label = item.title ?? item.host
	return (
		<article
			className={cn(
				"group/tile relative overflow-hidden rounded-lg bg-surface ring-1 ring-foreground/6 transition-[box-shadow,scale] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] hover:ring-foreground/18 active:scale-[0.98]",
				selected && "ring-2 ring-primary hover:ring-primary",
			)}
		>
			<button
				type="button"
				onClick={onSelect}
				aria-pressed={selected}
				aria-label={`Details for ${label}`}
				className="block w-full cursor-pointer text-left focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-primary"
			>
				{item.thumbnail ? (
					<Image
						src={item.thumbnail.url}
						alt=""
						width={item.thumbnail.width}
						height={item.thumbnail.height}
						unoptimized
						className="block h-auto w-full bg-muted"
					/>
				) : (
					<TextCard item={item} />
				)}
			</button>
			<Button
				size="icon-sm"
				variant="secondary"
				aria-label={`Open ${label} in a new tab`}
				render={<a href={item.url} target="_blank" rel="noreferrer noopener" />}
				className="absolute top-2 right-2 opacity-0 shadow-sm transition-opacity group-focus-within/tile:opacity-100 group-hover/tile:opacity-100"
			>
				<ExternalLinkIcon />
			</Button>
		</article>
	)
}

/** A page without a usable image shows its words instead of a screenshot. */
function TextCard({ item }: { item: GalleryItem }) {
	return (
		<span className="flex min-h-36 flex-col gap-2 p-4">
			<span className="font-mono text-xs text-muted-foreground">{item.host}</span>
			<span className="line-clamp-3 text-sm font-medium">{item.title ?? item.url}</span>
			{item.excerpt && (
				<span className="line-clamp-4 text-xs text-muted-foreground">{item.excerpt}</span>
			)}
			{item.kind !== "link" && (
				<span className="mt-auto text-xs text-muted-foreground">No preview yet</span>
			)}
		</span>
	)
}
