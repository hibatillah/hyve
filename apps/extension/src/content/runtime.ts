import type { BackgroundMessage, ContentMessage, MoveItemResponse } from "../messages"
import type { Reader } from "../readers/types"
import { createToast, type ToastController } from "../toast"

declare global {
	interface Window {
		__hyveContentScript?: boolean
	}
}

/** Remembers what was right-clicked, answers "read-post" with the site reader, and shows toasts. */
export function startContentScript(
	reader: Reader | null,
	pageTarget: (document: Document, location: URL) => Element | null = () => null,
) {
	if (window.__hyveContentScript) return
	window.__hyveContentScript = true

	let last_target: Element | null = null
	document.addEventListener(
		"contextmenu",
		(event) => {
			last_target = event.target instanceof Element ? event.target : null
		},
		true,
	)

	let toast: ToastController | null = null
	const showToast = (message: Extract<ContentMessage, { type: "show-toast" }>) => {
		toast?.remove()
		toast = createToast(document, {
			move: (item_id, folder_id) =>
				chrome.runtime.sendMessage<BackgroundMessage, MoveItemResponse>({
					type: "move-item",
					itemId: item_id,
					folderId: folder_id,
				}),
		})
		toast.show(message.state)
	}

	chrome.runtime.onMessage.addListener((message: ContentMessage, _sender, send_response) => {
		if (message.type === "show-toast") {
			showToast(message)
			return false
		}
		if (message.type === "read-post" || message.type === "read-page") {
			if (!reader) {
				send_response({
					error: { code: "post_not_found", selector: "", message: "Not a supported site" },
				})
				return false
			}
			try {
				send_response(
					reader({
						...(message.type === "read-post"
							? { target: last_target, srcUrl: message.srcUrl, linkUrl: message.linkUrl }
							: { target: pageTarget(document, new URL(window.location.href)) }),
						document,
						location: new URL(window.location.href),
					}),
				)
			} catch (error) {
				send_response({
					error: { code: "unexpected", selector: "", message: String(error).slice(0, 500) },
				})
			}
			return false
		}
		return false
	})
}
