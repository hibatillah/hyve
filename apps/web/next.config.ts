import type { NextConfig } from "next"

const nextConfig: NextConfig = {
	// The root AGENTS.md carries these rules; stop next dev from writing apps/web/AGENTS.md
	agentRules: false,
	cacheComponents: true,
	partialPrefetching: true,
	reactCompiler: true,
	experimental: { agentUpgrade: false },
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
