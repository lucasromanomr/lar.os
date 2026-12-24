import type { PublicationDto } from "@/api/generated/PublicationDto";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { Button, Dialog } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import styles from "./Remote.module.css";
import { unpublishDetails } from "./unpublishDetails";

/** Confirms the local and Cloudflare effects of removing a published name. */
export function UnpublishDialog({ publication, tunnel, onCancel, onConfirm }: {
  publication: PublicationDto;
  tunnel: TunnelDto | null;
  onCancel: () => void;
  onConfirm: () => Promise<void>;
}) {
  const action = useAction();
  const busy = action.busy !== null;
  const { canRemove, copy } = unpublishDetails(publication, tunnel);
  return (
    <Dialog open focusTitle title={t("settings.remote.unpublishTitle", { name: publication.hostname })}
      onOpenChange={(open) => { if (!open && !busy) onCancel(); }}
      actions={<>
        <Button disabled={busy} onClick={onCancel}>{t(canRemove ? "common.cancel" : "common.close")}</Button>
        {canRemove && <Button variant="danger" disabled={busy} onClick={() => void action.run("unpublish", onConfirm)}>
          {t("settings.remote.unpublishConfirm")}
        </Button>}
      </>}>
      {copy.map((key) => <p key={key}>{t(key)}</p>)}
      {action.error && <p className={styles.error} role="alert">{action.error}</p>}
    </Dialog>
  );
}
