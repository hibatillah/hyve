import sharp from "sharp"

export type Thumbnail = {
	body: Uint8Array
	width: number
	height: number
	dominantColor: string
}

export const thumbnail_width = 400

// Raster formats only: SVG is rendered at full size and could reference other resources.
const accepted_formats = new Set(["jpeg", "png", "webp", "gif", "avif", "heif"])

export class UnsupportedImageError extends Error {
	constructor(format: string | undefined) {
		super(`Not a supported image format: ${format ?? "unknown"}`)
		this.name = "UnsupportedImageError"
	}
}

/** Resizes a JPEG, PNG, WebP, GIF, AVIF or HEIF image to a WebP at most 400 px wide. */
export async function makeThumbnail(source: Uint8Array): Promise<Thumbnail> {
	const input_options = { limitInputPixels: 40_000_000, animated: false }
	// metadata() reads only the header, so the format is known before anything is decoded.
	const { format } = await sharp(source, input_options).metadata()
	if (!format || !accepted_formats.has(format)) throw new UnsupportedImageError(format)

	const { data, info } = await sharp(source, input_options)
		.rotate()
		.resize({ width: thumbnail_width, withoutEnlargement: true })
		.webp({ quality: 78 })
		.timeout({ seconds: 10 })
		.toBuffer({ resolveWithObject: true })
	// stats() reads its input at full size, so it runs on the small thumbnail, not the source.
	const { dominant } = await sharp(data).stats()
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
