import type { ReaderContext } from "./types"

/** Absolute http(s) URL, or null. */
export function absoluteUrl(value: string | null | undefined, base: URL): string | null {
	if (!value) return null
	try {
		const url = new URL(value, base)
		return url.protocol === "https:" || url.protocol === "http:" ? url.toString() : null
	} catch {
		return null
	}
}

/** The largest candidate in a srcset, or the src. */
export function bestImageSource(image: HTMLImageElement, base: URL): string | null {
	const candidates = (image.getAttribute("srcset") ?? "")
		.split(",")
		.map((part) => part.trim().split(/\s+/))
		.filter((parts) => parts[0])
		.map(([url, size]) => ({ url: url!, width: Number.parseInt(size ?? "0", 10) || 0 }))
		.sort((left, right) => right.width - left.width)
	return absoluteUrl(candidates[0]?.url ?? image.getAttribute("src"), base)
}

export function metaContent(document: Document, property: string): string | null {
	const element = document.querySelector(`meta[property="${property}"], meta[name="${property}"]`)
	return element?.getAttribute("content")?.trim() || null
}

/** Closest ancestor of the clicked element that matches, falling back to the only match on a post page. */
export function findContainer(context: ReaderContext, selector: string): Element | null {
	const closest = context.target?.closest(selector)
	if (closest) return closest
	const all = context.document.querySelectorAll(selector)
	return all.length === 1 ? all[0]! : null
}

export function textOf(element: Element | null | undefined): string | null {
	const text = (element as HTMLElement | null | undefined)?.innerText ?? element?.textContent
	return text?.replace(/\s+\n/g, "\n").trim() || null
}

export function unique<T>(values: (T | null | undefined)[]): T[] {
	return [...new Set(values.filter((value): value is T => value != null))]
}
