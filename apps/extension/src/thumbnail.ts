export const thumbnail_width = 400

/** The thumbnail keeps the image's ratio and is never wider than 400 px or wider than the source. */
export function thumbnailSize(width: number, height: number): { width: number; height: number } {
	const scale = Math.min(1, thumbnail_width / Math.max(width, 1))
	return {
		width: Math.max(1, Math.round(width * scale)),
		height: Math.max(1, Math.round(height * scale)),
	}
}

/** Resizes an image blob to a WebP; runs in the background service worker (OffscreenCanvas). */
export async function makeThumbnail(source: Blob): Promise<Blob> {
	const bitmap = await createImageBitmap(source)
	const size = thumbnailSize(bitmap.width, bitmap.height)
	const canvas = new OffscreenCanvas(size.width, size.height)
	const context = canvas.getContext("2d")
	if (!context) throw new Error("No 2D canvas in this browser")
	context.imageSmoothingQuality = "high"
	context.drawImage(bitmap, 0, 0, size.width, size.height)
	bitmap.close()
	return canvas.convertToBlob({ type: "image/webp", quality: 0.8 })
}
