export const platforms = ["x", "instagram", "tiktok", "web"] as const
export type Platform = (typeof platforms)[number]

export type NormalizedUrl = {
	platform: Platform
	/** The identity used for dedupe: no tracking parameters and no image index. */
	canonical_url: string
	/** 1-based image of a carousel or X photo set; 0 when the link names no image. */
	image_index: number
}

export class InvalidUrlError extends Error {
	constructor(input: string) {
		super(`Not a valid http(s) link: ${input}`)
		this.name = "InvalidUrlError"
	}
}

const host_aliases: Record<string, string> = {
	"twitter.com": "x.com",
	"mobile.twitter.com": "x.com",
	"mobile.x.com": "x.com",
	"m.instagram.com": "instagram.com",
	"m.tiktok.com": "tiktok.com",
}

const tracking_parameters = new Set([
	"fbclid",
	"gclid",
	"dclid",
	"msclkid",
	"igsh",
	"igshid",
	"mc_cid",
	"mc_eid",
	"ref_src",
	"ref_url",
	"_hsenc",
	"_hsmi",
])

const instagram_post_path = /^\/(?:[^/]+\/)?(?:p|reel|reels|tv)\/([A-Za-z0-9_-]+)/
const x_status_path = /^\/(?:[^/]+|i(?:\/web)?)\/status\/(\d+)(?:\/(?:photo|video)\/(\d+))?/
const tiktok_post_path = /^\/@([^/]+)\/(video|photo)\/(\d+)/

/**
 * The only way to compare or store links. The same post reached through different
 * hosts, paths or share parameters gives the same canonical_url and image_index.
 */
export function normalizeUrl(input: string): NormalizedUrl {
	let parsed: URL
	try {
		parsed = new URL(input.trim())
	} catch {
		throw new InvalidUrlError(input)
	}
	if (parsed.protocol !== "http:" && parsed.protocol !== "https:") throw new InvalidUrlError(input)

	let host = parsed.hostname.toLowerCase().replace(/^www\./, "")
	host = host_aliases[host] ?? host
	const image_index_parameter = readPositiveInteger(parsed.searchParams.get("img_index"))

	if (host === "instagram.com") {
		const match = instagram_post_path.exec(parsed.pathname)
		if (match) {
			return {
				platform: "instagram",
				canonical_url: `https://instagram.com/p/${match[1]}/`,
				image_index: image_index_parameter,
			}
		}
	}

	if (host === "x.com") {
		const match = x_status_path.exec(parsed.pathname)
		if (match) {
			return {
				platform: "x",
				canonical_url: `https://x.com/i/status/${match[1]}`,
				image_index: readPositiveInteger(match[2] ?? null) || image_index_parameter,
			}
		}
	}

	if (host === "tiktok.com") {
		const match = tiktok_post_path.exec(parsed.pathname)
		if (match) {
			return {
				platform: "tiktok",
				canonical_url: `https://tiktok.com/@${match[1]!.toLowerCase()}/${match[2]}/${match[3]}`,
				image_index: image_index_parameter,
			}
		}
	}

	const query = new URLSearchParams()
	const kept = [...parsed.searchParams].filter(([name]) => !isTrackingParameter(name, host))
	kept.sort(([first], [second]) => first.localeCompare(second))
	for (const [name, value] of kept) query.append(name, value)
	const search = query.size > 0 ? `?${query}` : ""
	const port = parsed.port ? `:${parsed.port}` : ""

	return {
		platform: platformOfHost(host),
		canonical_url: `${parsed.protocol}//${host}${port}${parsed.pathname}${search}`,
		image_index: image_index_parameter,
	}
}

function isTrackingParameter(name: string, host: string): boolean {
	const lower = name.toLowerCase()
	if (lower.startsWith("utm_") || tracking_parameters.has(lower) || lower === "img_index")
		return true
	if (host === "x.com") return lower === "s" || lower === "t"
	if (host.endsWith("youtube.com") || host === "youtu.be" || host.endsWith("spotify.com")) {
		return lower === "si" || lower === "feature"
	}
	return false
}

function platformOfHost(host: string): Platform {
	if (host === "x.com") return "x"
	if (host === "instagram.com") return "instagram"
	if (host === "tiktok.com" || host.endsWith(".tiktok.com")) return "tiktok"
	return "web"
}

function readPositiveInteger(value: string | null): number {
	if (!value || !/^\d+$/.test(value)) return 0
	return Number(value)
}
