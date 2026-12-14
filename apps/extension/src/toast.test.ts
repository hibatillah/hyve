import { expect, test } from "bun:test"

import { Window } from "happy-dom"

import { createToast } from "./toast"

test("shows where the post went and moves it from the folder list", async () => {
	const window = new Window({ url: "https://www.instagram.com/" })
	const document = window.document as unknown as Document
	const moves: [string, string | null][] = []
	// The shadow root is closed, so the test reaches it through attachShadow.
	let shadow: ShadowRoot | undefined
	const attach = window.HTMLElement.prototype.attachShadow
	window.HTMLElement.prototype.attachShadow = function (init) {
		shadow = attach.call(this, init) as unknown as ShadowRoot
		return shadow as never
	}

	const toast = createToast(document, {
		move: async (item_id, folder_id) => {
			moves.push([item_id, folder_id])
			return { ok: true, folderName: "UI" }
		},
	})
	toast.show({
		kind: "saved",
		result: { status: "saved", itemId: "item-1", folderId: null, folderName: null },
		folders: [
			{ id: null, name: "Inbox" },
			{ id: "folder-ui", name: "UI" },
		],
	})
	expect(shadow!.textContent).toContain("Saved to Inbox")

	const change = [...shadow!.querySelectorAll("button")].find(
		(button) => button.textContent === "Change",
	)
	change!.click()
	const folder_button = [...shadow!.querySelectorAll("button")].find(
		(button) => button.textContent === "UI",
	)
	folder_button!.click()
	await Bun.sleep(0)
	expect(moves).toEqual([["item-1", "folder-ui"]])
	expect(shadow!.textContent).toContain("Moved to UI")
	toast.remove()
	expect(document.querySelector("[data-hyve-toast]")).toBeNull()
})
