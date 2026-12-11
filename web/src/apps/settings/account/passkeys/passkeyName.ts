import { t } from "@/i18n";
import { describeAgent } from "../userAgent";

/** Label for a new passkey: the browser and system making it ("Safari on iPhone"). */
export function passkeyName(userAgent: string): string {
  const { browser, os } = describeAgent(userAgent);
  if (browser && os) return t("settings.account.sessions.browserOn", { browser, os });
  return browser ?? os ?? t("settings.account.passkeys.title");
}
