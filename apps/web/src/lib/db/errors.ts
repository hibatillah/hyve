/** Postgres 23503: a row points at another user's or a deleted folder, tag or item. */
export function isForeignKeyViolation(error: unknown): boolean {
	const details = error as { cause?: { code?: string }; code?: string }
	return (details.cause?.code ?? details.code) === "23503"
}
