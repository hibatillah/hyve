/** The post's picture from its page: og:image, with HTML entities decoded. */
export function ogImageFrom(html: string): string | null {
	const tag =
		html.match(/<meta[^>]+property=["']og:image["'][^>]*>/i)?.[0] ??
		html.match(/<meta[^>]+content=["'][^"']+["'][^>]+property=["']og:image["'][^>]*>/i)?.[0]
	const content = tag?.match(/content=["']([^"']+)["']/i)?.[1]
	if (!content) return null
	return content
		.replaceAll("&amp;", "&")
		.replaceAll("&quot;", '"')
		.replaceAll("&#x2F;", "/")
		.replaceAll("&#39;", "'")
}
