import type { NextConfig } from "next"

const nextConfig: NextConfig = {
	// The root AGENTS.md carries these rules; stop next dev from writing apps/web/AGENTS.md
	agentRules: false,
	cacheComponents: true,
	cacheLife: {
		// A user's library reads (src/lib/data). Writes expire them through the user's tag, so these
		// times only bound changes nothing signals, such as descriptions finished by the daily run.
		library: {
			stale: 300, // the browser reuses a page for 5 minutes on back and forward navigation
			revalidate: 60, // the server refreshes in the background after a minute
			expire: 3600, // after an hour unused, the next read waits for fresh data
		},
	},
	partialPrefetching: true,
	reactCompiler: true,
	experimental: { agentUpgrade: false },
	// Settings used to be five pages; they are now sections of /settings.
	async redirects() {
		return [
			{
				source: "/settings/:section(extension|descriptions|mcp|import|account)",
				destination: "/settings",
				permanent: true,
			},
		]
	},
	turbopack: {
		rules: {
			"*.css": {
				loaders: ["@tailwindcss/turbopack"],
				as: "*.css",
			},
		},
	},
}

export default nextConfig
