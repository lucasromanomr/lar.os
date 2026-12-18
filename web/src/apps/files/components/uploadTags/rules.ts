import type { UploadTagRuleDto } from "@/api/generated/UploadTagRuleDto";
import { splitSpace } from "@/api/spaces";
import { isAdmin } from "@/auth/currentUser";
import type { TagColor } from "../../lib/tags";

export const LIMIT = 16;
export const DEFAULT_TAG: TagColor = "blue";
export type DraftRule = UploadTagRuleDto & { id: number };

/** Personal folders only. Administrators manage their own rules outside member homes. */
export function canConfigureRules(path: string) {
  return splitSpace(path).space === null && (!isAdmin() || path.split("/")[0] !== "Users");
}

/** The same normalization and extension validation as UploadTagRules on the server. */
export function rulesForSave(rows: DraftRule[]): UploadTagRuleDto[] | null {
  const seen = new Set<string>();
  const result: UploadTagRuleDto[] = [];
  if (rows.length > LIMIT) return null;
  for (const row of rows) {
    const input = row.extension.trim().replace(/^\./, "");
    if (!/^[a-zA-Z0-9]{1,16}$/.test(input)) return null;
    const extension = input.toLowerCase();
    if (seen.has(extension)) return null;
    seen.add(extension);
    result.push({ extension, color: row.color });
  }
  return result;
}
