import { Lock } from "@/design/icons";
import { Badge, Button, ListRow } from "@/design";
import type { ShareLink } from "@/api/shareLinks";
import { t } from "@/i18n";
import { downloadsText, expiryText } from "../../lib/linkText";
import { FileIcon } from "../FileIcon";
import styles from "./Share.module.css";

export type LinkRowProps = { link: ShareLink; now: Date; onRevoke: (link: ShareLink) => void };

/** One shared link: what it points at, its limits, whether it still works, and Revoke. */
export function LinkRow({ link, now, onRevoke }: LinkRowProps) {
  const entry = { name: link.name, path: link.path, kind: link.isFolder ? ("dir" as const) : ("file" as const), sizeBytes: 0, modified: link.createdAt };
  return (
    <ListRow
      leading={<FileIcon entry={entry} size={28} />}
      title={
        <span className={styles.linkTitle}>
          <span className="truncate">{link.name}</span>
          {link.hasPassword && <Lock className={styles.lock} aria-label={t("files.links.hasPassword")} />}
        </span>
      }
      subtitle={`${link.path} · ${expiryText(link, now)} · ${downloadsText(link)}`}
      trailing={
        <span className={styles.linkActions}>
          <Badge tone={link.active ? "success" : "neutral"} dot>
            {t(link.active ? "files.links.active" : "files.links.inactive")}
          </Badge>
          <Button size="sm" variant="danger" onClick={() => onRevoke(link)}>
            {t("files.links.revoke")}
          </Button>
        </span>
      }
    />
  );
}
