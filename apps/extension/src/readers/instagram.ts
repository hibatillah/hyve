import { absoluteUrl, bestImageSource, findContainer, textOf } from "./dom"
import { buildPost } from "./post-builder"
import type { Reader } from "./types"

const post_path = /^\/(?:[^/]+\/)?(?:p|reel|reels|tv)\/([\w-]+)/
const media_hosts = /(^|\.)(cdninstagram\.com|fbcdn\.net)$/

/** Reads an Instagram post from the feed card or post page. Selectors unconfirmed on the live site. */
export const readInstagram: Reader = (context) => {
	const on_post_page = post_path.test(context.location.pathname)
	const card =
		findContainer(context, "article") ??
		(on_post_page ? context.document.querySelector("main") : null)

	const post_link = [...(card?.querySelectorAll<HTMLAnchorElement>("a[href]") ?? [])]
		.map((anchor) => absoluteUrl(anchor.getAttribute("href"), context.location))
		.find((href) => href && post_path.test(new URL(href).pathname))
	const post_url =
		postUrl(post_link ?? null) ?? postUrl(on_post_page ? context.location.toString() : null)

	const media = [...(card?.querySelectorAll<HTMLImageElement>("img") ?? [])].filter((image) => {
		const alt = image.getAttribute("alt") ?? ""
		const source = bestImageSource(image, context.location)
		return (
			source !== null &&
			media_hosts.test(new URL(source).hostname) &&
			!/profile picture/i.test(alt) &&
			// Avatars render at 32 to 44 px; post media is much wider.
			Number(image.getAttribute("width") ?? 1000) > 100
		)
	})
	const images = media.map((image) => bestImageSource(image, context.location)!)
	const clicked = context.target?.closest("img")
	const clicked_position = clicked ? media.indexOf(clicked as HTMLImageElement) : -1
	const index_from_url = Number(context.location.searchParams.get("img_index") ?? "0")
	const video = card?.querySelector("video")
	const poster = absoluteUrl(video?.getAttribute("poster"), context.location)

	const author_link = [...(card?.querySelectorAll<HTMLAnchorElement>("header a[href]") ?? [])].find(
		(anchor) => /^\/[\w.]+\/?$/.test(anchor.getAttribute("href") ?? ""),
	)
	const handle = author_link?.getAttribute("href")?.replaceAll("/", "") ?? null

	return buildPost(context, {
		platform: "instagram",
		postUrl: post_url,
		onPostPage: post_url !== null && post_url === postUrl(context.location.toString()),
		images,
		videoPoster: images.length === 0 ? poster : null,
		clickedIndex:
			clicked_position >= 0
				? clicked_position + 1
				: on_post_page && index_from_url > 0
					? index_from_url
					: null,
		caption: textOf(card?.querySelector("h1")),
		authorHandle: handle,
		authorName: null,
		linkSelector: "article a[href*='/p/']",
		imageSelector: "article img",
		imageLink: (url, index) => `${url}?img_index=${index}`,
	})
}

/** https://www.instagram.com/p/{code}/ for posts, reels and tv. */
function postUrl(value: string | null): string | null {
	if (!value) return null
	const match = new URL(value).pathname.match(post_path)
	return match ? `https://www.instagram.com/p/${match[1]}/` : null
}
