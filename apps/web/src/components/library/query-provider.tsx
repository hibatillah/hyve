"use client"

import { QueryClient, QueryClientProvider } from "@tanstack/react-query"
import { MotionConfig } from "motion/react"
import { useState } from "react"

export function QueryProvider({ children }: { children: React.ReactNode }) {
	const [query_client] = useState(
		() => new QueryClient({ defaultOptions: { queries: { staleTime: 30_000 } } }),
	)
	return (
		<QueryClientProvider client={query_client}>
			{/* With reduced motion on, Motion drops transforms and keeps opacity fades. */}
			<MotionConfig reducedMotion="user">{children}</MotionConfig>
		</QueryClientProvider>
	)
}
