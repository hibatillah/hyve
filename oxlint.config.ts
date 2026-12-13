import { defineConfig } from "oxlint"

export default defineConfig({
	categories: {
		correctness: "warn",
	},
	options: {
		typeAware: true,
		typeCheck: true,
	},
	plugins: ["nextjs", "import", "jsdoc", "react"],
	rules: {
		"eslint/no-unused-vars": "warn",
		"typescript/no-deprecated": "warn",
		"jsdoc/check-tag-names": "warn",
	},
	settings: {
		next: { rootDir: "apps/web" },
	},
	ignorePatterns: [
		"**/node_modules/**",
		"**/.next/**",
		"**/dist/**",
		"**/next-env.d.ts",
		"**/drizzle/**",
	],
})
