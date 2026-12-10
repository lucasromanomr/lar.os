// Imports: copy or move photos and files from a card or stick into the files root
// (docs/features/imports.md).
import { request } from "./client";
import type { CreateImportDto } from "./generated/CreateImportDto";
import type { ImportJobDto } from "./generated/ImportJobDto";

export type { CreateImportDto as NewImport } from "./generated/CreateImportDto";
export type { ImportJobDto as ImportJob } from "./generated/ImportJobDto";

export const importsApi = {
  list: () => request<ImportJobDto[]>("GET", "/v1/imports"),
  create: (body: CreateImportDto) => request<ImportJobDto>("POST", "/v1/imports", body),
  cancel: (id: number) => request<void>("POST", `/v1/imports/${id}/cancel`),
};

/** Live progress needs a server (not mock mode) and a browser with EventSource. */
export const canStreamImports = import.meta.env.VITE_MOCK !== "1" && typeof EventSource !== "undefined";

/**
 * Follows `GET /api/v1/imports/{id}/events`. The server ends the stream after the final state;
 * `onEnd` runs then, and also when the stream breaks. Returns a function that closes it.
 */
export function streamImport(id: number, onJob: (job: ImportJobDto) => void, onEnd: () => void): () => void {
  const source = new EventSource(`/api/v1/imports/${id}/events`);
  source.addEventListener("job", (event) => onJob(JSON.parse((event as MessageEvent<string>).data) as ImportJobDto));
  source.addEventListener("error", () => {
    source.close();
    onEnd();
  });
  return () => source.close();
}
