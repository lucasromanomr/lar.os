import { ChevronRight, Download, FolderX } from "@/design/icons";
import { useEffect, useState } from "react";
import { publicDownloadUrl, publicShareApi } from "@/api/shareLinks";
import { Button, EmptyState, IconButton, ListGroup, ListRow, Spinner } from "@/design";
import { t } from "@/i18n";
import { FileIcon } from "../components/FileIcon";
import { useListing } from "../hooks/useListing";
import { dateText, sizeText } from "../lib/messages";
import { crumbs } from "../lib/path";
import { startDownload } from "./download";
import { needsReopen } from "./publicError";
import styles from "./SharePage.module.css";

export type SharedFolderProps = {
  token: string;
  name: string;
  /** Called when the link itself stopped opening (grant expired, link revoked or used up). */
  onGone: () => void;
};

/** A shared folder: breadcrumbs, then its items; folders open in place, files download. */
export function SharedFolder({ token, name, onGone }: SharedFolderProps) {
  const [path, setPath] = useState("");
  const listing = useListing(`share:${path}`, () => publicShareApi.list(token, path).then((answer) => answer.entries));
  // The page reopens the link, so it shows the password form or the unavailable view.
  const gone = listing.status === "error" && needsReopen(listing.code);
  useEffect(() => {
    if (gone) onGone();
  }, [gone, onGone]);

  let body;
  if (listing.status === "error") {
    body = <EmptyState icon={FolderX} title={t("share.public.listFailed")} actions={<Button onClick={listing.reload}>{t("common.retry")}</Button>} />;
  } else if (!listing.items) {
    body = <div className={styles.center}><Spinner label={t("common.loading")} /></div>;
  } else if (listing.items.length === 0) {
    body = <EmptyState icon={FolderX} title={t("share.public.emptyFolder")} />;
  } else {
    body = (
      <ListGroup className={styles.list}>
        {listing.items.map((entry) =>
          entry.kind === "dir" ? (
            <ListRow key={entry.path} leading={<FileIcon entry={entry} size={28} />} title={entry.name}
              subtitle={dateText(entry.modified)} onClick={() => setPath(entry.path)} />
          ) : (
            <ListRow key={entry.path} leading={<FileIcon entry={entry} size={28} />} title={entry.name}
              subtitle={`${sizeText(entry)} · ${dateText(entry.modified)}`}
              trailing={<IconButton label={t("share.public.downloadItem", { name: entry.name })} variant="ghost"
                onClick={() => startDownload(publicDownloadUrl(token, entry.path), entry.name)}><Download aria-hidden="true" /></IconButton>} />
          ),
        )}
      </ListGroup>
    );
  }

  return (
    <>
      <nav className={styles.crumbs} aria-label={t("files.path")}>
        {crumbs(path).map((crumb, index, all) => (
          <span key={crumb.path} className={styles.crumb}>
            {index > 0 && <ChevronRight aria-hidden="true" />}
            <button type="button" disabled={index === all.length - 1} aria-current={index === all.length - 1 ? "location" : undefined}
              onClick={() => setPath(crumb.path)}>
              {crumb.path ? crumb.name : name}
            </button>
          </span>
        ))}
      </nav>
      {body}
    </>
  );
}
