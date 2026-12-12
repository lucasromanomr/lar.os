import type { ApprovalDto } from "@/api/generated/ApprovalDto";
import { AppIcon, Button, ListGroup, ListRow } from "@/design";
import { ShieldCheck } from "@/design/icons";
import { locale, t } from "@/i18n";
import { describeAction } from "@/shell/common/approvals/actionText";
import { useApprovals } from "@/shell/common/approvals/useApprovals";
import { useNow } from "@/shell/common/useNow";
import { relativeTime } from "../account/sessionText";
import styles from "./Api.module.css";

/** How many past requests are listed under the waiting ones. */
const SHOWN = 8;

const TONES = { pending: "orange", approved: "green", used: "green", denied: "red", expired: "graphite" } as const;

/** What one's tokens asked to do: the waiting requests with Allow and Deny, then the latest answers. */
export function RequestsGroup() {
  const { list, decide } = useApprovals();
  const now = useNow(60_000).getTime();
  if (!list?.length) return null;
  const row = (a: ApprovalDto) => {
    const text = describeAction(a);
    const when = relativeTime(a.createdAt, now, locale) ?? t("approvals.justNow");
    const subtitle = <span className={styles.line}>{`${a.tokenName} · ${t(`approvals.status.${a.status}`)} · ${when}`}</span>;
    const trailing = a.status === "pending" ? (
      <span className={styles.actions}>
        <Button size="sm" onClick={() => void decide(a.id, false)}>{t("approvals.deny")}</Button>
        <Button size="sm" variant="primary" onClick={() => void decide(a.id, true)}>{t("approvals.allow")}</Button>
      </span>
    ) : undefined;
    return <ListRow key={a.id} leading={<AppIcon icon={ShieldCheck} tone={TONES[a.status]} size={30} />}
      title={t(text.key, text.vars)} subtitle={subtitle} trailing={trailing} />;
  };
  const waiting = list.filter((a) => a.status === "pending");
  const past = list.filter((a) => a.status !== "pending").slice(0, SHOWN);
  return (
    <ListGroup anchor="settings.api.requests" title={t("settings.api.requests")} footer={t("settings.api.requests.hint")}>
      {[...waiting, ...past].map(row)}
    </ListGroup>
  );
}
