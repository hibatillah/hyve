import * as React from "react"

const MOBILE_BREAKPOINT = 768
const query = `(max-width: ${MOBILE_BREAKPOINT - 1}px)`

function subscribe(onChange: () => void) {
	const media_query = window.matchMedia(query)
	media_query.addEventListener("change", onChange)
	return () => media_query.removeEventListener("change", onChange)
}

export function useIsMobile() {
	return React.useSyncExternalStore(
		subscribe,
		() => window.matchMedia(query).matches,
		() => false,
	)
}
