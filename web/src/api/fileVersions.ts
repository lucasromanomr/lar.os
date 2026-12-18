// Restore one file from the backup snapshots that include its exact path.
import { request } from "./client";
import type { FileVersionDto } from "./generated/FileVersionDto";
import type { FileVersionInputDto } from "./generated/FileVersionInputDto";

const base = (plan: number) => `/v1/backups/plans/${plan}`;

/** Previous versions of a single regular file. */
export const fileVersionsApi = {
  list: (plan: number, { path }: FileVersionInputDto) =>
    request<FileVersionDto[]>("GET", `${base(plan)}/versions?path=${encodeURIComponent(path)}`),
  /** The new path in Files is returned only after publication. */
  restore: (plan: number, snapshot: string, input: FileVersionInputDto) =>
    request<string>("POST", `${base(plan)}/snapshots/${encodeURIComponent(snapshot)}/file`, input),
};
