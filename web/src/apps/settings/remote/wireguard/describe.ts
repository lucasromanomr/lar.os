import { ApiError } from "@/api/client";
import { t } from "@/i18n";
import { errorMessageKey } from "../../errorMessage";

/** Runs a change; answers `null`, or the failure in the user's language with its values filled in. */
export async function tryChange(change: () => Promise<unknown>): Promise<string | null> {
  try {
    await change();
    return null;
  } catch (error) {
    return t(errorMessageKey(error), error instanceof ApiError ? error.params : undefined);
  }
}
