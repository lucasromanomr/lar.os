import { ApiError } from "@/api/client";
import type { CloudflareCredentialDto } from "@/api/generated/CloudflareCredentialDto";
import { errorMessageKey } from "../../errorMessage";
import { cloudflareCredentialErrorKey } from "../cloudflare/cloudflareCredentialError";

/** Describes Cloudflare connection problems in address setup and management. */
export function addressConnectionErrorKey(code: string | undefined, credential: CloudflareCredentialDto = "none") {
  if (code === "cloudflare_token_missing") return "appAddresses.needsCredentials";
  return cloudflareCredentialErrorKey(code, credential === "none" ? "apiKey" : credential);
}

/** Maps address failures to user-facing messages with recovery steps. */
export function addressErrorKey(error: unknown, credential?: CloudflareCredentialDto) {
  const connection = error instanceof ApiError ? addressConnectionErrorKey(error.code, credential) : undefined;
  return connection ?? errorMessageKey(error);
}
