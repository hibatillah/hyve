import { readers } from "../readers"
import { pageTargets } from "../readers/page-target"
import { startContentScript } from "./runtime"

startContentScript(readers.instagram, pageTargets.instagram)
