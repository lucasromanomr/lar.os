import type { ApprovalDto } from "@/api/generated/ApprovalDto";
import { t } from "@/i18n";
import styles from "./Approvals.module.css";

/** Longest body shown; the rest is cut with an ellipsis. */
const BODY_SHOWN = 400;

function readable(path: string): string {
  try {
    return decodeURI(path);
  } catch {
    return path;
  }
}

/** The exact request behind an approval, for people who want to check it. */
export function ActionDetails({ approval }: { approval: Pick<ApprovalDto, "method" | "path" | "body"> }) {
  const body = approval.body && approval.body.length > BODY_SHOWN ? `${approval.body.slice(0, BODY_SHOWN)}…` : approval.body;
  return (
    <div className={styles.details} aria-label={t("approvals.request")}>
      <code className={styles.code}>{`${approval.method} ${readable(approval.path)}`}</code>
      {body && <code className={styles.code}>{body}</code>}
    </div>
  );
}
