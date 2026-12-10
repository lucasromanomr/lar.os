import { Link2 } from "@/design/icons";
import { useState, type ReactNode } from "react";
import { Button, EmptyState, ListGroup, Spinner } from "@/design";
import { t } from "@/i18n";
import { useShareLinks } from "../../hooks/useShareLinks";
import { countText } from "../../lib/messages";
import { ConfirmDialog } from "../ConfirmDialog";
import { Notice } from "../Notice";
import { Toolbar } from "../Toolbar";
import { LinkRow } from "./LinkRow";
import viewStyles from "../FolderView.module.css";
import styles from "./Share.module.css";

export type LinksViewProps = { leading: ReactNode; notice: string | null; onNotice: (text: string | null) => void };

/** "Shared Links": every public link the owner made, with its limits and Revoke. */
export function LinksView({ leading, notice, onNotice }: LinksViewProps) {
  const { listing, confirm, setConfirm, revoke } = useShareLinks(onNotice);
  const links = listing.items ?? [];
  // The list is a snapshot: "expires in" is measured from when the view opened.
  const [now] = useState(() => new Date());

  let body: ReactNode;
  if (listing.status === "error") {
    body = <EmptyState icon={Link2} title={t("files.loadFailed")} actions={<Button onClick={listing.reload}>{t("common.retry")}</Button>} />;
  } else if (!listing.items) {
    body = <div className={viewStyles.center}><Spinner label={t("common.loading")} /></div>;
  } else if (links.length === 0) {
    body = <EmptyState icon={Link2} title={t("files.links.emptyTitle")} description={t("files.links.emptyHint")} />;
  } else {
    body = (
      <ListGroup className={styles.links}>
        {links.map((link) => <LinkRow key={link.id} link={link} now={now} onRevoke={setConfirm} />)}
      </ListGroup>
    );
  }

  return (
    <>
      <Toolbar leading={leading} title={<h2 className={viewStyles.title}>{t("files.links.title")}</h2>} subtitle={listing.items ? countText(links.length) : undefined} />
      <section className={viewStyles.content} aria-label={t("files.links.title")}>{body}</section>
      {notice && <Notice text={notice} onDismiss={() => onNotice(null)} />}
      {confirm && (
        <ConfirmDialog
          title={t("files.links.confirmRevoke", { name: confirm.name })}
          confirmLabel={t("files.links.revoke")}
          onConfirm={() => revoke(confirm)}
          onClose={() => setConfirm(null)}
        />
      )}
    </>
  );
}
