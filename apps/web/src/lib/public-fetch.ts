import { lookup as dns_lookup } from "node:dns/promises"
import http from "node:http"
import https from "node:https"
import type { LookupFunction } from "node:net"
import { isIP } from "node:net"
import type { Readable } from "node:stream"
import zlib from "node:zlib"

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

export type ResolvedAddress = { address: string; family: number }

export type PublicFetchOptions = {
	timeoutMs: number
	maxBytes: number
	/** Only tests turn this on, to reach a local server. */
	allowPrivateNetwork?: boolean
	accept?: string
	/** Resolves a hostname to its addresses; tests swap it to simulate DNS. */
	resolve?: (hostname: string) => Promise<ResolvedAddress[]>
}

export type PublicFetchResult = {
	finalUrl: string
	contentType: string
	body: Uint8Array
}

const max_redirects = 4

function ipv4Bytes(address: string): number[] {
	return address.split(".").map(Number)
}

function isPrivateIpv4([a = 0, b = 0]: number[]): boolean {
	return (
		a === 0 ||
		a === 10 ||
		a === 127 ||
		(a === 100 && b >= 64 && b <= 127) ||
		(a === 169 && b === 254) ||
		(a === 172 && b >= 16 && b <= 31) ||
		(a === 192 && b === 168) ||
		(a === 192 && b === 0) ||
		(a === 198 && (b === 18 || b === 19)) ||
		a >= 224
	)
}

/** The eight 16-bit groups of an IPv6 address, with `::` expanded and a dotted IPv4 tail split. */
function ipv6Groups(address: string): number[] {
	let text = address.toLowerCase().replace(/%.*$/, "")
	const dotted_tail = /(\d+\.\d+\.\d+\.\d+)$/.exec(text)
	if (dotted_tail) {
		const [a = 0, b = 0, c = 0, d = 0] = ipv4Bytes(dotted_tail[1]!)
		text = `${text.slice(0, -dotted_tail[1]!.length)}${((a << 8) | b).toString(16)}:${((c << 8) | d).toString(16)}`
	}
	const [head = "", tail] = text.split("::")
	const head_groups = head ? head.split(":") : []
	const tail_groups = tail ? tail.split(":") : []
	const missing = 8 - head_groups.length - tail_groups.length
	const groups =
		tail === undefined ? head_groups : [...head_groups, ...Array(missing).fill("0"), ...tail_groups]
	return groups.map((group) => Number.parseInt(group || "0", 16))
}

function embeddedIpv4(high: number, low: number): number[] {
	return [high >> 8, high & 0xff, low >> 8, low & 0xff]
}

/**
 * True for loopback, private, link-local, carrier-grade NAT, multicast and reserved ranges, and for
 * IPv6 forms that embed such an IPv4 address (mapped, compatible, NAT64, 6to4) in any notation.
 */
export function isPrivateAddress(address: string): boolean {
	const version = isIP(address)
	if (version === 4) return isPrivateIpv4(ipv4Bytes(address))
	if (version !== 6) return true

	const groups = ipv6Groups(address)
	const [g0 = 0, g1 = 0, g2 = 0, g3 = 0, g4 = 0, g5 = 0, g6 = 0, g7 = 0] = groups
	const first_five_zero = g0 === 0 && g1 === 0 && g2 === 0 && g3 === 0 && g4 === 0
	// ::ffff:a.b.c.d (mapped) and ::a.b.c.d (compatible, which also covers :: and ::1).
	if (first_five_zero && (g5 === 0xffff || g5 === 0)) return isPrivateIpv4(embeddedIpv4(g6, g7))
	// 64:ff9b::/96 (NAT64).
	if (g0 === 0x64 && g1 === 0xff9b && g2 === 0 && g3 === 0 && g4 === 0 && g5 === 0) {
		return isPrivateIpv4(embeddedIpv4(g6, g7))
	}
	// 2002::/16 (6to4) carries the IPv4 address in groups 1 and 2.
	if (g0 === 0x2002) return isPrivateIpv4(embeddedIpv4(g1, g2))
	return (
		(g0 & 0xfe00) === 0xfc00 || // fc00::/7 unique local
		(g0 & 0xffc0) === 0xfe80 || // fe80::/10 link-local
		(g0 & 0xffc0) === 0xfec0 || // fec0::/10 site-local
		(g0 & 0xff00) === 0xff00 || // ff00::/8 multicast
		(g0 === 0x2001 && g1 === 0x0db8) || // documentation
		(g0 === 0x2001 && g1 === 0) || // Teredo, which tunnels to an IPv4 address
		(g0 === 0x0100 && g1 === 0 && g2 === 0 && g3 === 0) // discard prefix
	)
}

async function systemResolve(hostname: string): Promise<ResolvedAddress[]> {
	return dns_lookup(hostname, { all: true })
}

