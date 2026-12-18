import { z } from "zod"

import { platforms } from "./normalize-url"

const id = z.string().min(1).max(64)
const http_url = z.url({ protocol: /^https?$/ })

export const postKinds = ["single", "carousel", "video", "page"] as const
export type PostKind = (typeof postKinds)[number]

/** What a site reader in the extension gets from one post on the page. */
export const readPost = z.object({
	platform: z.enum(platforms),
	/** The post's own link; normalizeUrl() turns it into the canonical one. */
	url: http_url,
	/** Every image of the post, in order; empty for a post the reader could not see. */
	imageUrls: z.array(http_url).max(20),
	/** 1-based position of the clicked image in a carousel, 0 for a post with one image. */
	imageIndex: z.number().int().min(0).max(20),
	postKind: z.enum(postKinds),
	caption: z.string().max(5000).nullish(),
	authorHandle: z.string().max(100).nullish(),
	authorName: z.string().max(200).nullish(),
})
export type ReadPost = z.infer<typeof readPost>

/** The metadata part of POST /api/v1/items; the thumbnail travels as a separate file part. */
export const extensionSaveInput = z.object({
	post: readPost,
	folderId: id.nullish(),
	/** The original image the thumbnail was made from. */
	sourceImageUrl: http_url.nullish(),
})
export type ExtensionSaveInput = z.infer<typeof extensionSaveInput>

export const extensionSaveResult = z.object({
	status: z.enum(["saved", "already_saved", "preview_added"]),
	itemId: id,
	folderId: id.nullable(),
	folderName: z.string().nullable(),
})
export type ExtensionSaveResult = z.infer<typeof extensionSaveResult>

export const patchItemInput = z.object({ folderId: id.nullable() })

export const extensionErrorCodes = [
	"post_not_found",
	"image_not_found",
	"image_fetch_failed",
	"thumbnail_failed",
	"save_failed",
	"unexpected",
] as const

export const extensionErrorInput = z.object({
	host: z.string().min(1).max(253),
	pageUrl: http_url,
	selector: z.string().max(500).default(""),
	errorCode: z.enum(extensionErrorCodes),
	message: z.string().max(2000).default(""),
	extensionVersion: z.string().max(40),
})
export type ExtensionErrorInput = z.input<typeof extensionErrorInput>

/** Every /api/v1 error has this shape. */
export const apiError = z.object({ code: z.string(), message: z.string() })
export type ApiError = z.infer<typeof apiError>

/** Messages the Hyve web app sends to the extension through externally_connectable. */
export type ExtensionRequest =
	| { type: "ping" }
	/** Opens the post in a background tab and reads it with the site reader. */
	| { type: "read-link"; url: string }
	/** Downloads, thumbnails and uploads the picked images of a post read before. */
	| { type: "save-images"; post: ReadPost; imageIndexes: number[]; folderId: string | null }
	/** Starts or stops the background thumbnail sync for imported posts. */
	| { type: "sync"; enabled: boolean }
	| { type: "sync-status" }

export type ExtensionReadLinkResponse =
	| { post: ReadPost }
	| {
			error: {
				code: "read_failed" | "unsupported" | "signed_out"
				message: string
				/** The site reader's own failure, when it ran: reported to Settings › Browser extension. */
				reader?: { code: "post_not_found" | "image_not_found"; selector: string }
			}
	  }

export type ExtensionSaveImagesResponse =
	| { results: ExtensionSaveResult[]; failed: number }
	| { error: { code: "signed_out" | "save_failed"; message: string } }

export type ExtensionPingResponse = { ok: true; version: string }

export type ExtensionSyncStatus = {
	enabled: boolean
	lastRunAt: string | null
	lastError: string | null
}
