import type { Platform, PostKind } from "@hyve/contracts"

import { absoluteUrl, metaContent, unique } from "./dom"
import type { ReaderContext, ReaderResult } from "./types"

export type PostParts = {
	platform: Exclude<Platform, "web">
	postUrl: string | null
	/** The page itself is this post, so its Open Graph tags describe it. */
	onPostPage: boolean
	images: string[]
	videoPoster: string | null
	clickedIndex: number | null
	caption: string | null
	authorHandle: string | null
	authorName: string | null
	/** Selector reported when no post link is found. */
	linkSelector: string
	/** Selector reported when no image is found. */
	imageSelector: string
	/** Builds the link that opens the chosen image, such as /photo/2 on X. */
	imageLink?: (post_url: string, image_index: number) => string
}

/**
 * Turns what a reader found into a post. On a post's own page the Open Graph tags fill in what
 * the page layout hid, and the right-clicked image is used when the post's images are not found.
 */
export function buildPost(context: ReaderContext, parts: PostParts): ReaderResult {
	const post_url = parts.postUrl
	if (!post_url) {
		return failure("post_not_found", parts.linkSelector, "No link to the post was found")
	}
	const clicked_image = absoluteUrl(context.srcUrl, context.location)
	const on_post_page = parts.onPostPage
	const og_image = on_post_page
		? absoluteUrl(metaContent(context.document, "og:image"), context.location)
		: null

	let images = unique(parts.images)
	if (images.length === 0 && parts.videoPoster) images = [parts.videoPoster]
	if (images.length === 0 && clicked_image?.startsWith("http")) images = [clicked_image]
	if (images.length === 0 && og_image) images = [og_image]
	if (images.length === 0) {
		return failure("image_not_found", parts.imageSelector, "No image was found in the post")
	}

	const is_video = parts.videoPoster !== null && parts.images.length === 0
	const kind: PostKind = is_video ? "video" : images.length > 1 ? "carousel" : "single"
	let image_index = 0
	if (kind === "carousel") {
		const by_click = clicked_image ? images.indexOf(clicked_image) + 1 : 0
		image_index = clampIndex(parts.clickedIndex ?? (by_click || 1), images.length)
	}
	const url =
		kind === "carousel" && parts.imageLink ? parts.imageLink(post_url, image_index) : post_url
	const caption =
		parts.caption ?? (on_post_page ? metaContent(context.document, "og:description") : null)

	return {
		post: {
			platform: parts.platform,
			url,
			imageUrls: images.slice(0, 20),
			imageIndex: image_index,
			postKind: kind,
			caption: caption?.slice(0, 5000) ?? null,
			authorHandle: parts.authorHandle?.replace(/^@/, "").slice(0, 100) ?? null,
			authorName: parts.authorName?.slice(0, 200) ?? null,
		},
	}
}

function clampIndex(index: number, count: number): number {
	return Math.min(Math.max(index, 1), Math.min(count, 20))
}

export function failure(
	code: "post_not_found" | "image_not_found",
	selector: string,
	message: string,
): ReaderResult {
	return { error: { code, selector, message } }
}
