import { parseOpenGraph } from "@/lib/open-graph"
import { BlockedAddressError, publicFetch } from "@/lib/public-fetch"
import { makeThumbnail, type Thumbnail } from "@/lib/thumbnail"

export type LinkPreview = {
	title: string | null
	excerpt: string | null
	siteName: string | null
	sourceImageUrl: string | null
	thumbnail: Thumbnail | null
}

export type LinkPreviewer = (url: string) => Promise<LinkPreview>

export type LinkPreviewOptions = {
	pageTimeoutMs?: number
	imageTimeoutMs?: number
	allowPrivateNetwork?: boolean
}

const empty_preview: LinkPreview = {
	title: null,
	excerpt: null,
	siteName: null,
	sourceImageUrl: null,
	thumbnail: null,
}

/**
 * Reads a page's Open Graph tags and turns og:image into a thumbnail. A slow or broken page
 * still gives a preview without a thumbnail; only a private address is refused outright.
 */
export function createLinkPreviewer(options: LinkPreviewOptions = {}): LinkPreviewer {
	const page_timeout = options.pageTimeoutMs ?? 5_000
	const image_timeout = options.imageTimeoutMs ?? 5_000

	return async (url) => {
		let page
		try {
			page = await publicFetch(url, {
				timeoutMs: page_timeout,
				maxBytes: 2_000_000,
				accept: "text/html,application/xhtml+xml",
				allowPrivateNetwork: options.allowPrivateNetwork,
			})
		} catch (error) {
			if (error instanceof BlockedAddressError) throw error
			return empty_preview
		}

		if (page.contentType.startsWith("image/")) {
			return {
				...empty_preview,
				sourceImageUrl: page.finalUrl,
				thumbnail: await makeThumbnail(page.body).catch(() => null),
			}
		}
		if (!page.contentType.includes("html")) return empty_preview

		const graph = parseOpenGraph(new TextDecoder().decode(page.body), page.finalUrl)
		const preview: LinkPreview = {
			title: graph.title,
			excerpt: graph.description,
			siteName: graph.siteName,
			sourceImageUrl: graph.imageUrl,
			thumbnail: null,
		}
		if (!graph.imageUrl) return preview

		try {
			const image = await publicFetch(graph.imageUrl, {
				timeoutMs: image_timeout,
				maxBytes: 15_000_000,
				accept: "image/*",
				allowPrivateNetwork: options.allowPrivateNetwork,
			})
			return { ...preview, thumbnail: await makeThumbnail(image.body) }
		} catch {
			return preview
		}
	}
}
