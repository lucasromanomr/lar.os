import { ExternalLink } from "lucide-react";
import type { StoreAppSummaryDto } from "@/api/apps";
import { Button } from "@/design";
import { t } from "@/i18n";
import { useInstalled } from "./installed";
import { appUrl } from "@/lib/appUrl";
import { useInstall } from "./useInstall";

/** The store's main action: Open for installed apps, Get otherwise. */
export function GetButton({ app, size = "sm" }: { app: StoreAppSummaryDto; size?: "sm" | "md" | "lg" }) {
  const installed = useInstalled(app.id);
  const install = useInstall();
  if (installed) {
    const url = appUrl(installed.webPort, installed.webPath, location.hostname);
    return (
      <Button size={size} variant="secondary" disabled={!url} icon={<ExternalLink aria-hidden="true" />} onClick={() => url && window.open(url, "_blank", "noopener")}>
        {t("apps.store.open")}
      </Button>
    );
  }
  return (
    <Button
      size={size}
      variant={install.available ? "primary" : "secondary"}
      disabled={!install.available}
      title={install.available ? undefined : t("apps.store.installSoon")}
      onClick={() => install.start(app)}
    >
      {t("apps.store.get")}
    </Button>
  );
}
