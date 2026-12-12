// Automatic colours are applied by the server only to completed uploads.
import { request } from "./client";
import type { UploadTagRuleDto } from "./generated/UploadTagRuleDto";

const base = "/v1/files/upload-tags";
const folder = (path: string) => `${base}?path=${encodeURIComponent(path)}`;

export const uploadTagsApi = {
  load: (path: string) => request<UploadTagRuleDto[]>("GET", folder(path)),
  save: (path: string, rules: UploadTagRuleDto[]) => request<void>("PUT", folder(path), rules),
  preview: (name: string, draft: UploadTagRuleDto[]) =>
    request<string | null>("POST", `${base}/preview?name=${encodeURIComponent(name)}`, draft),
};
