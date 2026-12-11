import { useState } from "react";
import { Button, Dialog } from "@/design";
import { t } from "@/i18n";
import { ActionDetails } from "./ActionDetails";
import { describeAction } from "./actionText";
import { useApprovals } from "./useApprovals";

/**
 * Asks the person, over whatever is open, to allow or deny a change one of their API tokens
 * is waiting on. "Later" hides that request here; it stays in Settings › Agents & API until
 * it expires.
 */
export function ApprovalPrompt() {
  const { list, decide } = useApprovals();
  const [later, setLater] = useState<ReadonlySet<number>>(new Set());
  const [failed, setFailed] = useState(false);
  const [busy, setBusy] = useState(false);
  const waiting = list?.filter((a) => a.status === "pending" && !later.has(a.id)) ?? [];
  const current = waiting.at(-1); // the oldest first
  if (!current) return null;
  const answer = async (allow: boolean) => {
    setBusy(true);
    setFailed(!(await decide(current.id, allow)));
    setBusy(false);
  };
  const text = describeAction(current);
  return (
    <Dialog open onOpenChange={(open) => !open && setLater((s) => new Set(s).add(current.id))}
      title={t("approvals.prompt.title", { name: current.tokenName })}
      description={t(text.key, text.vars)}
      actions={<>
        <Button onClick={() => setLater((s) => new Set(s).add(current.id))}>{t("approvals.later")}</Button>
        <Button variant="danger" disabled={busy} onClick={() => void answer(false)}>{t("approvals.deny")}</Button>
        <Button variant="primary" disabled={busy} onClick={() => void answer(true)}>{t("approvals.allow")}</Button>
      </>}>
      <ActionDetails approval={current} />
      {waiting.length > 1 && <p>{t("approvals.prompt.more", { count: waiting.length - 1 })}</p>}
      {failed && <p role="alert">{t("approvals.failed")}</p>}
    </Dialog>
  );
}
