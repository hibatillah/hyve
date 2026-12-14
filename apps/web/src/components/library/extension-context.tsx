"use client"

import { createContext, use } from "react"

const ExtensionIdContext = createContext<string | null>(null)

/** Gives client components the Hyve extension's id (EXTENSION_ID), for externally_connectable calls. */
export function ExtensionIdProvider({
	extensionId,
	children,
}: {
	extensionId: string | null
	children: React.ReactNode
}) {
	return <ExtensionIdContext value={extensionId}>{children}</ExtensionIdContext>
}

export function useExtensionId(): string | null {
	return use(ExtensionIdContext)
}
