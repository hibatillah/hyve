import {
	DeleteObjectCommand,
	GetObjectCommand,
	ListObjectsV2Command,
	PutObjectCommand,
	S3Client,
} from "@aws-sdk/client-s3"
import { getSignedUrl } from "@aws-sdk/s3-request-presigner"

export type StorageSettings = {
	endpoint: string
	region: string
	accessKeyId: string
	secretAccessKey: string
	bucket: string
}

export type Storage = ReturnType<typeof createStorage>

const seven_days_in_seconds = 7 * 24 * 60 * 60

/** Object keys start with the user id, so one user's files can be listed or deleted alone. */
export function thumbnailKey(userId: string, itemId: string): string {
	return `u/${userId}/i/${itemId}.webp`
}

/** Midnight UTC of the given moment: every URL signed during one day is identical. */
export function startOfUtcDay(moment: Date): Date {
	return new Date(Date.UTC(moment.getUTCFullYear(), moment.getUTCMonth(), moment.getUTCDate()))
}

export function createStorage(settings: StorageSettings) {
	const client = new S3Client({
		endpoint: settings.endpoint,
		region: settings.region,
		credentials: {
			accessKeyId: settings.accessKeyId,
			secretAccessKey: settings.secretAccessKey,
		},
		// Neon Object Storage supports path-style addressing only.
		forcePathStyle: true,
		requestChecksumCalculation: "WHEN_REQUIRED",
	})

	return {
		client,
		bucket: settings.bucket,

		async putThumbnail(key: string, body: Uint8Array): Promise<void> {
			await client.send(
				new PutObjectCommand({
					Bucket: settings.bucket,
					Key: key,
					Body: body,
					ContentType: "image/webp",
					CacheControl: "private, max-age=604800, immutable",
				}),
			)
		},

		async deleteObject(key: string): Promise<void> {
			await client.send(new DeleteObjectCommand({ Bucket: settings.bucket, Key: key }))
		},

		/** The stored thumbnail's bytes, for the vision model. */
		async getObjectBytes(key: string): Promise<Uint8Array> {
			const response = await client.send(
				new GetObjectCommand({ Bucket: settings.bucket, Key: key }),
			)
			if (!response.Body) throw new Error(`Empty object ${key}`)
			return response.Body.transformToByteArray()
		},

		/** Deletes every object under a prefix, one by one (Neon's multi-delete support is unverified). */
		async deletePrefix(prefix: string): Promise<number> {
			let deleted = 0
			let continuation_token: string | undefined
			do {
				const page = await client.send(
					new ListObjectsV2Command({
						Bucket: settings.bucket,
						Prefix: prefix,
						ContinuationToken: continuation_token,
					}),
				)
				for (const object of page.Contents ?? []) {
					if (!object.Key) continue
					await client.send(new DeleteObjectCommand({ Bucket: settings.bucket, Key: object.Key }))
					deleted += 1
				}
				continuation_token = page.IsTruncated ? page.NextContinuationToken : undefined
			} while (continuation_token)
			return deleted
		},

		/** Signs from midnight UTC for 7 days, so the URL stays the same all day and caches hit. */
		signThumbnailUrl(key: string, now: Date = new Date()): Promise<string> {
			return getSignedUrl(client, new GetObjectCommand({ Bucket: settings.bucket, Key: key }), {
				signingDate: startOfUtcDay(now),
				expiresIn: seven_days_in_seconds,
			})
		},
	}
}
