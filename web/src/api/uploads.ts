// Resumable uploads: `/api/v1/files/uploads` (see docs/features/files.md).
import { request } from "./client";
import type { AppendUploadDto } from "./generated/AppendUploadDto";
import type { StartUploadRequest } from "./generated/StartUploadRequest";
import type { UploadSessionDto } from "./generated/UploadSessionDto";
import { spaceQuery, splitSpace, withSpace } from "./spaces";
import { sendWithProgress, type ProgressOptions } from "./xhr";

export type { AppendUploadDto, UploadSessionDto };

const base = "/v1/files/uploads";

// The shared folder each upload started in, so its later calls reach the same place.
const spaces = new Map<string, number | null>();
const spaceOf = (id: string) => spaceQuery(spaces.get(id) ?? null);
const only = (id: string) => (spaceOf(id) ? `?${spaceOf(id).slice(1)}` : "");

export const uploadsApi = {
  start: async (req: StartUploadRequest) => {
    const { space, path } = splitSpace(req.dir);
    const session = await request<UploadSessionDto>("POST", `${base}${space === null ? "" : `?space=${space}`}`, { ...req, dir: path });
    spaces.set(session.id, space);
    return session;
  },
  status: (id: string) => request<UploadSessionDto>("GET", `${base}/${id}${only(id)}`),
  cancel: (id: string) => request<void>("DELETE", `${base}/${id}${only(id)}`),
  /** Sends the bytes at `offset`; the answer carries the saved file after the last part. */
  sendPart: (id: string, offset: number, part: Blob, options?: ProgressOptions) =>
    sendWithProgress<AppendUploadDto>("PATCH", `/api${base}/${id}?offset=${offset}${spaceOf(id)}`, part, options).then((answer) =>
      withSpace(spaces.get(id) ?? null, answer)),
};
