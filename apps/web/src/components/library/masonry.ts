export type MasonryEntry = { id: string; aspectRatio: number | null }

export const column_min_width = 210
export const column_gap = 12
// Narrowest column allowed while the details panel squeezes the gallery.
export const compact_column_min_width = 140
const text_card_height = 150

export function columnCountFor(width: number, max_columns = 6): number {
	return Math.max(
		1,
		Math.min(max_columns, Math.floor((width + column_gap) / (column_min_width + column_gap))),
	)
}

/**
 * Column count while the details panel takes room beside the gallery. It drops at most one column
 * from the full-width count, so tiles shrink instead of growing, unless columns would get narrower
 * than compact_column_min_width.
 */
export function columnCountBesidePanel(full_width: number, narrowed_width: number): number {
	const one_fewer = columnCountFor(full_width) - 1
	const compact_limit = Math.floor(
		(narrowed_width + column_gap) / (compact_column_min_width + column_gap),
	)
	return Math.max(1, columnCountFor(narrowed_width), Math.min(one_fewer, compact_limit))
}

/**
 * Places each entry, in order, into the shortest column so far. Unlike CSS columns, entries
 * loaded later only append to the bottom instead of reflowing the whole grid.
 */
export function placeInColumns<T extends MasonryEntry>(
	entries: T[],
	column_count: number,
	column_width: number,
): T[][] {
	const columns: T[][] = Array.from({ length: column_count }, () => [])
	const heights = Array.from({ length: column_count }, () => 0)
	for (const entry of entries) {
		const height = entry.aspectRatio ? column_width / entry.aspectRatio : text_card_height
		const shortest = heights.indexOf(Math.min(...heights))
		columns[shortest]!.push(entry)
		heights[shortest]! += height + column_gap
	}
	return columns
}
