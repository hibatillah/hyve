import { Skeleton } from "@/components/ui/skeleton"

// Tiles of varied heights, so the placeholder staggers like the masonry it stands in for.
const tiles = [
	<Skeleton key={0} className="mb-3 h-64 break-inside-avoid rounded-lg" />,
	<Skeleton key={1} className="mb-3 h-40 break-inside-avoid rounded-lg" />,
	<Skeleton key={2} className="mb-3 h-80 break-inside-avoid rounded-lg" />,
	<Skeleton key={3} className="mb-3 h-52 break-inside-avoid rounded-lg" />,
	<Skeleton key={4} className="mb-3 h-36 break-inside-avoid rounded-lg" />,
	<Skeleton key={5} className="mb-3 h-72 break-inside-avoid rounded-lg" />,
	<Skeleton key={6} className="mb-3 h-44 break-inside-avoid rounded-lg" />,
	<Skeleton key={7} className="mb-3 h-60 break-inside-avoid rounded-lg" />,
	<Skeleton key={8} className="mb-3 h-56 break-inside-avoid rounded-lg" />,
	<Skeleton key={9} className="mb-3 h-36 break-inside-avoid rounded-lg" />,
	<Skeleton key={10} className="mb-3 h-48 break-inside-avoid rounded-lg" />,
	<Skeleton key={11} className="mb-3 h-68 break-inside-avoid rounded-lg" />,
	<Skeleton key={12} className="mb-3 h-40 break-inside-avoid rounded-lg" />,
	<Skeleton key={13} className="mb-3 h-56 break-inside-avoid rounded-lg" />,
	<Skeleton key={14} className="mb-3 h-72 break-inside-avoid rounded-lg" />,
	<Skeleton key={15} className="mb-3 h-44 break-inside-avoid rounded-lg" />,
]

/**
 * The gallery's masonry with nothing in it. CSS columns follow masonry.ts (210 px minimum width,
 * 12 px gap, six columns at most), so it needs no measuring and renders on the server.
 */
export function MasonrySkeleton({ tileCount = tiles.length }: { tileCount?: number }) {
	return (
		<div className="[columns:210px_6] gap-3" aria-busy="true" aria-label="Loading">
			{tiles.slice(0, tileCount)}
		</div>
	)
}
