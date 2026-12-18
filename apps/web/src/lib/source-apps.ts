/** How a logo changes in dark mode: "invert" for one-colour dark marks, "invert-hue" for marks with brand colours around a dark body. */
export type LogoDarkMode = "invert" | "invert-hue" | null

export type SourceApp = {
	name: string
	/** The brand logo in /public/brands. */
	logo: string
	dark_mode: LogoDarkMode
}

/** Apps an item can come from, by host (without "www.", "m." or "mobile."). Static on purpose. */
const source_apps: { hosts: string[]; app: SourceApp }[] = [
	{
		hosts: ["x.com", "twitter.com"],
		app: { name: "X", logo: "/brands/x.svg", dark_mode: "invert" },
	},
	{
		hosts: ["instagram.com"],
		app: { name: "Instagram", logo: "/brands/instagram.svg", dark_mode: null },
	},
	{
		hosts: ["tiktok.com"],
		app: { name: "TikTok", logo: "/brands/tiktok.svg", dark_mode: "invert-hue" },
	},
	{
		hosts: ["threads.net", "threads.com"],
		app: { name: "Threads", logo: "/brands/threads.svg", dark_mode: "invert" },
	},
	{
		hosts: ["youtube.com", "youtu.be"],
		app: {
			name: "YouTube",
			logo: "/brands/youtube.svg",
			dark_mode: null,
		},
	},
	{
		hosts: ["pinterest.com", "pin.it"],
		app: { name: "Pinterest", logo: "/brands/pinterest.svg", dark_mode: null },
	},
	{
		hosts: ["dribbble.com"],
		app: { name: "Dribbble", logo: "/brands/dribbble.svg", dark_mode: "invert" },
	},
	{
		hosts: ["behance.net"],
		app: { name: "Behance", logo: "/brands/behance.svg", dark_mode: "invert" },
	},
	{
		hosts: ["figma.com"],
		app: { name: "Figma", logo: "/brands/figma.svg", dark_mode: null },
	},
	{
		hosts: ["github.com"],
		app: { name: "GitHub", logo: "/brands/github.svg", dark_mode: "invert" },
	},
]

/** The app a saved item comes from, or null for an ordinary website. */
export function sourceAppOf(host: string): SourceApp | null {
	const bare = host.toLowerCase().replace(/^(www\.|m\.|mobile\.)/, "")
	return (
		source_apps.find(({ hosts }) =>
			hosts.some((candidate) => bare === candidate || bare.endsWith(`.${candidate}`)),
		)?.app ?? null
	)
}
