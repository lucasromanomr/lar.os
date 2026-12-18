// Administration uses the usual session. Guests only possess a single-purpose capability.
import { ApiError, request } from "./client";
import type { CreatedFileRequestDto } from "./generated/CreatedFileRequestDto";
import type { FileRequestDto } from "./generated/FileRequestDto";
import type { FileRequestPreviewDto } from "./generated/FileRequestPreviewDto";
import type { NewFileRequestDto } from "./generated/NewFileRequestDto";
import { toBase64Url } from "@/auth/passkeyCeremony";

export type { FileRequestDto, FileRequestPreviewDto, CreatedFileRequestDto, NewFileRequestDto };

export const fileRequestsApi = {
  list: (signal?: AbortSignal) => request<FileRequestDto[]>("GET", "/v1/file-requests", undefined, signal),
  create: (limits: NewFileRequestDto) => request<CreatedFileRequestDto>("POST", "/v1/file-requests", limits),
  revoke: (id: number) => request<void>("DELETE", `/v1/file-requests/${id}`),
};

const endpoint = "/api/public/file-requests";

/** A capability stays out of URLs, query strings, referrers and redirects. */
async function visit(token: string, file: File | null, signal: AbortSignal) {
  const headers = new Headers({ "X-Request-Token": token });
  if (file) {
    headers.set("X-File-Name", toBase64Url(new TextEncoder().encode(file.name)));
    headers.set("Content-Type", "application/octet-stream");
  }
  const res = await fetch(endpoint, {
    method: file ? "POST" : "GET", headers, signal, body: file, credentials: "omit", redirect: "error",
    cache: "no-store", referrerPolicy: "no-referrer",
  });
  if (!res.ok) {
    const body = await res.json().catch(() => null) as { code?: string } | null;
    throw new ApiError(res.status, body?.code ?? "invalid", res.statusText);
  }
  return res;
}

export const requestGuestApi = {
  async preview(token: string, signal: AbortSignal): Promise<FileRequestPreviewDto> {
    return (await visit(token, null, signal)).json();
  },
  async send(token: string, file: File, signal: AbortSignal): Promise<void> {
    await visit(token, file, signal);
  },
};