function assertAllowedName(host: string): void {
	if (host === "localhost" || host.endsWith(".localhost") || host.endsWith(".internal")) {
		throw new BlockedAddressError(host)
	}
}

/**
 * A socket lookup that resolves once, refuses private addresses, and hands the socket the address it
 * checked, so DNS cannot answer differently between the check and the connect.
 */
function guardedLookup(options: PublicFetchOptions): LookupFunction {
	const resolve = options.resolve ?? systemResolve
	return (hostname, lookup_options, callback) => {
		resolve(hostname).then(
			(addresses) => {
				if (
					addresses.length === 0 ||
					(!options.allowPrivateNetwork &&
						addresses.some(({ address }) => isPrivateAddress(address)))
				) {
					callback(new BlockedAddressError(hostname), "", 4)
					return
				}
				if (lookup_options.all) callback(null, addresses)
				else callback(null, addresses[0]!.address, addresses[0]!.family)
			},
			(error: NodeJS.ErrnoException) => callback(error, "", 4),
		)
	}
}

type RawResponse = { status: number; headers: http.IncomingHttpHeaders; body: Readable }

function requestOnce(
	url: URL,
	options: PublicFetchOptions,
	signal: AbortSignal,
): Promise<RawResponse> {
	const client = url.protocol === "https:" ? https : http
	return new Promise((resolve, reject) => {
		const request = client.request(
			url,
			{
				method: "GET",
				lookup: guardedLookup(options),
				headers: {
					accept: options.accept ?? "*/*",
					"accept-encoding": "gzip, deflate, br",
					"user-agent": "Mozilla/5.0 (compatible; HyveBot/1.0; link preview)",
				},
			},
			(response) =>
				resolve({ status: response.statusCode ?? 0, headers: response.headers, body: response }),
		)
		const abort = () => request.destroy(new FetchLimitError("Fetch timed out"))
		if (signal.aborted) abort()
		signal.addEventListener("abort", abort, { once: true })
		request.on("error", reject)
		request.on("close", () => signal.removeEventListener("abort", abort))
		request.end()
	})
}

function decoded(response: RawResponse): Readable {
	const encoding = String(response.headers["content-encoding"] ?? "").toLowerCase()
	if (encoding === "gzip" || encoding === "x-gzip") return response.body.pipe(zlib.createGunzip())
	if (encoding === "deflate") return response.body.pipe(zlib.createInflate())
	if (encoding === "br") return response.body.pipe(zlib.createBrotliDecompress())
	return response.body
}

/**
 * Fetches a URL a user pasted: http(s) only, every redirect hop checked against private addresses
 * with the checked address pinned for the connection, a hard timeout and a byte cap on the decoded
 * body.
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
		const host = current.hostname.replace(/^\[|\]$/g, "")
		if (!options.allowPrivateNetwork) {
			assertAllowedName(host)
			// A literal address never goes through the lookup, so it is checked here.
			if (isIP(host) && isPrivateAddress(host)) throw new BlockedAddressError(host)
		}

		const response = await requestOnce(current, options, signal)
		const location = response.headers.location
		if (response.status >= 300 && response.status < 400 && location) {
			response.body.destroy()
			current = new URL(location, current)
			continue
		}
		if (response.status < 200 || response.status >= 300) {
			response.body.destroy()
			throw new FetchLimitError(`Fetch failed with status ${response.status}`)
		}

		const declared_length = Number(response.headers["content-length"] ?? 0)
		if (declared_length > options.maxBytes) {
			response.body.destroy()
			throw new FetchLimitError(`Response is larger than ${options.maxBytes} bytes`)
		}

		return {
			finalUrl: current.toString(),
			contentType: String(response.headers["content-type"] ?? ""),
			body: await readCapped(decoded(response), options.maxBytes, signal),
		}
	}
	throw new FetchLimitError("Too many redirects")
}

async function readCapped(
	stream: Readable,
	max_bytes: number,
	signal: AbortSignal,
): Promise<Uint8Array> {
	const chunks: Uint8Array[] = []
	let total = 0
	const abort = () => stream.destroy(new FetchLimitError("Fetch timed out"))
	signal.addEventListener("abort", abort, { once: true })
	try {
		for await (const chunk of stream) {
			const bytes = chunk as Uint8Array
			total += bytes.byteLength
			if (total > max_bytes) {
				stream.destroy()
				throw new FetchLimitError(`Response is larger than ${max_bytes} bytes`)
			}
			chunks.push(bytes)
		}
	} finally {
		signal.removeEventListener("abort", abort)
	}
	const body = new Uint8Array(total)
	let offset = 0
	for (const chunk of chunks) {
		body.set(chunk, offset)
		offset += chunk.byteLength
	}
	return body
}
