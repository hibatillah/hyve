import { auth } from "@/lib/auth"

// RFC 9728 metadata for the MCP endpoint; the MCP plugin answers it from the request path.
export const GET = (request: Request) => auth.handler(request)
