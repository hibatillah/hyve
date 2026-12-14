import type { Platform } from "@hyve/contracts"

export type SocialPlatform = Exclude<Platform, "web">

/** Where each site reader runs, and the image hosts the background may download from. */
export const sites: Record<
	SocialPlatform,
	{ pageMatches: string[]; imageHosts: string[]; contentScript: string }
> = {
	x: {
		pageMatches: ["https://x.com/*", "https://twitter.com/*", "https://mobile.x.com/*"],
		imageHosts: ["https://pbs.twimg.com/*"],
		contentScript: "content-x.js",
	},
	instagram: {
		pageMatches: ["https://www.instagram.com/*", "https://instagram.com/*"],
		imageHosts: ["https://*.cdninstagram.com/*", "https://*.fbcdn.net/*"],
		contentScript: "content-instagram.js",
	},
	tiktok: {
		pageMatches: ["https://www.tiktok.com/*", "https://tiktok.com/*"],
		imageHosts: [
			"https://*.tiktokcdn.com/*",
			"https://*.tiktokcdn-us.com/*",
			"https://*.tiktokcdn-eu.com/*",
			"https://*.ibyteimg.com/*",
		],
		contentScript: "content-tiktok.js",
	},
}

export function platformOfHost(host: string): SocialPlatform | null {
	const bare = host.toLowerCase().replace(/^(www\.|mobile\.|m\.)/, "")
	if (bare === "x.com" || bare === "twitter.com") return "x"
	if (bare === "instagram.com") return "instagram"
	if (bare === "tiktok.com") return "tiktok"
	return null
}

/** The link that opens one image of a post: /photo/N on X, ?img_index=N on Instagram. */
export function imageLinkFor(
	platform: SocialPlatform,
	post_url: string,
	image_index: number,
): string {
	const url = new URL(post_url)
	url.search = ""
	url.hash = ""
	if (platform === "x") {
		url.pathname = url.pathname.replace(/\/(photo|video)\/\d+\/?$/, "")
		return image_index > 0 ? `${url}/photo/${image_index}` : url.toString()
	}
	if (platform === "instagram" && image_index > 0)
		url.searchParams.set("img_index", String(image_index))
	return url.toString()
}
