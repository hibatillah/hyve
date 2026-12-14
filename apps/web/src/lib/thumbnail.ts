import sharp from "sharp"

export type Thumbnail = {
	body: Uint8Array
	width: number
	height: number
	dominantColor: string
}

export const thumbnail_width = 400

/** Resizes any image sharp can read to a WebP at most 400 px wide. */
export async function makeThumbnail(source: Uint8Array): Promise<Thumbnail> {
	const pipeline = sharp(source, { limitInputPixels: 40_000_000, animated: false })
		.rotate()
		.resize({ width: thumbnail_width, withoutEnlargement: true })
	const { data, info } = await pipeline.clone().webp({ quality: 78 }).toBuffer({
		resolveWithObject: true,
	})
	const { dominant } = await pipeline.clone().stats()
	const hex = [dominant.r, dominant.g, dominant.b]
		.map((channel) => channel.toString(16).padStart(2, "0"))
		.join("")
	return {
		body: new Uint8Array(data),
		width: info.width,
		height: info.height,
		dominantColor: `#${hex}`,
	}
}
