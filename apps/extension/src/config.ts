// Replaced at build time by build.ts (Bun.build define).
declare const HYVE_URL: string
declare const HYVE_E2E: boolean

/** The Hyve app this build talks to, without a trailing slash. */
export const hyve_url = HYVE_URL.replace(/\/$/, "")

/** True only in the end-to-end test build (HYVE_E2E=1). */
export const e2e_build = typeof HYVE_E2E !== "undefined" && HYVE_E2E
