import { CircleAlert, KeyRound } from "@/design/icons";
import { useState } from "react";
import type { ShareDto } from "@/api/generated/ShareDto";
import { AppIcon, Button, EmptyState, ListGroup, ListRow, LoadingView } from "@/design";
import { t } from "@/i18n";
import { useSummary } from "@/shell/common/useSummary";
import pageStyles from "../Settings.module.css";
import { DeleteShareDialog } from "./DeleteShareDialog";
import { PasswordDialog } from "./PasswordDialog";
import { SambaGroup } from "./SambaGroup";
import type { SetupAttempt } from "./sambaCard";
import { ShareDialog } from "./ShareDialog";
import { SharesGroup } from "./SharesGroup";
import { TimeMachineGroup } from "./TimeMachineGroup";
import { useShares } from "./useShares";

type Open =
  | { kind: "none" }
  | { kind: "edit"; share: ShareDto | null }
  | { kind: "delete"; share: ShareDto }
  | { kind: "password" };

/** File sharing over SMB: Samba's state, the shares, the share password and Time Machine. */
export function SharingPage() {
  const { data, refresh, saveShare, removeShare, setPassword, saveTimeMachine, setUpSamba } = useShares();
  const summary = useSummary();
  const [open, setOpen] = useState<Open>({ kind: "none" });
  const [attempt, setAttempt] = useState<SetupAttempt>({ kind: "idle" });
  const close = () => setOpen({ kind: "none" });
  const setUp = async () => {
    setAttempt({ kind: "running" });
    const reason = await setUpSamba();
    setAttempt(reason ? { kind: "failed", reason } : { kind: "idle" });
  };

  if (data.kind === "loading") return <LoadingView label={t("common.loading")} />;
  if (data.kind === "error") {
    return (
      <EmptyState icon={CircleAlert} title={t("common.loadFailed")}
        actions={<Button onClick={() => void refresh()}>{t("common.retry")}</Button>} />
    );
  }

  const { overview, timeMachine, user } = data;
  const shareNames = overview.shares.map((s) => s.name);
  const takenFor = (share: ShareDto | null) => [...shareNames.filter((n) => n !== share?.name), timeMachine.name];

  return (
    <div className={pageStyles.page}>
      <SambaGroup status={overview.status} trial={summary?.trial ?? null} attempt={attempt} onSetUp={() => void setUp()} />
      <SharesGroup shares={overview.shares} onAdd={() => setOpen({ kind: "edit", share: null })}
        onEdit={(share) => setOpen({ kind: "edit", share })} onDelete={(share) => setOpen({ kind: "delete", share })} />
      {user && (
        <ListGroup anchor="settings.sharing.password" footer={t("settings.sharing.password.footer")}>
          <ListRow
            leading={<AppIcon icon={KeyRound} tone="yellow" size={30} />}
            title={t("settings.sharing.password")}
            subtitle={user}
            trailing={<Button size="sm" onClick={() => setOpen({ kind: "password" })}>{t("settings.sharing.password.set")}</Button>}
          />
        </ListGroup>
      )}
      <TimeMachineGroup value={timeMachine} taken={shareNames} onSave={saveTimeMachine} />

      {open.kind === "edit" && (
        <ShareDialog share={open.share} taken={takenFor(open.share)} currentUser={user} onCancel={close}
          onSave={async (form) => {
            const error = await saveShare(form, open.share?.id ?? null);
            if (!error) close();
            return error;
          }} />
      )}
      {open.kind === "delete" && (
        <DeleteShareDialog share={open.share} onCancel={close}
          onDelete={async () => {
            const error = await removeShare(open.share.id);
            if (!error) close();
            return error;
          }} />
      )}
      {open.kind === "password" && user && (
        <PasswordDialog username={user} onClose={close} onSave={(password) => setPassword(user, password)} />
      )}
    </div>
  );
}
