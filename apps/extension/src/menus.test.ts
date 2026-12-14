import { expect, test } from "bun:test"

import { folderOfMenuItem, menuItems } from "./menus"

test("lists Inbox and each folder under Add to Hyve", () => {
	const items = menuItems({ signedIn: true, folders: [{ id: "f1", name: "UI & UX" }] })
	expect(items.map((item) => item.title)).toEqual(["Add to Hyve", "Inbox", undefined, "UI && UX"])
	expect(folderOfMenuItem(items[1]!.id!)).toBeNull()
	expect(folderOfMenuItem(items[3]!.id!)).toBe("f1")
	expect(folderOfMenuItem("hyve")).toBeUndefined()
})

test("a folder with subfolders opens a submenu: itself first, then its subfolders", () => {
	const items = menuItems({
		signedIn: true,
		folders: [
			{ id: "kpop", name: "K-pop", parentId: null },
			{ id: "twice", name: "TWICE", parentId: "kpop" },
			{ id: "ui", name: "UI", parentId: null },
		],
	})
	const under = (parent_id: string) =>
		items.filter((item) => item.parentId === parent_id && item.type !== "separator")
	expect(under("hyve").map((item) => item.title)).toEqual(["Inbox", "K-pop", "UI"])
	expect(under("hyve:group:kpop").map((item) => item.title)).toEqual(["K-pop", "TWICE"])
	expect(folderOfMenuItem("hyve:group:kpop")).toBeUndefined()
	expect(folderOfMenuItem(under("hyve:group:kpop")[1]!.id!)).toBe("twice")
})

test("offers sign-in when signed out", () => {
	expect(menuItems({ signedIn: false }).map((item) => item.id)).toEqual(["hyve:sign-in"])
})
