const loose_ssl_modes = new Set(["prefer", "require", "verify-ca"])

/** Pins sslmode=verify-full, which pg applies today anyway, so pg v9's weaker libpq semantics never apply. */
export function withVerifiedSsl(connection_string: string): string {
	const url = new URL(connection_string)
	const ssl_mode = url.searchParams.get("sslmode")
	if (ssl_mode && loose_ssl_modes.has(ssl_mode)) url.searchParams.set("sslmode", "verify-full")
	return url.toString()
}
