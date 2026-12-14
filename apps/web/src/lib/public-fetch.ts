import { lookup } from "node:dns/promises"
import { isIP } from "node:net"

export class BlockedAddressError extends Error {
	constructor(host: string) {
		super(`Refusing to fetch a private or local address: ${host}`)
		this.name = "BlockedAddressError"
	}
}

export class FetchLimitError extends Error {
	constructor(message: string) {
		super(message)
		this.name = "FetchLimitError"
	}
}

export type PublicFetchOptions = {
	timeoutMs: number
	maxBytes: number
	/** Only tests turn this on, to reach a local server. */
	allowPrivateNetwork?: boolean
	accept?: string
}

export type PublicFetchResult = {
	finalUrl: string
	contentType: string
	body: Uint8Array
}

const max_redirects = 4

/** True for loopback, private, link-local, carrier-grade NAT, multicast and reserved ranges. */
export function isPrivateAddress(address: string): boolean {
	const version = isIP(address)
	if (version === 4) {
		const [a = 0, b = 0] = address.split(".").map(Number)
		return (
			a === 0 ||
			a === 10 ||
			a === 127 ||
			(a === 100 && b >= 64 && b <= 127) ||
			(a === 169 && b === 254) ||
			(a === 172 && b >= 16 && b <= 31) ||
			(a === 192 && b === 168) ||
			(a === 198 && (b === 18 || b === 19)) ||
			a >= 224
		)
	}
	if (version === 6) {
		const lower = address.toLowerCase()
		const mapped = /^::ffff:(\d+\.\d+\.\d+\.\d+)$/.exec(lower)
		if (mapped) return isPrivateAddress(mapped[1]!)
		return (
			lower === "::" ||
			lower === "::1" ||
			lower.startsWith("fc") ||
			lower.startsWith("fd") ||
			lower.startsWith("fe8") ||
			lower.startsWith("fe9") ||
			lower.startsWith("fea") ||
			lower.startsWith("feb") ||
			lower.startsWith("ff")
		)
	}
	return true
}

async function assertPublicHost(hostname: string): Promise<void> {
	const host = hostname.replace(/^\[|\]$/g, "")
	if (host === "localhost" || host.endsWith(".localhost") || host.endsWith(".internal")) {
		throw new BlockedAddressError(host)
	}
	const addresses = isIP(host) ? [{ address: host }] : await lookup(host, { all: true })
	if (addresses.length === 0 || addresses.some(({ address }) => isPrivateAddress(address))) {
		throw new BlockedAddressError(host)
	}
}

/**
 * Fetches a URL a user pasted: http(s) only, every redirect hop checked against private
 * addresses, a hard timeout and a byte cap. DNS is checked before each hop, not pinned.
 */
export async function publicFetch(
	input: string,
	options: PublicFetchOptions,
): Promise<PublicFetchResult> {
	const signal = AbortSignal.timeout(options.timeoutMs)
	let current = new URL(input)

	for (let hop = 0; hop <= max_redirects; hop++) {
		if (current.protocol !== "http:" && current.protocol !== "https:") {
			throw new BlockedAddressError(current.protocol)
		}
		if (!options.allowPrivateNetwork) await assertPublicHost(current.hostname)

		const response = await fetch(current, {
			redirect: "manual",
			signal,
			headers: {
				accept: options.accept ?? "*/*",
				"user-agent": "Mozilla/5.0 (compatible; HyveBot/1.0; link preview)",
			},
		})

		const location = response.headers.get("location")
		if (response.status >= 300 && response.status < 400 && location) {
			await response.body?.cancel()
			current = new URL(location, current)
			continue
		}
		if (!response.ok) {
			await response.body?.cancel()
			throw new FetchLimitError(`Fetch failed with status ${response.status}`)
		}

		const declared_length = Number(response.headers.get("content-length") ?? 0)
		if (declared_length > options.maxBytes) {
			await response.body?.cancel()
			throw new FetchLimitError(`Response is larger than ${options.maxBytes} bytes`)
		}

		return {
			finalUrl: current.toString(),
			contentType: response.headers.get("content-type") ?? "",
			body: await readCapped(response, options.maxBytes),
		}
	}
	throw new FetchLimitError("Too many redirects")
}

async function readCapped(response: Response, max_bytes: number): Promise<Uint8Array> {
	if (!response.body) return new Uint8Array()
	const chunks: Uint8Array[] = []
	let total = 0
	for await (const chunk of response.body) {
		total += chunk.byteLength
		if (total > max_bytes) {
			await response.body.cancel()
			throw new FetchLimitError(`Response is larger than ${max_bytes} bytes`)
		}
		chunks.push(chunk)
	}
	const body = new Uint8Array(total)
	let offset = 0
	for (const chunk of chunks) {
		body.set(chunk, offset)
		offset += chunk.byteLength
	}
	return body
}
