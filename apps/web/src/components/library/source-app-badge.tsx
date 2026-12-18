import { type LogoDarkMode, sourceAppOf } from "@/lib/source-apps"
import { cn } from "@/lib/utils"

const dark_mode_classes: Record<Exclude<LogoDarkMode, null>, string> = {
	invert: "dark:invert",
	"invert-hue": "dark:hue-rotate-180 dark:invert",
}

/** The small mark for the app a post came from; nothing for websites. Pinned to the corner unless `inline`. */
export function SourceAppBadge({ host, inline = false }: { host: string; inline?: boolean }) {
	const app = sourceAppOf(host)
	if (!app) return null
	return (
		<span
			role="img"
			aria-label={`From ${app.name}`}
			title={app.name}
			className={cn(
				"pointer-events-none flex size-6 shrink-0 items-center justify-center rounded-md bg-surface/90 text-foreground shadow-sm ring-1 ring-foreground/10 backdrop-blur-sm",
				!inline && "absolute top-2 left-2",
			)}
		>
			{/* oxlint-disable-next-line nextjs/no-img-element -- a 14 px local SVG needs no optimizing */}
			<img
				src={app.logo}
				alt=""
				className={cn("size-3.5 object-contain", app.dark_mode && dark_mode_classes[app.dark_mode])}
			/>
		</span>
	)
}
