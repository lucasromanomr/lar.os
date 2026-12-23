import { useEffect, useSyncExternalStore } from "react";
import { requestOpenApp } from "@/apps/openRequests";
import { openSettingsPage } from "@/apps/settings/navigation";
import { isAdmin } from "@/auth/currentUser";
import { Button, Dialog } from "@/design";
import { t } from "@/i18n";
import type { OpenableApp } from "./serverUrl/appOpenUrl";

type Reason = "admin" | "member" | "https";

let reason: Reason | null = null;
const listeners = new Set<() => void>();

function update(next: Reason | null): void {
  reason = next;
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Whether opening this app should explain an unavailable tunnel address. */
export function unavailablePublicApp(app: OpenableApp): boolean {
  return app.publicAccess === "unavailable" && !app.publicHost;
}

/** Explains a missing address, with a settings action for administrators. */
export function explainPublicApp(app?: Pick<OpenableApp, "webScheme">): void {
  update(app?.webScheme === "https" ? "https" : isAdmin() ? "admin" : "member");
}

/** One notice for all app and shortcut activation surfaces. */
export function PublicAppNotice() {
  const current = useSyncExternalStore(subscribe, () => reason);
  useEffect(() => () => update(null), []);
  if (!current) return null;
  return (
    <Dialog open onOpenChange={(open) => !open && update(null)} title={t("appAddresses.open.title")}
      description={t(`appAddresses.open.${current}`)}
      actions={<>
        <Button onClick={() => update(null)}>{t("common.close")}</Button>
        {current === "admin" && <Button variant="primary" onClick={() => {
          update(null);
          openSettingsPage("remote");
          requestOpenApp("settings");
        }}>{t("appAddresses.open.settings")}</Button>}
      </>} />
  );
}
