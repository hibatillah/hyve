import Image from "next/image"
import Link from "next/link"

import { Skeleton } from "@/components/ui/skeleton"
import { cn } from "@/lib/utils"

// Centre, left and right slots of the three peeking thumbnails; the newest sits in the centre, on top.
const peek_slots = [
	"left-[27%] top-0.5 z-2 w-[44%]",
	"left-0 top-3 w-[38%] -rotate-2",
	"right-0 top-2.5 w-[36%] rotate-[2.5deg]",
]

// On hover the thumbnails fan out from their base, the newest rising first and the side ones a beat
// later. Exit has no delay, so it snaps back.
const peek_hover = [
	"motion-safe:group-hover/folder:-translate-y-3.5 motion-safe:group-hover/folder:scale-[1.04]",
	"motion-safe:group-hover/folder:-translate-x-2.5 motion-safe:group-hover/folder:-translate-y-2 motion-safe:group-hover/folder:-rotate-[8deg] group-hover/folder:delay-[30ms]",
	"motion-safe:group-hover/folder:translate-x-2.5 motion-safe:group-hover/folder:-translate-y-1.5 motion-safe:group-hover/folder:rotate-[9deg] group-hover/folder:delay-[55ms]",
]

const peek_base =
	"absolute h-[100px] origin-bottom overflow-hidden rounded-[7px] bg-muted shadow-[0_2px_6px_rgb(0_0_0/0.1)] ring-1 ring-foreground/10"

const front_panel_base =
	"absolute inset-x-0 bottom-0 z-3 flex h-[118px] flex-col justify-end gap-0.5 rounded-[14px] bg-surface/72 px-4 pt-3 pb-3.5 shadow-[0_-1px_0_color-mix(in_oklch,var(--foreground)_8%,transparent),inset_0_1px_0_rgb(255_255_255/0.5)] backdrop-blur-[14px] backdrop-saturate-[1.2] dark:shadow-[0_-1px_0_color-mix(in_oklch,var(--foreground)_8%,transparent),inset_0_1px_0_rgb(255_255_255/0.06)]"

/** The tab and body behind the thumbnails. The outline follows both, so it is a drop-shadow, not a border. */
function FolderBack({ className }: { className?: string }) {
	return (
		<span
			aria-hidden="true"
			className={cn(
				"absolute inset-0 z-0 [filter:drop-shadow(0_0_0.6px_color-mix(in_oklch,var(--foreground)_45%,transparent))_drop-shadow(0_1px_2px_rgb(0_0_0/0.06))]",
				className,
			)}
		>
			<span className="absolute top-0 left-0 h-[22px] w-2/5 rounded-[12px_6px_0_0] bg-surface [clip-path:polygon(0_0,80%_0,100%_100%,0_100%)]" />
			<span className="absolute inset-x-0 top-3 bottom-0 rounded-[4px_14px_14px_14px] bg-surface" />
		</span>
	)
}

/**
 * A folder drawn as a folder: a tab and a body, its three newest saves peeking out of the top, and a
 * frosted front panel with the name and counts.
 */
export function FolderCard({
	href,
	name,
	detail,
	description,
	thumbnails,
	badge,
}: {
	href: string
	name: string
	detail: string
	description?: string | null
	thumbnails: string[]
	badge?: React.ReactNode
}) {
	return (
		<Link
			href={href}
			prefetch
			title={description ?? undefined}
			className="group/folder relative isolate block h-50 rounded-[14px] transition-[scale] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary motion-safe:active:scale-[0.98]"
		>
			<FolderBack className="transition-[filter] duration-200 ease-out group-hover/folder:[filter:drop-shadow(0_0_0.6px_color-mix(in_oklch,var(--foreground)_60%,transparent))_drop-shadow(0_10px_24px_rgb(0_0_0/0.12))]" />

			<span aria-hidden="true" className="absolute inset-x-3.5 top-[22px] z-1 h-[110px]">
				{peek_slots.map((slot, position) => {
					const thumbnail_url = thumbnails[position]
					return (
						<span
							key={slot}
							className={cn(
								peek_base,
								"transition-[translate,rotate,scale,box-shadow] duration-200 ease-[cubic-bezier(0.23,1,0.32,1)] group-hover/folder:shadow-[0_8px_18px_rgb(0_0_0/0.16)] group-hover/folder:duration-[420ms]",
								slot,
								peek_hover[position],
								!thumbnail_url && "opacity-60",
							)}
						>
							{thumbnail_url && (
								<Image src={thumbnail_url} alt="" fill unoptimized className="object-cover" />
							)}
						</span>
					)
				})}
			</span>

			{/* The front flap tips toward the viewer from its bottom edge, as if the folder is opening. */}
			<span
				className={cn(
					front_panel_base,
					"origin-bottom [transform:perspective(700px)_rotateX(0deg)] transition-transform duration-200 ease-[cubic-bezier(0.23,1,0.32,1)] group-hover/folder:duration-[420ms] motion-safe:group-hover/folder:[transform:perspective(700px)_rotateX(-9deg)]",
				)}
			>
				<span className="flex items-center gap-2">
					<span className="truncate text-[15px]/[22px] font-semibold tracking-[-0.01em]">
						{name}
					</span>
					{badge}
				</span>
				<span className="text-xs text-muted-foreground">{detail}</span>
			</span>
		</Link>
	)
}

/** The folder card's own shape with nothing in it, so loading does not swap a square for a folder. */
export function FolderCardSkeleton() {
	return (
		<div aria-hidden="true" className="relative isolate h-50">
			<FolderBack />
			<span className="absolute inset-x-3.5 top-[22px] z-1 h-[110px]">
				{peek_slots.map((slot) => (
					<span key={slot} className={cn(peek_base, slot, "animate-pulse")} />
				))}
			</span>
			<span className={front_panel_base}>
				<Skeleton className="h-4 w-28" />
				<Skeleton className="mt-1.5 h-3 w-20" />
			</span>
		</div>
	)
}
