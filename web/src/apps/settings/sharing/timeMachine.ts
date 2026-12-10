// Form state and checks for the Time Machine destination.

import type { SetTimeMachineRequest } from "@/api/generated/SetTimeMachineRequest";
import type { TimeMachineDto } from "@/api/generated/TimeMachineDto";
import type { MessageKey } from "@/i18n";
import { nameProblem, normalizePath, parseUsers, pathProblem, usersProblem } from "./shareForm";

export type TimeMachineForm = { enabled: boolean; name: string; path: string; quota: string; users: string };

export type TimeMachineErrors = Partial<Record<"name" | "path" | "quota" | "users", MessageKey>>;

export function timeMachineForm(value: TimeMachineDto): TimeMachineForm {
  return {
    enabled: value.enabled,
    name: value.name,
    path: value.path,
    quota: value.quotaGb === null ? "" : String(value.quotaGb),
    users: value.users.join(", "),
  };
}

/** Empty = no limit; otherwise a whole number of GB from 1 to 1,000,000. */
export function parseQuota(text: string): number | null | "invalid" {
  const clean = text.trim();
  if (clean === "") return null;
  if (!/^\d+$/.test(clean)) return "invalid";
  const gb = Number(clean);
  return gb >= 1 && gb <= 1_000_000 ? gb : "invalid";
}

/**
 * The destination never covers the whole files root. Enabled, it needs at least one user;
 * disabled, it is only stored, so users are optional.
 */
export function timeMachineErrors(form: TimeMachineForm, taken: readonly string[]): TimeMachineErrors {
  const errors: TimeMachineErrors = {};
  const name = nameProblem(form.name, taken);
  const path = pathProblem(form.path, false);
  const users = parseUsers(form.users);
  const usersError = usersProblem(users, !form.enabled);
  if (name) errors.name = name;
  if (path) errors.path = path;
  if (parseQuota(form.quota) === "invalid") errors.quota = "settings.sharing.error.quota";
  if (usersError) errors.users = usersError;
  return errors;
}

export function timeMachineRequest(form: TimeMachineForm): SetTimeMachineRequest {
  const quota = parseQuota(form.quota);
  return {
    enabled: form.enabled,
    name: form.name.trim(),
    path: normalizePath(form.path),
    quotaGb: typeof quota === "number" ? quota : undefined,
    users: parseUsers(form.users),
  };
}
