// Replaced at build time by build.ts (Bun.build define).
declare const HYVE_URL: string

/** The Hyve app this build talks to, without a trailing slash. */
export const hyve_url = HYVE_URL.replace(/\/$/, "")
