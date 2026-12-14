import { sites } from "./sites"

export type ManifestOptions = { hyveUrl: string; version: string; key: string }

/** The Manifest V3 file, built from the Hyve origin the extension talks to. */
export function buildManifest({ hyveUrl, version, key }: ManifestOptions) {
	const hyve_origin = `${new URL(hyveUrl).origin}/*`
	const site_list = Object.values(sites)
	return {
		manifest_version: 3,
		name: "Hyve",
		description: "Save posts from X, Instagram and TikTok, and any page, to your Hyve library.",
		version,
		key,
		permissions: ["contextMenus", "storage", "alarms", "scripting", "activeTab"],
		host_permissions: [
			hyve_origin,
			...site_list.flatMap((site) => [...site.pageMatches, ...site.imageHosts]),
		],
		background: { service_worker: "background.js", type: "module" },
		content_scripts: site_list.map((site) => ({
			matches: site.pageMatches,
			js: [site.contentScript],
			run_at: "document_idle",
		})),
		externally_connectable: { matches: [hyve_origin] },
		icons: { "16": "icon-16.png", "48": "icon-48.png", "128": "icon-128.png" },
	}
}
