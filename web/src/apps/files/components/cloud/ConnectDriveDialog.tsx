import { Button, Dialog } from "@/design";
import { t } from "@/i18n";
import { useConnectDrive, type Reconnect } from "../../hooks/useConnectDrive";
import { canFinishSignIn, driveFormProblem } from "../../lib/cloudDrive";
import { ClientStep } from "./ClientStep";
import { SignInStep } from "./SignInStep";
import styles from "./Cloud.module.css";

export type ConnectDriveDialogProps = {
  /** A sign-in already started for an existing drive; `null` adds a new drive. */
  reconnect: Reconnect | null;
  onChanged: () => void;
  onClose: () => void;
};

/** "Connect Google Drive": OAuth client, sign-in at Google, then the copied address. */
export function ConnectDriveDialog({ reconnect, onChanged, onClose }: ConnectDriveDialogProps) {
  const flow = useConnectDrive(reconnect, onChanged);
  const { step, busy } = flow;
  const mounted = flow.result?.state === "mounted";
  const description = {
    client: t("files.cloud.clientStep"),
    signin: t("files.cloud.signinStep"),
    done: t(mounted ? "files.cloud.doneMounted" : "files.cloud.doneNotMounted"),
  }[step];

  let actions;
  if (step === "client") {
    actions = <Button variant="primary" disabled={busy || driveFormProblem(flow.form) !== null} onClick={() => void flow.create()}>{t("files.cloud.continue")}</Button>;
  } else if (step === "signin") {
    actions = (
      <Button variant="primary" disabled={busy || !canFinishSignIn(flow.mode, flow.pasted, flow.signIn !== null)} onClick={() => void flow.finish()}>{t("files.cloud.connect")}</Button>
    );
  } else {
    actions = <Button variant="primary" onClick={onClose}>{t("files.share.done")}</Button>;
  }

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={reconnect ? t("files.cloud.reconnectTitle", { name: reconnect.drive.name }) : t("files.cloud.connectTitle")}
      description={description}
      actions={
        <>
          {step !== "done" && <Button onClick={onClose}>{t("files.dialog.cancel")}</Button>}
          {actions}
        </>
      }
    >
      {step === "client" && <ClientStep form={flow.form} onChange={flow.setForm} />}
      {step === "signin" && <SignInStep flow={flow} />}
      {flow.error && <p className={styles.error} role="alert">{flow.error}</p>}
    </Dialog>
  );
}
