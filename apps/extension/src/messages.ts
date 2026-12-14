import type { ExtensionSaveResult } from "@hyve/contracts"

import type { ReaderResult } from "./readers/types"

export type FolderChoice = { id: string | null; name: string }

/** What the toast shows after a save attempt. */
export type ToastState =
	| { kind: "saving" }
	| { kind: "saved"; result: ExtensionSaveResult; folders: FolderChoice[] }
	| { kind: "moved"; folderName: string }
	| { kind: "signed_out"; signInUrl: string }
	| { kind: "error"; message: string }

/** Background → content script. */
export type ContentMessage =
	| { type: "read-post"; srcUrl?: string | undefined; linkUrl?: string | undefined }
	| { type: "show-toast"; state: ToastState }
	/** Reads the post this page shows, with no right-clicked element (a background-tab read). */
	| { type: "read-page" }

export type ReadPostResponse = ReaderResult

/** Content script (toast) → background. */
export type BackgroundMessage = { type: "move-item"; itemId: string; folderId: string | null }
export type MoveItemResponse = { ok: true; folderName: string } | { ok: false; message: string }
