import { Button, Dialog } from "@/design";
import { t } from "@/i18n";

type Props = {
  onCancel: () => void;
  onForget: () => void;
};

/** Asks before LarOS deletes the auth key it kept; Tailscale itself stays as it is. */
export function ForgetTailscaleKeyDialog({ onCancel, onForget }: Props) {
  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()} title={t("settings.remote.tailscale.forgetTitle")}
      description={t("settings.remote.tailscale.forgetHint")}
      actions={
        <>
          <Button onClick={onCancel}>{t("common.cancel")}</Button>
          <Button variant="danger" onClick={onForget}>{t("settings.remote.tailscale.forgetKey")}</Button>
        </>
      } />
  );
}
