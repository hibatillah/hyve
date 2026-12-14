import type { SocialPlatform } from "../sites"
import { readInstagram } from "./instagram"
import { readTikTok } from "./tiktok"
import type { Reader } from "./types"
import { readX } from "./x"

export const readers: Record<SocialPlatform, Reader> = {
	x: readX,
	instagram: readInstagram,
	tiktok: readTikTok,
}
