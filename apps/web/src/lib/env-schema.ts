import { z } from "zod"

// Variables for later phases stay optional until the phase that uses them.
const environment_schema = z.object({
	NODE_ENV: z.enum(["development", "test", "production"]).default("development"),
	DATABASE_URL: z.url(),
	DATABASE_URL_UNPOOLED: z.url().optional(),
	BETTER_AUTH_SECRET: z.string().min(32),
	BETTER_AUTH_URL: z.url(),
	RESEND_API_KEY: z.string().min(1).optional(),
	MAIL_FROM: z.string().min(3).optional(),
	// Neon Object Storage (S3-compatible); the names match what Neon and Vercel provide.
	AWS_ENDPOINT_URL_S3: z.url(),
	AWS_REGION: z.string().min(1),
	AWS_ACCESS_KEY_ID: z.string().min(1),
	AWS_SECRET_ACCESS_KEY: z.string().min(1),
	S3_BUCKET: z.string().min(1),
	GOOGLE_AI_API_KEY: z.string().optional(),
	CRON_SECRET: z.string().optional(),
	EXTENSION_ID: z.string().optional(),
})

export type Environment = z.infer<typeof environment_schema>

export function parseEnvironment(source: Record<string, string | undefined>): Environment {
	const result = environment_schema.safeParse(source)
	if (!result.success) {
		const problems = result.error.issues.map((issue) => `${issue.path.join(".")}: ${issue.message}`)
		throw new Error(`Invalid environment variables:\n${problems.join("\n")}`)
	}
	return result.data
}
