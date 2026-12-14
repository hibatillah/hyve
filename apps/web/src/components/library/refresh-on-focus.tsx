"use client"

import { useRouter } from "next/navigation"
import { useEffect } from "react"

const min_interval_ms = 15_000

/** Re-reads server data (sidebar counts, folders) when you come back to the tab, e.g. after saving from the extension. */
export function RefreshOnFocus() {
	const router = useRouter()
	useEffect(() => {
		let last_refresh = Date.now()
		const onVisible = () => {
			if (document.visibilityState !== "visible" || Date.now() - last_refresh < min_interval_ms)
				return
			last_refresh = Date.now()
			router.refresh()
		}
		document.addEventListener("visibilitychange", onVisible)
		return () => document.removeEventListener("visibilitychange", onVisible)
	}, [router])
	return null
}
