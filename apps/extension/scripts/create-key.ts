// Writes extension-key.txt: the public key that pins the unpacked extension's id. Run once.
import { generateKeyPairSync } from "node:crypto"

import { extensionIdFromKey } from "../src/extension-id"

const { publicKey } = generateKeyPairSync("rsa", { modulusLength: 2048 })
const public_key = publicKey.export({ type: "spki", format: "der" }).toString("base64")
await Bun.write(new URL("../extension-key.txt", import.meta.url), `${public_key}\n`)
console.log(`Extension id: ${await extensionIdFromKey(public_key)}`)
