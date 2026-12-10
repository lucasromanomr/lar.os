import type { MessageKey } from "@/i18n";
import { errorMessageKey } from "../errorMessage";

/** Runs a change; answers `null`, or the key of the message for the failure. Never rejects. */
export async function attempt(change: () => Promise<unknown>): Promise<MessageKey | null> {
  try {
    await change();
    return null;
  } catch (error) {
    return errorMessageKey(error);
  }
}
