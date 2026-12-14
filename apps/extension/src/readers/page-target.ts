import type { SocialPlatform } from "../sites"

/**
 * The element a reader starts from when a post's own page is read without a right-click (a link
 * pasted in Hyve). On X the post is the tweet that links to the page's status id; the replies
 * below it are other tweets.
 */
export const pageTargets: Record<
	SocialPlatform,
	(document: Document, location: URL) => Element | null
> = {
	x: (document, location) => {
		const status_id = location.pathname.match(/\/status\/(\d+)/)?.[1]
		const tweets = [...document.querySelectorAll('article[data-testid="tweet"]')]
		const own = tweets.find((tweet) =>
			[...tweet.querySelectorAll("a[href]")].some((anchor) =>
				new RegExp(`/status/${status_id}(/|$)`).test(anchor.getAttribute("href") ?? ""),
			),
		)
		return own ?? tweets[0] ?? null
	},
	instagram: (document) =>
		document.querySelector("main article") ?? document.querySelector("article"),
	// The TikTok reader already falls back to the post page's main element.
	tiktok: () => null,
}
