// Bundles the extension into dist/: one file per entry point, plus manifest.json and the icons.
import { cp, rm } from "node:fs/promises"

import { buildManifest } from "./src/manifest"

const hyve_url = process.env.HYVE_URL ?? "http://localhost:3000"
// EXTENSION_OUT_DIR lets the end-to-end tests build a separate copy without touching dist/.
const out_dir = process.env.EXTENSION_OUT_DIR
	? `${process.env.EXTENSION_OUT_DIR.replace(/[\\/]$/, "")}/`
	: new URL("./dist/", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")
// HYVE_E2E=1 exposes a test hook in the background worker; never set it for a build Bib loads.
const e2e = process.env.HYVE_E2E === "1"
const package_json = (await Bun.file(new URL("./package.json", import.meta.url)).json()) as {
	version: string
}
const key = (await Bun.file(new URL("./extension-key.txt", import.meta.url)).text()).trim()

await rm(out_dir, { recursive: true, force: true })
const result = await Bun.build({
	entrypoints: [
		"./src/background.ts",
		"./src/content/x.ts",
		"./src/content/instagram.ts",
		"./src/content/tiktok.ts",
		"./src/content/page.ts",
	].map((entry) => new URL(entry, import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")),
	outdir: out_dir,
	naming: { entry: "[dir]/[name].[ext]" },
	target: "browser",
	format: "esm",
	// Content scripts are classic scripts, so nothing may be split into shared chunks.
	splitting: false,
	minify: process.env.NODE_ENV === "production",
	define: { HYVE_URL: JSON.stringify(hyve_url), HYVE_E2E: JSON.stringify(e2e) },
})
if (!result.success) {
	for (const log of result.logs) console.error(log)
	process.exit(1)
}

// background.js stays at the root; content scripts are flattened to content-<site>.js.
for (const output of result.outputs) {
	const relative = output.path.slice(out_dir.length).replaceAll("\\", "/")
	if (relative.startsWith("content/")) {
		const flat = `${out_dir}${relative.replace("content/", "content-")}`
		await Bun.write(flat, Bun.file(output.path))
	}
}
await rm(`${out_dir}content`, { recursive: true, force: true })
await cp(new URL("./public/", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1"), out_dir, {
	recursive: true,
	filter: (source) => !source.endsWith(".svg"),
})
await Bun.write(
	`${out_dir}manifest.json`,
	`${JSON.stringify(buildManifest({ hyveUrl: hyve_url, version: package_json.version, key }), null, "\t")}\n`,
)
console.log(`Built the extension for ${hyve_url} into ${out_dir}`)
