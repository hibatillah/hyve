import { auth } from "@/lib/auth"

// The resource-path form of the same RFC 9728 metadata, /.well-known/oauth-protected-resource/api/mcp.
export const GET = (request: Request) => auth.handler(request)
