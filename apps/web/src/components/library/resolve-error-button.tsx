"use client"

import { useState } from "react"
import { toast } from "sonner"

import { Button } from "@/components/ui/button"
import { resolveExtensionErrorAction } from "@/lib/actions/extension.actions"

export function ResolveErrorButton({ errorId }: { errorId: string }) {
	const [pending, setPending] = useState(false)
	return (
		<Button
			size="sm"
			variant="outline"
			disabled={pending}
			onClick={async () => {
				setPending(true)
				const result = await resolveExtensionErrorAction(errorId)
				setPending(false)
				if ("error" in result) toast.error(result.error)
			}}
		>
			Mark fixed
		</Button>
	)
}
