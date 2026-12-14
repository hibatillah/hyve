import { expect, test } from "bun:test"

import { columnCountBesidePanel, columnCountFor, placeInColumns } from "./masonry"

test("fits as many 210 px columns as the width allows, up to the maximum", () => {
	expect(columnCountFor(100)).toBe(1)
	expect(columnCountFor(428)).toBe(2)
	expect(columnCountFor(5000)).toBe(6)
})

test("puts each entry in the shortest column, keeping the order", () => {
	const entries = [
		{ id: "tall", aspectRatio: 0.5 },
		{ id: "wide", aspectRatio: 2 },
		{ id: "next", aspectRatio: 2 },
		{ id: "text", aspectRatio: null },
	]
	const columns = placeInColumns(entries, 2, 200)
	expect(columns.map((column) => column.map((entry) => entry.id))).toEqual([
		["tall"],
		["wide", "next", "text"],
	])
})

test("the panel drops one column, so tiles shrink instead of growing", () => {
	// 1150 px fits 5 columns; 750 px beside the panel would fit only 3 wide ones.
	expect(columnCountFor(1150)).toBe(5)
	expect(columnCountBesidePanel(1150, 750)).toBe(4)
	// Already at the 6-column cap: keep 6, they just get narrower.
	expect(columnCountBesidePanel(1800, 1400)).toBe(6)
})

test("beside the panel, columns never get narrower than the compact minimum", () => {
	expect(columnCountBesidePanel(1000, 300)).toBe(2)
	expect(columnCountBesidePanel(1000, 100)).toBe(1)
})
