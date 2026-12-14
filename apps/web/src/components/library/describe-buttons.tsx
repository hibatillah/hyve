"use client"

import { RotateCcwIcon, SparklesIcon } from "lucide-react"
import { useRouter } from "next/navigation"
import { useState } from "react"
import { toast } from "sonner"

import { Button } from "@/components/ui/button"
import {
	describeNowAction,
	requeueItemAction,
	retryJobAction,
} from "@/lib/actions/describe.actions"

export function DescribeNowButton({ disabled }: { disabled: boolean }) {
	const router = useRouter()
	const [pending, setPending] = useState(false)
	return (
		<Button
			disabled={disabled || pending}
			onClick={async () => {
				setPending(true)
				const result = await describeNowAction()
				setPending(false)
				if ("error" in result) return toast.error(result.error)
				toast.success(
					result.data.queued > 0
						? `Describing ${result.data.queued} items in the background`
						: "Working through the queue in the background",
				)
				router.refresh()
			}}
		>
			<SparklesIcon />
			Describe now
		</Button>
	)
}

export function RetryJobButton({ jobId }: { jobId: string }) {
	return (
		<Button
			variant="outline"
			size="sm"
			onClick={async () => {
				const result = await retryJobAction(jobId)
				if ("error" in result) toast.error(result.error)
			}}
		>
			<RotateCcwIcon />
			Retry
		</Button>
	)
}

/** Re-describe reruns the vision model on the image; Re-tag reruns only the tags, from the description. */
export function RequeueItemButtons({ itemId }: { itemId: string }) {
	const [pending, setPending] = useState<"describe" | "retag" | null>(null)
	async function requeue(kind: "describe" | "retag") {
		setPending(kind)
		const result = await requeueItemAction({ itemId, kind })
		setPending(null)
		if ("error" in result) return toast.error(result.error)
		toast.success(kind === "describe" ? "Describing it again" : "Re-tagging it")
	}
	return (
		<div className="flex gap-2">
			<Button
				variant="outline"
				size="sm"
				disabled={pending !== null}
				onClick={() => requeue("describe")}
			>
				Re-describe
			</Button>
			<Button
				variant="outline"
				size="sm"
				disabled={pending !== null}
				onClick={() => requeue("retag")}
			>
				Re-tag
			</Button>
		</div>
	)
}
