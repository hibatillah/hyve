export type OpenGraph = {
	title: string | null
	description: string | null
	imageUrl: string | null
	siteName: string | null
}

// The parser scans by hand instead of with backtracking regexes, so a crafted page costs linear time.
const max_tag_length = 4_096
const max_title_length = 4_096
const attribute_name = /[a-zA-Z:_-]/
const space = /\s/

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
	for (const tag of metaTags(head)) {
		const attributes = readAttributes(tag)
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
		title: clean(values.get("og:title") ?? values.get("twitter:title") ?? titleText(head)),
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

/** Each `<meta ...>` tag up to max_tag_length long. One forward pass: `>` is searched again only past the last one found. */
function metaTags(head: string): string[] {
	const tags: string[] = []
	const lower = head.toLowerCase()
	let close = -1
	let start = lower.indexOf("<meta")
	while (start !== -1) {
		const after = lower[start + 5]
		if (after === undefined || !/[\s/>]/.test(after)) {
			start = lower.indexOf("<meta", start + 5)
			continue
		}
		if (close < start) close = lower.indexOf(">", start)
		if (close === -1) break
		if (close - start <= max_tag_length) tags.push(head.slice(start, close + 1))
		start = lower.indexOf("<meta", start + 5)
	}
	return tags
}

/** The attributes of one tag, read left to right in linear time. */
function readAttributes(tag: string): Map<string, string> {
	const attributes = new Map<string, string>()
	let index = 5
	while (index < tag.length) {
		if (!attribute_name.test(tag[index]!)) {
			index += 1
			continue
		}
		const name_start = index
		while (index < tag.length && attribute_name.test(tag[index]!)) index += 1
		const name = tag.slice(name_start, index).toLowerCase()
		while (index < tag.length && space.test(tag[index]!)) index += 1
		if (tag[index] !== "=") continue
		index += 1
		while (index < tag.length && space.test(tag[index]!)) index += 1
		const quote = tag[index]
		let value: string
		if (quote === '"' || quote === "'") {
			const end = tag.indexOf(quote, index + 1)
			if (end === -1) break
			value = tag.slice(index + 1, end)
			index = end + 1
		} else {
			const value_start = index
			while (index < tag.length && !/[\s"'>]/.test(tag[index]!)) index += 1
			value = tag.slice(value_start, index)
		}
		if (!attributes.has(name)) attributes.set(name, value)
	}
	return attributes
}

/** The text of the first `<title>`, if its closing tag comes within max_title_length. */
function titleText(head: string): string | undefined {
	const lower = head.toLowerCase()
	const open = lower.indexOf("<title")
	if (open === -1) return undefined
	const open_end = lower.indexOf(">", open)
	if (open_end === -1) return undefined
	const close = lower.indexOf("</title>", open_end)
	if (close === -1 || close - open_end > max_title_length) return undefined
	return head.slice(open_end + 1, close)
}
