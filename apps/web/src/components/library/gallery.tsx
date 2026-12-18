"use client"

import { useInfiniteQuery } from "@tanstack/react-query"
import { AnimatePresence, LayoutGroup, motion, useReducedMotion } from "motion/react"
import { useEffect, useRef, useState } from "react"

import { useMediaQuery } from "@/hooks/use-media-query"
import { ease_drawer, ease_out } from "@/lib/motion"
import type { GalleryItem, ItemPage } from "@/lib/services/items"
import { cn } from "@/lib/utils"

import type { FolderOption } from "./folder-options"
import { ItemContextMenu } from "./item-context-menu"
import { ItemDetails, ItemDetailsSheet } from "./item-details"
import { ItemTile } from "./item-tile"
import { column_gap, columnCountBesidePanel, columnCountFor, placeInColumns } from "./masonry"
import { MasonrySkeleton } from "./masonry-skeleton"

// The panel is as wide as the left sidebar (--sidebar-width, 16rem = 256 px), flush with the edge.
const panel_reserved_width = 256
const panel_transition = { duration: 0.3, ease: ease_drawer }

export type GalleryScope =
	| { scope: "all" | "inbox" }
	/** own: only the folder's own items, without its subfolders'. */
	| { scope: "folder"; folderId: string; own?: boolean }

function pageUrl(scope: GalleryScope, tag_ids: string[], cursor: string | null): string {
	const search = new URLSearchParams({ scope: scope.scope })
	if (scope.scope === "folder") {
		search.set("folderId", scope.folderId)
		if (scope.own) search.set("own", "1")
	}
	for (const tag_id of tag_ids) search.append("tag", tag_id)
	if (cursor) search.set("cursor", cursor)
	return `/api/v1/items?${search}`
}

