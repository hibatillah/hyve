import { absoluteUrl, bestImageSource, findContainer, textOf } from "./dom"
import { buildPost } from "./post-builder"
import type { Reader } from "./types"

const tweet_selector = 'article[data-testid="tweet"]'
const photo_selector = '[data-testid="tweetPhoto"] img'
const status_path = /^\/[^/]+\/status\/(\d+)/

/** Reads a post on X from the tweet that was right-clicked. Selectors unconfirmed on the live site. */
export const readX: Reader = (context) => {
	const tweet = findContainer(context, tweet_selector)
	const scope = tweet ?? context.document
	const status_link = tweet
		? [...tweet.querySelectorAll("time")].map((time) => time.closest("a")).find(Boolean)
		: null
	const status_href = absoluteUrl(status_link?.getAttribute("href"), context.location)
	const post_url = statusUrl(status_href) ?? statusUrl(context.location.toString())

	const photos = tweet
		? [...scope.querySelectorAll<HTMLImageElement>(photo_selector)]
				.map((image) => bestImageSource(image, context.location))
				.filter((url): url is string => url?.includes("pbs.twimg.com/media/") ?? false)
		: []
	const video = tweet?.querySelector("video")
	const poster = absoluteUrl(video?.getAttribute("poster"), context.location)

	const photo_link = context.target?.closest('a[href*="/photo/"]')?.getAttribute("href")
	const photo_number = photo_link?.match(/\/photo\/(\d+)/)?.[1]

	const name_block = tweet?.querySelector('[data-testid="User-Name"]')
	const name_texts = [...(name_block?.querySelectorAll("span") ?? [])]
		.map((span) => span.textContent?.trim() ?? "")
		.filter(Boolean)
	const handle =
		name_texts.find((text) => text.startsWith("@")) ??
		(post_url ? new URL(status_href ?? post_url).pathname.split("/")[1] : null)

	return buildPost(context, {
		platform: "x",
		postUrl: post_url,
		onPostPage: post_url !== null && post_url === statusUrl(context.location.toString()),
		images: photos,
		videoPoster: poster,
		clickedIndex: photo_number ? Number(photo_number) : null,
		caption: textOf(tweet?.querySelector('[data-testid="tweetText"]')),
		authorHandle: handle ?? null,
		authorName: name_texts.find((text) => !text.startsWith("@") && text !== "·") ?? null,
		linkSelector: `${tweet_selector} a:has(time)`,
		imageSelector: photo_selector,
		imageLink: (url, index) => `${url}/photo/${index}`,
	})
}

/** https://x.com/{user}/status/{id}, without /photo/N or query. */
function statusUrl(value: string | null): string | null {
	if (!value) return null
	const url = new URL(value)
	const match = url.pathname.match(status_path)
	return match ? `https://x.com${match[0]}` : null
}
