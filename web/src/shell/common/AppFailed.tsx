import { Button, EmptyState } from "@/design";
import { CircleAlert } from "@/design/icons";
import { t } from "@/i18n";

/**
 * Shown in place of an app that could not start, usually because the server was updated while
 * this page stayed open and the app's code moved. Reloading fetches the new version.
 */
export function AppFailed() {
  return (
    <EmptyState
      icon={CircleAlert}
      title={t("shell.appFailed")}
      description={t("shell.appFailed.hint")}
      actions={<Button variant="primary" onClick={() => location.reload()}>{t("shell.reload")}</Button>}
    />
  );
}
