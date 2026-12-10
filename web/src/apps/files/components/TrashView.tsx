import { Trash2 } from "@/design/icons";
import type { ReactNode } from "react";
import { Button, EmptyState, Spinner } from "@/design";
import { t } from "@/i18n";
import { useTrash } from "../hooks/useTrash";
import { countText } from "../lib/messages";
import { ConfirmDialog } from "./ConfirmDialog";
import { Notice } from "./Notice";
import { Toolbar } from "./Toolbar";
import { TrashList } from "./TrashList";
import styles from "./FolderView.module.css";

export type TrashViewProps = {
  leading: ReactNode;
  notice: string | null;
  onNotice: (text: string | null) => void;
};

/** The Trash: what was deleted, with Put Back, Delete Immediately and Empty Trash. */
export function TrashView({ leading, notice, onNotice }: TrashViewProps) {
  const trash = useTrash(onNotice);
  const { listing, confirm } = trash;
  const items = listing.items ?? [];

  let body: ReactNode;
  if (listing.status === "error") {
    body = <EmptyState icon={Trash2} title={t("files.loadFailed")} actions={<Button onClick={listing.reload}>{t("common.retry")}</Button>} />;
  } else if (!listing.items) {
    body = <div className={styles.center}><Spinner label={t("common.loading")} /></div>;
  } else if (items.length === 0) {
    body = <EmptyState icon={Trash2} title={t("files.trash.emptyTitle")} description={t("files.trash.emptyHint")} />;
  } else {
    body = <TrashList entries={items} trash={trash} />;
  }

  return (
    <>
      <Toolbar
        leading={leading}
        title={<h2 className={styles.title}>{t("files.trash")}</h2>}
        subtitle={listing.items ? countText(items.length) : undefined}
        actions={
          <Button variant="danger" size="sm" disabled={items.length === 0} onClick={() => trash.setConfirm({ mode: "all" })}>
            {t("files.trash.emptyTrash")}
          </Button>
        }
      />
      <section className={styles.content} aria-label={t("files.trash")}>
        {body}
      </section>
      {notice && <Notice text={notice} onDismiss={() => onNotice(null)} />}
      {confirm && (
        <ConfirmDialog
          title={confirm.mode === "one" ? t("files.trash.confirmDelete", { name: confirm.item.name }) : t("files.trash.confirmEmpty", { n: items.length })}
          confirmLabel={confirm.mode === "one" ? t("files.trash.delete") : t("files.trash.emptyTrash")}
          onConfirm={() => (confirm.mode === "one" ? trash.remove(confirm.item) : trash.empty())}
          onClose={() => trash.setConfirm(null)}
        />
      )}
    </>
  );
}
