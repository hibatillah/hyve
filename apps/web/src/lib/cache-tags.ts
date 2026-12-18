/**
 * The one cache tag on everything a user's library pages read (items, folders, tags, settings).
 * Every write for that user expires it: updateTag in Server Actions, revalidateTag in routes.
 */
export function libraryTag(user_id: string): string {
	return `library:${user_id}`
}
