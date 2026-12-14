/**
 * Changing routes accept requests only from the app itself or the Hyve extension. Browsers always
 * send Origin on POST and PATCH, so a missing one means the request did not come from a page.
 */
export function isAllowedOrigin(
	origin: string | null,
	allowed: { appUrl: string; extensionId?: string | undefined },
): boolean {
	if (!origin) return false
	if (origin === new URL(allowed.appUrl).origin) return true
	return Boolean(allowed.extensionId) && origin === `chrome-extension://${allowed.extensionId}`
}
