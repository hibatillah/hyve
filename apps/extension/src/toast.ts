import type { FolderChoice, ToastState } from "./messages"

/** Hand-written on purpose: it lives inside other sites' pages, isolated in a closed shadow root. */
const styles = `
:host { all: initial; }
.toast {
	position: fixed; right: 20px; bottom: 20px; z-index: 2147483647;
	display: flex; flex-direction: column; gap: 8px; width: 300px; padding: 12px 14px;
	font: 14px/1.4 system-ui, -apple-system, "Segoe UI", sans-serif; color: #0a0a0a;
	background: #fff; border-radius: 10px;
	box-shadow: 0 0 0 1px rgb(10 10 10 / 0.1), 0 8px 24px rgb(10 10 10 / 0.12);
}
@media (prefers-color-scheme: dark) {
	.toast { color: #fafafa; background: #171717; box-shadow: 0 0 0 1px rgb(255 255 255 / 0.1), 0 8px 24px rgb(0 0 0 / 0.5); }
	.folder:hover, .secondary:hover { background: #262626; }
	.muted { color: #a1a1a1; }
}
.row { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.title { font-weight: 600; }
.muted { color: #737373; font-size: 13px; }
.error .title { color: #e7000b; }
button, a.button {
	font: inherit; font-size: 13px; font-weight: 500; cursor: pointer; border: 0; border-radius: 8px;
	padding: 4px 10px; background: transparent; color: #155dfc; text-decoration: none;
}
button:focus-visible, a.button:focus-visible { outline: 2px solid #155dfc; outline-offset: 2px; }
.secondary:hover { background: #f5f5f5; }
.folders { display: flex; flex-direction: column; max-height: 220px; overflow-y: auto; margin: 0 -6px; }
.folder { text-align: left; color: inherit; font-weight: 400; padding: 6px; }
.folder:hover { background: #f5f5f5; }
.folder[aria-current="true"] { color: #155dfc; font-weight: 600; }
`

export type ToastActions = {
	move: (
		itemId: string,
		folderId: string | null,
	) => Promise<{ ok: true; folderName: string } | { ok: false; message: string }>
}

export type ToastController = { show: (state: ToastState) => void; remove: () => void }

const hide_after_ms = 6000

export function createToast(document: Document, actions: ToastActions): ToastController {
	const host = document.createElement("div")
	host.setAttribute("data-hyve-toast", "")
	const shadow = host.attachShadow({ mode: "closed" })
	// A constructed sheet is not an inline <style>, so strict page CSPs (X, Instagram) don't block it.
	const view = document.defaultView
	if (view && "adoptedStyleSheets" in shadow && typeof view.CSSStyleSheet === "function") {
		const sheet = new view.CSSStyleSheet()
		sheet.replaceSync(styles)
		shadow.adoptedStyleSheets = [sheet]
	} else {
		const style = document.createElement("style")
		style.textContent = styles
		shadow.append(style)
	}
	const toast = document.createElement("div")
	toast.className = "toast"
	toast.setAttribute("role", "status")
	toast.setAttribute("aria-live", "polite")
	shadow.append(toast)
	document.documentElement.append(host)

	let timer: ReturnType<typeof setTimeout> | undefined
	let pinned = false
	const scheduleHide = () => {
		clearTimeout(timer)
		timer = setTimeout(() => !pinned && controller.remove(), hide_after_ms)
	}
	toast.addEventListener("mouseenter", () => (pinned = true))
	toast.addEventListener("mouseleave", () => {
		pinned = false
		scheduleHide()
	})

	const element = <K extends keyof HTMLElementTagNameMap>(
		tag: K,
		properties: Partial<HTMLElementTagNameMap[K]> = {},
		children: (Node | string)[] = [],
	) => {
		const node = Object.assign(document.createElement(tag), properties)
		node.append(...children)
		return node
	}

	const closeButton = () =>
		element("button", {
			className: "secondary",
			textContent: "Close",
			onclick: () => controller.remove(),
		})

	function render(state: ToastState) {
		toast.classList.toggle("error", state.kind === "error" || state.kind === "signed_out")
		toast.replaceChildren()
		if (state.kind === "saving") {
			toast.append(element("div", { className: "title", textContent: "Saving to Hyve…" }))
			return
		}
		if (state.kind === "moved") {
			toast.append(
				element("div", { className: "title", textContent: `Moved to ${state.folderName}` }),
			)
			scheduleHide()
			return
		}
		if (state.kind === "signed_out") {
			toast.append(
				element("div", { className: "title", textContent: "Sign in to Hyve first" }),
				element("div", { className: "row" }, [
					element("span", { className: "muted", textContent: "Then save again." }),
					element("a", {
						className: "button",
						href: state.signInUrl,
						target: "_blank",
						textContent: "Sign in",
					}),
				]),
			)
			scheduleHide()
			return
		}
		if (state.kind === "error") {
			toast.append(
				element("div", { className: "title", textContent: "Couldn’t save" }),
				element("div", { className: "row" }, [
					element("span", { className: "muted", textContent: state.message }),
					closeButton(),
				]),
			)
			scheduleHide()
			return
		}

		const folder_name = state.result.folderName ?? "Inbox"
		const heading =
			state.result.status === "already_saved"
				? `Already saved in ${folder_name}`
				: state.result.status === "preview_added"
					? `Preview added in ${folder_name}`
					: `Saved to ${folder_name}`
		const change = element("button", { className: "secondary", textContent: "Change" })
		toast.append(
			element("div", { className: "row" }, [
				element("span", { className: "title", textContent: heading }),
				change,
			]),
		)
		change.onclick = () => {
			pinned = true
			change.remove()
			toast.append(folderList(state.result.itemId, state.result.folderId, state.folders))
		}
		scheduleHide()
	}

	function folderList(item_id: string, current_folder_id: string | null, folders: FolderChoice[]) {
		const list = element("div", { className: "folders", role: "group" } as Partial<HTMLDivElement>)
		list.setAttribute("aria-label", "Move to folder")
		for (const folder of folders) {
			const button = element("button", { className: "folder", textContent: folder.name })
			if (folder.id === current_folder_id) button.setAttribute("aria-current", "true")
			button.onclick = async () => {
				for (const other of list.querySelectorAll("button")) other.disabled = true
				const moved = await actions.move(item_id, folder.id)
				pinned = false
				render(
					moved.ok
						? { kind: "moved", folderName: moved.folderName }
						: { kind: "error", message: moved.message },
				)
			}
			list.append(button)
		}
		return list
	}

	const controller: ToastController = {
		show: (state) => {
			clearTimeout(timer)
			render(state)
		},
		remove: () => {
			clearTimeout(timer)
			host.remove()
		},
	}
	return controller
}
