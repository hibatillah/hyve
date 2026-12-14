import { type ImportedPost, InvalidUrlError, normalizeUrl } from "@hyve/contracts"

/**
 * Parses Instagram's data export (your_instagram_activity/saved/). The export's exact field names
 * have changed between versions, so the parser looks for shapes rather than fixed keys: an entry
 * is a post when it holds an instagram.com /p/, /reel/ or /tv/ link.
 */

const post_link = /^https?:\/\/(www\.)?instagram\.com\/(?:[^/]+\/)?(p|reel|reels|tv)\/[\w-]+/i

/**
 * Instagram writes UTF-8 text as if it were Latin-1 ("Ã©" for "é"). Reading the characters back
 * as bytes and decoding them as UTF-8 repairs it; text that was fine is returned as it is.
 */
export function fixMojibake(value: string): string {
	if (![...value].some((character) => character.charCodeAt(0) > 0x7f)) return value
	if ([...value].some((character) => character.charCodeAt(0) > 0xff)) return value
	try {
		const bytes = Uint8Array.from([...value].map((character) => character.charCodeAt(0)))
		return new TextDecoder("utf-8", { fatal: true }).decode(bytes)
	} catch {
		return value
	}
}

type Json = null | boolean | number | string | Json[] | { [key: string]: Json }

/** The first array of objects in the file, such as saved_saved_media or saved_saved_collections. */
function entriesOf(json: Json): { [key: string]: Json }[] {
	if (Array.isArray(json)) return json.filter(isObject)
	if (isObject(json)) {
		for (const value of Object.values(json)) {
			const found = entriesOf(value)
			if (found.length > 0) return found
		}
	}
	return []
}

function isObject(value: Json): value is { [key: string]: Json } {
	return typeof value === "object" && value !== null && !Array.isArray(value)
}

/** Every [path, value] pair inside an entry, however deep; the path joins the keys ("Caption.value"). */
function leaves(json: Json, path = ""): [string, Json][] {
	if (Array.isArray(json)) return json.flatMap((value) => leaves(value, path))
	if (isObject(json)) {
		return Object.entries(json).flatMap(([key, value]) =>
			leaves(value, path ? `${path}.${key}` : key),
		)
	}
	return [[path, json]]
}

function postLinksIn(entry: Json): string[] {
	return leaves(entry)
		.map(([, value]) => value)
		.filter((value): value is string => typeof value === "string" && post_link.test(value))
}

function captionOf(entry: Json): string | null {
	const pair = leaves(entry).find(
		([key, value]) => /caption|text/i.test(key) && typeof value === "string" && value.trim(),
	)
	return pair ? fixMojibake(String(pair[1])).trim() : null
}

function hashtagsOf(entry: Json, caption: string | null): string[] {
	const listed = leaves(entry)
		.filter(([key, value]) => /hashtag/i.test(key) && typeof value === "string")
		.flatMap(([, value]) => String(value).split(/[\s,]+/))
	const written = [...(caption?.matchAll(/#([\p{L}\p{N}_]+)/gu) ?? [])].map((match) => match[1]!)
	return [
		...new Set(
			[...listed, ...written].map((tag) => fixMojibake(tag).replace(/^#/, "").toLowerCase()),
		),
	]
		.filter(Boolean)
		.slice(0, 60)
}

function savedAtOf(entry: Json): string | null {
	const timestamp = leaves(entry).find(
		([key, value]) => /timestamp|time/i.test(key) && typeof value === "number" && value > 0,
	)?.[1] as number | undefined
	if (!timestamp) return null
	// Seconds since 1970 in the export; milliseconds tolerated.
	return new Date(timestamp > 1e12 ? timestamp : timestamp * 1000).toISOString()
}

/** A collection header's name: its "Name" text, or else the first plain text that is not a link. */
function collectionNameOf(entry: Json): string | null {
	const texts = leaves(entry).filter(
		([, value]) => typeof value === "string" && value.trim() && !/^https?:/.test(value),
	)
	const pair =
		texts.find(([path]) => /name/i.test(path)) ?? texts.find(([path]) => !/^title$/i.test(path))
	return pair ? fixMojibake(String(pair[1])).trim() : null
}

/** saved_posts.json: one entry per saved post, newest first. */
export function parseSavedPosts(json: unknown): ImportedPost[] {
	return entriesOf(json as Json).flatMap((entry) => {
		const url = postLinksIn(entry)[0]
		if (!url) return []
		const caption = captionOf(entry)
		return [
			{
				url,
				caption,
				hashtags: hashtagsOf(entry, caption),
				savedAt: savedAtOf(entry),
				collections: [],
			},
		]
	})
}

/**
 * saved_collections.json: a header entry names a collection, and the post entries after it belong
 * to it, until the next header. Returns each collection's post links, in export order.
 */
export function parseSavedCollections(json: unknown): Map<string, string[]> {
	const collections = new Map<string, string[]>()
	let current: string | null = null
	for (const entry of entriesOf(json as Json)) {
		const links = postLinksIn(entry)
		if (links.length === 0) {
			current = collectionNameOf(entry)
			if (current && !collections.has(current)) collections.set(current, [])
			continue
		}
		if (current) collections.get(current)!.push(...links)
	}
	return collections
}

function canonical(url: string): string | null {
	try {
		return normalizeUrl(url).canonical_url
	} catch (error) {
		if (error instanceof InvalidUrlError) return null
		throw error
	}
}

/**
 * Puts the two files together: one post per canonical link (a /p/ and a /reel/ of the same code
 * are one post), with the collections it is in, in the order the collections file lists them.
 */
export function combineExport(
	posts: ImportedPost[],
	collections: Map<string, string[]>,
): ImportedPost[] {
	const collections_of = new Map<string, string[]>()
	for (const [name, links] of collections) {
		for (const link of links) {
			const key = canonical(link)
			if (!key) continue
			const names = collections_of.get(key) ?? []
			if (!names.includes(name)) names.push(name)
			collections_of.set(key, names)
		}
	}
	const by_link = new Map<string, ImportedPost>()
	for (const post of posts) {
		const key = canonical(post.url)
		if (!key || by_link.has(key)) continue
		by_link.set(key, { ...post, collections: collections_of.get(key) ?? [] })
	}
	// Posts only in a collection, missing from saved_posts.json, are still imported.
	for (const [key, names] of collections_of) {
		if (!by_link.has(key)) {
			by_link.set(key, { url: key, caption: null, hashtags: [], savedAt: null, collections: names })
		}
	}
	return [...by_link.values()]
}

/** Splits posts into request bodies of at most 200 posts and about 3.5 MB (Vercel caps at 4.5 MB). */
export function chunkPosts(
	posts: ImportedPost[],
	max_posts = 200,
	max_bytes = 3_500_000,
): ImportedPost[][] {
	const encoder = new TextEncoder()
	const chunks: ImportedPost[][] = []
	let current: ImportedPost[] = []
	let bytes = 0
	for (const post of posts) {
		const size = encoder.encode(JSON.stringify(post)).length + 1
		if (current.length > 0 && (current.length >= max_posts || bytes + size > max_bytes)) {
			chunks.push(current)
			current = []
			bytes = 0
		}
		current.push(post)
		bytes += size
	}
	if (current.length > 0) chunks.push(current)
	return chunks
}
