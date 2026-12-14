import * as React from "react"

/** Whether a CSS media query matches; false during server rendering. */
export function useMediaQuery(query: string): boolean {
	return React.useSyncExternalStore(
		(on_change) => {
			const media_query = window.matchMedia(query)
			media_query.addEventListener("change", on_change)
			return () => media_query.removeEventListener("change", on_change)
		},
		() => window.matchMedia(query).matches,
		() => false,
	)
}
