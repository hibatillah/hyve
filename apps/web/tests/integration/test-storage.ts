import { CreateBucketCommand, HeadObjectCommand } from "@aws-sdk/client-s3"

import { createStorage } from "../../src/lib/storage-client"

export const test_storage = createStorage({
	endpoint: process.env.TEST_S3_ENDPOINT ?? "http://localhost:9000",
	region: "us-east-1",
	accessKeyId: "hyve",
	secretAccessKey: "hyve-storage-secret",
	bucket: "hyve-test",
})

export async function ensureTestBucket() {
	try {
		await test_storage.client.send(new CreateBucketCommand({ Bucket: test_storage.bucket }))
	} catch (error) {
		const name = (error as { name?: string }).name
		if (name !== "BucketAlreadyOwnedByYou" && name !== "BucketAlreadyExists") throw error
	}
}

export async function objectExists(key: string): Promise<boolean> {
	try {
		await test_storage.client.send(new HeadObjectCommand({ Bucket: test_storage.bucket, Key: key }))
		return true
	} catch {
		return false
	}
}
