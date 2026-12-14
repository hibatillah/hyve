import { expect, test } from "bun:test"

import { normalizeVector } from "../ai/google"
import {
	backoffDelayMs,
	buildDescribePrompt,
	cleanTagNames,
	describedImage,
	nextPacificMidnight,
	pacificDay,
	parseModelJson,
} from "./describe"

test("reads the JSON object out of an answer wrapped in prose or a code fence", () => {
	const answer =
		'Sure!\n```json\n{"title": "Icon rail", "summary": "A sidebar.", "attributes": {"layout": "rail", "count": 3}, "tags": ["sidebar"]}\n```'
	expect(parseModelJson(answer, describedImage)).toEqual({
		title: "Icon rail",
		summary: "A sidebar.",
		attributes: { layout: "rail", count: "3" },
		tags: ["sidebar"],
	})
	expect(() => parseModelJson("no json here", describedImage)).toThrow()
})

test("cleans proposed tag names and keeps at most six", () => {
	expect(
		cleanTagNames(["#Sidebar", " Icon_Only ", "sidebar", "", "a", "b", "c", "d", "e"]),
	).toEqual(["sidebar", "icon-only", "a", "b", "c", "d"])
})

test("the Pacific day and the next midnight follow Los Angeles time, DST included", () => {
	// 2026-12-13 07:00 UTC is still Dec 12 in Los Angeles (UTC-8).
	expect(pacificDay(new Date("2026-12-13T07:00:00Z"))).toBe("2026-12-12")
	expect(nextPacificMidnight(new Date("2026-12-13T07:00:00Z")).toISOString()).toBe(
		"2026-12-13T08:00:00.000Z",
	)
	// Summer: UTC-7.
	expect(nextPacificMidnight(new Date("2026-07-01T12:00:00Z")).toISOString()).toBe(
		"2026-07-02T07:00:00.000Z",
	)
})

test("the describe prompt carries the folder path with both descriptions, and the allowed tags", () => {
	const prompt = buildDescribePrompt({
		folder: [
			{ name: "K-pop", description: "Korean pop groups" },
			{ name: "TWICE", description: "Stage outfits and photos" },
		],
		vocabulary: ["sidebar", "card"],
		caption: null,
	})
	expect(prompt).toContain('folder "K-pop / TWICE"')
	expect(prompt).toContain("Korean pop groups")
	expect(prompt).toContain("Stage outfits and photos")
	expect(prompt).toContain("sidebar, card")
	expect(buildDescribePrompt({ folder: [], vocabulary: [], caption: "hi" })).toContain("Inbox")
})

test("backoff doubles from one minute and stops at six hours", () => {
	expect(backoffDelayMs(1)).toBe(60_000)
	expect(backoffDelayMs(3)).toBe(240_000)
	expect(backoffDelayMs(20)).toBe(6 * 60 * 60 * 1000)
})

test("embeddings at 768 dimensions are scaled to unit length", () => {
	const unit = normalizeVector([3, 4])
	expect(unit[0]).toBeCloseTo(0.6)
	expect(unit[1]).toBeCloseTo(0.8)
})
