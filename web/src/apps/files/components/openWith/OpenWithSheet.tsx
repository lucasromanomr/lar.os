import { Download, Info, Link2, type IconComponent } from "@/design/icons";
import { Button, Dialog, Spinner } from "@/design";
import { filesApi, type FileEntry, type FileIdentity } from "@/api/files";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { useAsync } from "@/lib/useAsync";
import { kindKey, mismatchedExtension, viewersFor, type Viewer } from "../../lib/openWith";
import { FileIcon } from "../FileIcon";
import { VIEWER_LOOKS } from "./viewerLooks";
import styles from "./OpenWith.module.css";

export type OpenWithActions = { onView: (viewer: Viewer) => void; onDownload: () => void; onShare: () => void; onInfo: () => void };

export type OpenWithSheetProps = OpenWithActions & { entry: FileEntry; onClose: () => void };

function ActionButton({ icon: Icon, label, onClick, primary }: { icon: IconComponent; label: string; onClick: () => void; primary?: boolean }) {
  return (
    <Button variant={primary ? "primary" : "secondary"} icon={<Icon aria-hidden="true" />} onClick={onClick}>
      {label}
    </Button>
  );
}

function describe(entry: FileEntry, identity: FileIdentity): string {
  const kind = t(kindKey(identity.kind));
  const real = mismatchedExtension(entry, identity);
  return real ? t("files.openWith.looksLike", { kind, ext: real }) : t("files.openWith.is", { kind, mime: identity.mime });
}

/**
 * "Open With": for a file Files cannot open by its name. The server reads its first bytes and
 * says what it really is; the sheet offers the viewers that fit, then download, link and info.
 */
export function OpenWithSheet({ entry, onClose, onView, onDownload, onShare, onInfo }: OpenWithSheetProps) {
  const identity = useAsync(`identify\n${entry.path}`, () => filesApi.identify(entry.path));
  const viewers = identity.data ? viewersFor(identity.data) : [];
  const status = identity.data ? describe(entry, identity.data) : identity.failed ? t("files.openWith.unknown") : null;
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("files.openWith.title", { name: entry.name })}
      actions={<Button onClick={onClose}>{t("files.dialog.cancel")}</Button>}>
      <div className={styles.head}>
        <FileIcon entry={entry} size={48} />
        <div className={styles.name}>
          <strong className="truncate">{entry.name}</strong>
          <span>{formatBytes(entry.sizeBytes, locale)}</span>
          <span aria-live="polite">{status ?? <Spinner size={14} label={t("common.loading")} />}</span>
        </div>
      </div>
      <div className={styles.actions}>
        {viewers.map((viewer, i) => (
          <ActionButton key={viewer} icon={VIEWER_LOOKS[viewer]} label={t(`files.openWith.view.${viewer}`)} primary={i === 0} onClick={() => onView(viewer)} />
        ))}
        <ActionButton icon={Download} label={t("files.download")} primary={identity.data !== undefined && viewers.length === 0} onClick={onDownload} />
        <ActionButton icon={Link2} label={t("files.share.menu")} onClick={onShare} />
        <ActionButton icon={Info} label={t("files.info.menu")} onClick={onInfo} />
      </div>
    </Dialog>
  );
}
