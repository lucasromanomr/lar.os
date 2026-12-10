// Resumable uploads: `/api/v1/files/uploads` (see docs/features/files.md).
import { request } from "./client";
import type { AppendUploadDto } from "./generated/AppendUploadDto";
import type { StartUploadRequest } from "./generated/StartUploadRequest";
import type { UploadSessionDto } from "./generated/UploadSessionDto";
import { sendWithProgress, type ProgressOptions } from "./xhr";

export type { AppendUploadDto, UploadSessionDto };

const base = "/v1/files/uploads";

export const uploadsApi = {
  start: (req: StartUploadRequest) => request<UploadSessionDto>("POST", base, req),
  status: (id: string) => request<UploadSessionDto>("GET", `${base}/${id}`),
  cancel: (id: string) => request<void>("DELETE", `${base}/${id}`),
  /** Sends the bytes at `offset`; the answer carries the saved file after the last part. */
  sendPart: (id: string, offset: number, part: Blob, options?: ProgressOptions) =>
    sendWithProgress<AppendUploadDto>("PATCH", `/api${base}/${id}?offset=${offset}`, part, options),
};
