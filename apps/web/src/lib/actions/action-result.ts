import type { z } from "zod"

export type ActionResult<T> = { data: T } | { error: string }

/** The first validation message, written for the person filling the form. */
export function validationError(error: z.ZodError): { error: string } {
	return { error: error.issues[0]?.message ?? "Check the form and try again" }
}

export const signed_out = { error: "Your session ended. Sign in again." } as const
