import "server-only"

import { env } from "@/lib/env"
import { createStorage } from "@/lib/storage-client"

export const storage = createStorage({
	endpoint: env.AWS_ENDPOINT_URL_S3,
	region: env.AWS_REGION,
	accessKeyId: env.AWS_ACCESS_KEY_ID,
	secretAccessKey: env.AWS_SECRET_ACCESS_KEY,
	bucket: env.S3_BUCKET,
})
