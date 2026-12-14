import { expect, test } from "bun:test"

import { findFolderByPath, toTree } from "./folders"

const row = (id: string, name: string, parentId: string | null, itemCount = 0) => ({
	id,
	name,
	description: null,
	parentId,
	itemCount,
	tagCount: 0,
})

test("orders folders parent first, with paths and totals", () => {
	const tree = toTree([
		row("twice", "TWICE", "kpop", 4),
		row("ui", "UI", null, 2),
		row("kpop", "K-pop", null, 1),
		row("bts", "BTS", "kpop", 5),
	])
	expect(tree.map((folder) => folder.path)).toEqual(["UI", "K-pop", "K-pop/TWICE", "K-pop/BTS"])
	expect(tree.find((folder) => folder.id === "kpop")).toMatchObject({
		totalItemCount: 10,
		subfolderCount: 2,
	})
})

test("finds a folder by path, ignoring case and spaces", () => {
	const tree = toTree([row("kpop", "K-pop", null), row("twice", "TWICE", "kpop")])
	expect(findFolderByPath(tree, "k-pop / twice")?.id).toBe("twice")
	expect(findFolderByPath(tree, "K-pop")?.id).toBe("kpop")
	expect(findFolderByPath(tree, "TWICE")).toBeNull()
})
