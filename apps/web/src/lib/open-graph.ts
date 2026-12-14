export type OpenGraph = {
	title: string | null
	description: string | null
	imageUrl: string | null
	siteName: string | null
}

const meta_tag = /<meta\b[^>]*>/gi
const attribute = /([a-zA-Z:_-]+)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+))/g
const title_tag = /<title\b[^>]*>([\s\S]*?)<\/title>/i

const named_entities: Record<string, string> = {
	amp: "&",
	lt: "<",
	gt: ">",
	quot: '"',
	apos: "'",
	nbsp: " ",
}

export function decodeEntities(value: string): string {
	return value.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi, (whole, entity: string) => {
		if (entity[0] === "#") {
			const code =
				entity[1]?.toLowerCase() === "x"
					? Number.parseInt(entity.slice(2), 16)
					: Number.parseInt(entity.slice(1), 10)
			return Number.isFinite(code) && code > 0 && code <= 0x10ffff
				? String.fromCodePoint(code)
				: whole
		}
		return named_entities[entity.toLowerCase()] ?? whole
	})
}

function clean(value: string | undefined): string | null {
	if (!value) return null
	const text = decodeEntities(value).replace(/\s+/g, " ").trim()
	return text.length > 0 ? text : null
}

/** Reads Open Graph and Twitter card tags, with <title> and meta description as fallbacks. */
export function parseOpenGraph(html: string, page_url: string): OpenGraph {
	const head = html.slice(0, 500_000)
	const values = new Map<string, string>()
	for (const [tag] of head.matchAll(meta_tag)) {
		const attributes = new Map<string, string>()
		for (const match of tag.matchAll(attribute)) {
			attributes.set(match[1]!.toLowerCase(), match[2] ?? match[3] ?? match[4] ?? "")
		}
		const key = (attributes.get("property") ?? attributes.get("name"))?.toLowerCase()
		const content = attributes.get("content")
		if (key && content !== undefined && !values.has(key)) values.set(key, content)
	}

	const image = clean(
		values.get("og:image:secure_url") ??
			values.get("og:image") ??
			values.get("og:image:url") ??
			values.get("twitter:image") ??
			values.get("twitter:image:src"),
	)

	return {
		title: clean(
			values.get("og:title") ?? values.get("twitter:title") ?? title_tag.exec(head)?.[1],
		),
		description: clean(
			values.get("og:description") ??
				values.get("twitter:description") ??
				values.get("description"),
		),
		imageUrl: image ? resolveUrl(image, page_url) : null,
		siteName: clean(values.get("og:site_name")),
	}
}

function resolveUrl(value: string, base: string): string | null {
	try {
		const resolved = new URL(value, base)
		return resolved.protocol === "http:" || resolved.protocol === "https:"
			? resolved.toString()
			: null
	} catch {
		return null
	}
}
