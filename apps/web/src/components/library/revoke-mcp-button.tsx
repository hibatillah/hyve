"use client"

import { useState } from "react"
import { toast } from "sonner"

import { Button } from "@/components/ui/button"
import { revokeMcpClientAction } from "@/lib/actions/mcp.actions"

export function RevokeMcpButton({ consentId }: { consentId: string }) {
	const [pending, setPending] = useState(false)
	return (
		<Button
			variant="outline"
			size="sm"
			disabled={pending}
			onClick={async () => {
				setPending(true)
				const result = await revokeMcpClientAction(consentId)
				setPending(false)
				if ("error" in result) toast.error(result.error)
				else toast.success("Access removed")
			}}
		>
			Remove access
		</Button>
	)
}
