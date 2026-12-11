// Automations (`/api/v1/automations`).
import { request } from "./client";
import type { AutomationDto } from "./generated/AutomationDto";
import type { AutomationPatchDto } from "./generated/AutomationPatchDto";
import type { NewAutomationDto } from "./generated/NewAutomationDto";
import type { AutomationOutcomeDto } from "./generated/AutomationOutcomeDto";

const BASE = "/v1/automations";

/** Typed calls of the automations feature. */
export const automationsApi = {
  list: () => request<AutomationDto[]>("GET", BASE),
  add: (input: NewAutomationDto) => request<AutomationDto>("POST", BASE, input),
  update: (id: number, patch: AutomationPatchDto) => request<AutomationDto>("PATCH", `${BASE}/${id}`, patch),
  remove: (id: number) => request<void>("DELETE", `${BASE}/${id}`),
  /** Runs it now; a failed action comes back in `error`, not as a thrown error. */
  run: (id: number) => request<AutomationOutcomeDto>("POST", `${BASE}/${id}/run`),
};
