/** Chrome's extension id: the first 32 hex digits of SHA-256(public key), written with a to p. */
export async function extensionIdFromKey(public_key_base64: string): Promise<string> {
	const der = Uint8Array.from(atob(public_key_base64), (character) => character.charCodeAt(0))
	const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", der))
	return [...digest.slice(0, 16)]
		.flatMap((byte) => [byte >> 4, byte & 15])
		.map((nibble) => String.fromCharCode(97 + nibble))
		.join("")
}