export function Gallery({
	scope,
	tagIds,
	initialPage,
	folders,
	emptyMessage,
}: {
	scope: GalleryScope
	tagIds: string[]
	initialPage: ItemPage
	folders: FolderOption[]
	emptyMessage: string
}) {
	const query = useInfiniteQuery({
		queryKey: ["items", scope, tagIds],
		initialPageParam: null as string | null,
		queryFn: async ({ pageParam }): Promise<ItemPage> => {
			const response = await fetch(pageUrl(scope, tagIds, pageParam))
			if (!response.ok) throw new Error(`Loading items failed (${response.status})`)
			return response.json()
		},
		getNextPageParam: (last) => last.nextCursor,
		initialData: { pages: [initialPage], pageParams: [null] },
	})
	const items = query.data.pages.flatMap((page) => page.items)
	const [selected_id, setSelectedId] = useState<string | null>(null)
	const selected = items.find((item) => item.id === selected_id) ?? null
	// Kept so the panel keeps its content while it slides out; cleared once the item is gone.
	const [last_selected, setLastSelected] = useState(selected)
	if (selected && selected !== last_selected) setLastSelected(selected)
	if (selected_id && !selected && last_selected) setLastSelected(null)
	// The docked panel needs room beside the gallery; narrower screens get a sheet instead.
	const is_wide = useMediaQuery("(min-width: 1024px)")
	// The panel stays open while an id is selected, even after that item is deleted.
	const panel_open = selected_id !== null && is_wide
	const reduce_motion = useReducedMotion()

	// Measure the outer row, whose width the panel never changes, so the new column layout is known in the same render that opens the panel.
	const row = useRef<HTMLDivElement>(null)
	const [row_width, setRowWidth] = useState(0)
	useEffect(() => {
		const element = row.current
		if (!element) return
		const observer = new ResizeObserver(([entry]) => setRowWidth(entry?.contentRect.width ?? 0))
		observer.observe(element)
		return () => observer.disconnect()
	}, [])
	const gallery_width = Math.max(0, row_width - (panel_open ? panel_reserved_width : 0))
	// Beside the panel the gallery loses one column at most, so tiles shrink rather than grow.
	let column_count = 0
	if (gallery_width > 0)
		column_count = panel_open
			? columnCountBesidePanel(row_width, gallery_width)
			: columnCountFor(gallery_width)

	const sentinel = useRef<HTMLDivElement>(null)
	const { hasNextPage, isFetchingNextPage, fetchNextPage } = query
	useEffect(() => {
		const target = sentinel.current
		if (!target || !hasNextPage) return
		const observer = new IntersectionObserver(
			(entries) => {
				if (entries.some((entry) => entry.isIntersecting) && !isFetchingNextPage) fetchNextPage()
			},
			{ rootMargin: "800px" },
		)
		observer.observe(target)
		return () => observer.disconnect()
	}, [hasNextPage, isFetchingNextPage, fetchNextPage])

	useEffect(() => {
		if (!selected_id) return
		const onKey = (event: KeyboardEvent) => event.key === "Escape" && setSelectedId(null)
		window.addEventListener("keydown", onKey)
		return () => window.removeEventListener("keydown", onKey)
	}, [selected_id])

	const shown = selected ?? last_selected
	const details = shown ? (
		<ItemDetails
			key={shown.id}
			item={shown}
			folders={folders}
			siblings={items.filter(
				(other) =>
					shown.sourcePostId !== null &&
					other.sourcePostId === shown.sourcePostId &&
					other.id !== shown.id,
			)}
			onSelectItem={setSelectedId}
		/>
	) : (
		<p className="p-6 text-center text-sm text-muted-foreground">
			This item was deleted. Pick another one to see its details.
		</p>
	)

	return (
		<div ref={row} className="flex min-h-0 flex-1">
			<div className={cn("min-w-0 flex-1", panel_open && "pr-(--sidebar-width)")}>
				{items.length === 0 ? (
					<p className="rounded-lg border border-dashed p-10 text-center text-sm text-muted-foreground">
						{emptyMessage}
					</p>
				) : (
					<Masonry
						width={gallery_width}
						columnCount={column_count}
						items={items}
						folders={folders}
						selectedId={selected_id}
						onSelect={(id) => setSelectedId((current) => (current === id ? null : id))}
					/>
				)}
				<div ref={sentinel} aria-hidden="true" />
				{isFetchingNextPage && (
					<p className="py-6 text-center text-sm text-muted-foreground">Loading more…</p>
				)}
				{query.isError && (
					<p role="alert" className="py-6 text-center text-sm text-destructive">
						Couldn’t load more items. Scroll again to retry.
					</p>
				)}
			</div>
			<AnimatePresence>
				{panel_open && (
					<motion.aside
						key="item-details"
						aria-label="Item details"
						className="fixed inset-y-0 right-0 z-20 w-(--sidebar-width) [scrollbar-width:none] overflow-y-auto border-l bg-sidebar [&::-webkit-scrollbar]:hidden"
						// Reduced motion keeps a fade; otherwise the panel only slides, in step with the tiles.
						initial={reduce_motion ? { opacity: 0 } : { x: "100%" }}
						animate={{ x: 0, opacity: 1, transition: panel_transition }}
						exit={{
							...(reduce_motion ? { opacity: 0 } : { x: "100%" }),
							transition: { duration: 0.2, ease: ease_out },
						}}
					>
						{details}
					</motion.aside>
				)}
			</AnimatePresence>
			{!is_wide && (
				<ItemDetailsSheet
					open={selected_id !== null}
					onOpenChange={(open) => !open && setSelectedId(null)}
				>
					{details}
				</ItemDetailsSheet>
			)}
		</div>
	)
}

function Masonry({
	width,
	columnCount: column_count,
	items,
	folders,
	selectedId,
	onSelect,
}: {
	width: number
	columnCount: number
	items: GalleryItem[]
	folders: FolderOption[]
	selectedId: string | null
	onSelect: (id: string) => void
}) {
	const column_width =
		column_count > 0 ? (width - column_gap * (column_count - 1)) / column_count : 0
	const entries = items.map((item) => ({
		...item,
		// A post without its picture shows a 4:5 placeholder (ItemTile), so it is placed at that height.
		aspectRatio: item.thumbnail
			? item.thumbnail.width / item.thumbnail.height
			: item.kind === "link"
				? null
				: 4 / 5,
	}))
	const columns = column_count > 0 ? placeInColumns(entries, column_count, column_width) : []

	return (
		<LayoutGroup>
			{column_count === 0 ? (
				<MasonrySkeleton tileCount={8} />
			) : (
				<div className="flex items-start gap-3">
					{columns.map((column, index) => (
						<div key={index} className="flex min-w-0 flex-1 flex-col gap-3">
							{column.map((item) => (
								// A tile that changes column remounts; the shared layout id lets it glide there instead of jumping.
								<motion.div key={item.id} layoutId={item.id} transition={panel_transition}>
									<ItemContextMenu
										item={item}
										folders={folders}
										onOpenDetails={() => item.id !== selectedId && onSelect(item.id)}
									>
										<ItemTile
											item={item}
											selected={item.id === selectedId}
											onSelect={() => onSelect(item.id)}
										/>
									</ItemContextMenu>
								</motion.div>
							))}
						</div>
					))}
				</div>
			)}
		</LayoutGroup>
	)
}
