import { expect, test } from "bun:test"

import { thumbnailSize } from "./thumbnail"

test("scales a wide image down to 400 px, keeping the ratio", () => {
	expect(thumbnailSize(1080, 1350)).toEqual({ width: 400, height: 500 })
})

test("never enlarges a small image", () => {
	expect(thumbnailSize(320, 240)).toEqual({ width: 320, height: 240 })
})
