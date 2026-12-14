import { describe_services } from "@/lib/app-services"
import { env } from "@/lib/env"
import { drainJobs, sweepStuckJobs } from "@/lib/services/describe"

// The daily Vercel cron: release jobs stuck "running", then work the queue for most of the 300 s limit.
export const maxDuration = 300

export async function GET(request: Request) {
	if (!env.CRON_SECRET || request.headers.get("authorization") !== `Bearer ${env.CRON_SECRET}`) {
		return Response.json({ code: "unauthorized", message: "Missing cron secret" }, { status: 401 })
	}
	const released = await sweepStuckJobs(describe_services.db, new Date())
	const result = await drainJobs(describe_services, {
		limit: 200,
		deadline: Date.now() + 270_000,
	})
	return Response.json({ released, ...result })
}
