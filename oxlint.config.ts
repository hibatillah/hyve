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
	jsPlugins: ["@shadcn/lint"],
	rules: {
		"eslint/no-unused-vars": "warn",
		"typescript/no-deprecated": "warn",
		"jsdoc/check-tag-names": "warn",
		"shadcn/no-unknown-classes": "off",
		"shadcn/require-static-classes": "warn",
		"shadcn/no-arbitrary-values": "off",
		"shadcn/no-raw-colors": "warn",
		"shadcn/no-inline-styles": "warn",
		"shadcn/no-restyle": "off",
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
