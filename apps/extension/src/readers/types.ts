import type { ExtensionErrorInput, ReadPost } from "@hyve/contracts"

/** What a reader sees: the element right-clicked and what Chrome reported about the click. */
export type ReaderContext = {
	target: Element | null
	document: Document
	location: URL
	/** The src of the right-clicked image or video, from contextMenus. */
	srcUrl?: string | undefined
	/** The href of the right-clicked link, from contextMenus. */
	linkUrl?: string | undefined
}

export type ReaderFailure = {
	error: {
		code: ExtensionErrorInput["errorCode"]
		/** The selector that found nothing, so an error report says which rule broke. */
		selector: string
		message: string
	}
}

export type ReaderResult = { post: ReadPost } | ReaderFailure

export type Reader = (context: ReaderContext) => ReaderResult
