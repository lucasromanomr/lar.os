import type { ApprovalDto } from "@/api/generated/ApprovalDto";
import { t } from "@/i18n";
import styles from "./Approvals.module.css";

function readable(path: string): string {
  try {
    return decodeURI(path);
  } catch {
    return path;
  }
}

/** The redacted request preview behind an approval. */
export function ActionDetails({ approval }: { approval: Pick<ApprovalDto, "method" | "path" | "body"> }) {
  const path = readable(approval.path);
  const hidden = path.includes("[hidden]") || approval.body?.includes("[hidden]");
  return (
    <div className={styles.details}>
      {hidden && <p className={styles.note}>{t("approvals.hiddenValues")}</p>}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- the scrollable preview needs a keyboard focus target */}
      <div className={styles.preview} role="region" tabIndex={0} aria-label={t("approvals.request")}>
        <code className={styles.code} dir="ltr">{`${approval.method} ${path}`}</code>
        {approval.body && <code className={styles.code} dir="ltr">{approval.body}</code>}
      </div>
    </div>
  );
}
