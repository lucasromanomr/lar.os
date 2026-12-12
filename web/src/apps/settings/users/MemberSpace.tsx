import { useState } from "react";
import { memberSpace } from "@/api/memberSpace";
import type { MemberSpaceDto } from "@/api/generated/MemberSpaceDto";
import { isAdmin } from "@/auth/currentUser";
import { Button, Dialog, ListGroup, ListRow, TextField } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { useAction } from "../useAction";
import { useResource } from "../useResource";

const mib = 1024 * 1024;

function describe(home: MemberSpaceDto) {
  if (home.bytes === null || home.sampledAt === null) return t("homeUsage.pending");
  const amount = formatBytes(home.bytes, locale);
  const size = home.partial ? t("homeUsage.partial", { amount }) : amount;
  const checked = new Date(home.sampledAt * 1000).toLocaleString(locale, { dateStyle: "short", timeStyle: "short" });
  return [size, checked].join(" · ");
}

function threshold(home: MemberSpaceDto) {
  if (home.limitMib === null) return t("homeUsage.off");
  const bytes = home.limitMib * mib;
  return t((home.bytes ?? 0) >= bytes ? "homeUsage.high" : "homeUsage.limit", { limit: formatBytes(bytes, locale) });
}

/** Read-only for a member. Only an administrator can change the warning threshold. */
export function MemberSpace() {
  const admin = isAdmin();
  const sizes = useResource(admin ? memberSpace.list : memberSpace.mine);
  const [editing, edit] = useState<MemberSpaceDto>();
  const [input, change] = useState("");
  const [saved, confirm] = useState(false);
  const action = useAction();
  const valid = input === "" || (/^[1-9]\d*$/.test(input) && Number(input) <= 1_073_741_824);
  const open = (home: MemberSpaceDto) => {
    action.clearError();
    confirm(false);
    change(home.limitMib?.toString() ?? "");
    edit(home);
  };
  const save = async () => {
    if (!editing || !valid) return;
    const value = input === "" ? null : Number(input);
    if (await action.run("threshold", () => memberSpace.set(editing.user, value))) {
      sizes.set((all) => all?.map((home) => home.user === editing.user ? { ...home, limitMib: value } : home) ?? null);
      confirm(true);
      edit(undefined);
    }
  };
  if (!sizes.data?.length && !sizes.failed) return null;
  return (
    <>
      <ListGroup anchor="homeUsage.title" title={t("homeUsage.title")} footer={t("homeUsage.footnote")}>
        {sizes.failed && <ListRow title={t("common.loadFailed")} subtitle={t("common.retry")} onClick={() => void sizes.reload()} />}
        {sizes.data?.map((home) => <ListRow key={home.user} title={home.username} subtitle={describe(home)}
          trailing={threshold(home)} onClick={admin ? () => open(home) : undefined} />)}
      </ListGroup>
      {saved && <p role="status">{t("homeUsage.saved")}</p>}
      {editing && <Dialog open title={t("homeUsage.edit", { name: editing.username })} description={t("homeUsage.description")}
        onOpenChange={(visible) => { if (!visible && !action.busy) edit(undefined); }}
        actions={<>
          <Button disabled={!!action.busy} onClick={() => edit(undefined)}>{t("common.cancel")}</Button>
          <Button variant="primary" onClick={() => void save()} disabled={!valid || !!action.busy}>{t("common.save")}</Button>
        </>}>
        <TextField label={t("homeUsage.mib")} inputMode="numeric" value={input} onChange={(e) => change(e.target.value)}
          error={valid ? undefined : t("homeUsage.invalid")} />
        {action.error && <p role="alert">{action.error}</p>}
      </Dialog>}
    </>
  );
}
