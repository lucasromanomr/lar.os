// Rules of the "Add custom app" form, kept in step with the server's own checks so most
// mistakes show before sending.
import type { CustomAppRequest } from "@/api/appJobs";
import { parsePort } from "@/lib/parsePort";

export type CustomForm = { id: string; name: string; webPort: string; compose: string };

export type CustomFormErrors = Partial<Record<keyof CustomForm, CustomFormError>>;

export type CustomFormError =
  | "installed.custom.error.id"
  | "installed.custom.error.name"
  | "installed.custom.error.port"
  | "installed.custom.error.compose";

const ID = /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/;
/** The server's limit on an app's name, in characters (not UTF-16 units). */
export const MAX_NAME = 64;

/** Field problems as translation keys; empty when the form can be sent. */
export function validateCustom(form: CustomForm): CustomFormErrors {
  const errors: CustomFormErrors = {};
  if (!ID.test(form.id)) errors.id = "installed.custom.error.id";
  const name = form.name.trim();
  if (name === "" || [...name].length > MAX_NAME) errors.name = "installed.custom.error.name";
  if (form.webPort.trim() !== "" && parsePort(form.webPort) === null) errors.webPort = "installed.custom.error.port";
  if (!/^\s*services\s*:/m.test(form.compose)) errors.compose = "installed.custom.error.compose";
  return errors;
}

/** Suggests an id from the name ("My Notes" → "my-notes") while the id is untouched. */
export function idFromName(name: string): string {
  return name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 63)
    .replace(/-+$/, "");
}

/** The request body for a valid form. */
export function toRequest(form: CustomForm): CustomAppRequest {
  const port = parsePort(form.webPort);
  return { id: form.id, name: form.name.trim(), compose: form.compose, ...(port === null ? {} : { webPort: port }) };
}
