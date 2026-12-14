import { absoluteUrl, bestImageSource, findContainer, textOf } from "./dom"
import { buildPost } from "./post-builder"
import type { Reader } from "./types"

const post_path = /^\/@([\w.-]+)\/(video|photo)\/(\d+)/
const container_selector = [
	'[data-e2e="recommend-list-item-container"]',
	'[data-e2e="user-post-item"]',
	'[data-e2e="search_top-item"]',
	'[data-e2e="browse-video"]',
].join(", ")
const media_hosts = /(^|\.)(tiktokcdn(-us|-eu)?\.com|ibyteimg\.com)$/

/** Reads a TikTok video or photo post. Selectors unconfirmed on the live site. */
export const readTikTok: Reader = (context) => {
	const on_post_page = post_path.test(context.location.pathname)
	const card =
		findContainer(context, container_selector) ??
		(on_post_page ? context.document.querySelector("main, #main-content-video_detail") : null)

	const link_href = [...(card?.querySelectorAll<HTMLAnchorElement>("a[href]") ?? [])]
		.map((anchor) => absoluteUrl(anchor.getAttribute("href"), context.location))
		.find((href) => href && post_path.test(new URL(href).pathname))
	const post_url =
		postUrl(link_href ?? null) ?? postUrl(on_post_page ? context.location.toString() : null)
	const is_photo_post = post_url?.includes("/photo/") ?? false

	const images = [...(card?.querySelectorAll<HTMLImageElement>("img") ?? [])]
		.map((image) => bestImageSource(image, context.location))
		.filter((url): url is string => url !== null && media_hosts.test(new URL(url).hostname))
		.filter((url) => !/avt|avatar/i.test(url))
	const video_poster =
		absoluteUrl(card?.querySelector("video")?.getAttribute("poster"), context.location) ??
		(is_photo_post ? null : (images[0] ?? null))

	const handle_text =
		textOf(
			card?.querySelector('[data-e2e="video-author-uniqueid"], [data-e2e="browse-username"]'),
		) ?? (post_url ? new URL(post_url).pathname.match(post_path)?.[1] : null)

	return buildPost(context, {
		platform: "tiktok",
		postUrl: post_url,
		onPostPage: post_url !== null && post_url === postUrl(context.location.toString()),
		images: is_photo_post ? images : [],
		videoPoster: video_poster,
		clickedIndex: null,
		caption: textOf(card?.querySelector('[data-e2e="video-desc"], [data-e2e="browse-video-desc"]')),
		authorHandle: handle_text ?? null,
		authorName: textOf(card?.querySelector('[data-e2e="video-author-nickname"]')),
		linkSelector: `${container_selector} a[href*="/video/"]`,
		imageSelector: `${container_selector} img`,
	})
}

/** https://www.tiktok.com/@{handle}/video/{id}, with the handle lowercased. */
function postUrl(value: string | null): string | null {
	if (!value) return null
	const match = new URL(value).pathname.match(post_path)
	return match ? `https://www.tiktok.com/@${match[1]!.toLowerCase()}/${match[2]}/${match[3]}` : null
}
