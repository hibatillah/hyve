import { startContentScript } from "./runtime"

// Injected on demand into other sites, only to show the toast.
startContentScript(null)
