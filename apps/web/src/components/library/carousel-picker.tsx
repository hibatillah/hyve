"use client"

import { CheckIcon, ImageOffIcon } from "lucide-react"
import { useState } from "react"

import { cn } from "@/lib/utils"

/**
 * The images of one carousel, as toggles. The images load straight from the site's CDN for this
 * preview only; Hyve stores nothing until the picked ones are saved.
 */
export function CarouselPicker({
	imageUrls: image_urls,
	picked,
	onPickedChange,
}: {
	imageUrls: string[]
	picked: number[]
	onPickedChange: (picked: number[]) => void
}) {
	const all_picked = picked.length === image_urls.length
	return (
		<div className="flex flex-col gap-3">
			<div className="flex items-center justify-between text-sm text-muted-foreground">
				<span aria-live="polite">
					{picked.length} of {image_urls.length} picked
				</span>
				<button
					type="button"
					className="font-medium text-foreground underline-offset-4 hover:underline"
					onClick={() =>
						onPickedChange(all_picked ? [1] : image_urls.map((_, position) => position + 1))
					}
				>
					{all_picked ? "Pick only the first" : "Pick all"}
				</button>
			</div>
			<ul className="grid max-h-[60vh] grid-cols-3 gap-2 overflow-y-auto sm:grid-cols-4">
				{image_urls.map((image_url, position) => {
					const image_index = position + 1
					const is_picked = picked.includes(image_index)
					return (
						<li key={image_url}>
							<PickerTile
								imageUrl={image_url}
								imageIndex={image_index}
								picked={is_picked}
								onToggle={() =>
									onPickedChange(
										is_picked
											? picked.filter((index) => index !== image_index)
											: [...picked, image_index].sort((left, right) => left - right),
									)
								}
							/>
						</li>
					)
				})}
			</ul>
		</div>
	)
}

function PickerTile({
	imageUrl: image_url,
	imageIndex: image_index,
	picked,
	onToggle,
}: {
	imageUrl: string
	imageIndex: number
	picked: boolean
	onToggle: () => void
}) {
	const [failed, setFailed] = useState(false)
	return (
		<button
			type="button"
			aria-pressed={picked}
			aria-label={`Image ${image_index}`}
			onClick={onToggle}
			className={cn(
				"relative block aspect-square w-full overflow-hidden rounded-lg bg-muted ring-1 ring-foreground/6 transition-[box-shadow,scale] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)] active:scale-[0.97]",
				picked && "ring-2 ring-primary",
			)}
		>
			{failed ? (
				<span className="flex size-full flex-col items-center justify-center gap-1 text-xs text-muted-foreground">
					<ImageOffIcon className="size-4" aria-hidden="true" />
					Image {image_index}
				</span>
			) : (
				// oxlint-disable-next-line nextjs/no-img-element -- a passing preview from the site's CDN, not an asset Hyve serves
				<img
					src={image_url}
					alt=""
					referrerPolicy="no-referrer"
					loading="lazy"
					onError={() => setFailed(true)}
					className="size-full object-cover"
				/>
			)}
			<span
				aria-hidden="true"
				className={cn(
					"absolute top-1.5 right-1.5 flex size-5 items-center justify-center rounded-full border text-primary-foreground shadow-sm",
					picked ? "border-primary bg-primary" : "border-white/80 bg-black/20",
				)}
			>
				{picked && <CheckIcon className="size-3.5" />}
			</span>
			<span className="absolute bottom-1.5 left-1.5 rounded bg-black/50 px-1 font-mono text-[10px] text-white">
				{image_index}
			</span>
		</button>
	)
}
