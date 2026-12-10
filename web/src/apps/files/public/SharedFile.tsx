import { Download } from "@/design/icons";
import type { SharedItem } from "@/api/shareLinks";
import { publicDownloadUrl } from "@/api/shareLinks";
import { Button } from "@/design";
import { t } from "@/i18n";
import { FileIcon } from "../components/FileIcon";
import { dateText, kindText, sizeText } from "../lib/messages";
import { startDownload } from "./download";
import styles from "./SharePage.module.css";

export type SharedFileProps = { token: string; item: NonNullable<SharedItem["item"]> };

/** A shared file: its icon, size and date, and one Download button. */
export function SharedFile({ token, item }: SharedFileProps) {
  const entry = { name: item.name, path: item.name, kind: "file" as const, sizeBytes: item.sizeBytes, modified: item.modified };
  return (
    <div className={styles.file}>
      <FileIcon entry={entry} size={96} />
      <p className={styles.meta}>{`${kindText(entry)} · ${sizeText(entry)} · ${dateText(item.modified)}`}</p>
      <Button variant="primary" size="lg" icon={<Download aria-hidden="true" />} onClick={() => startDownload(publicDownloadUrl(token), item.name)}>
        {t("share.public.download")}
      </Button>
    </div>
  );
}
