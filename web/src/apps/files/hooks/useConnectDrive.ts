import { useState } from "react";
import { cloudDrivesApi, type CloudDrive, type SignIn } from "@/api/cloudDrives";
import { t } from "@/i18n";
import { DEFAULT_DRIVE_FORM, type DriveForm } from "../lib/cloudDrive";
import { cloudErrorText } from "../lib/cloudErrors";

/** How the sign-in answer comes back: the copied address (usual) or a token from `rclone authorize`. */
export type PasteMode = "address" | "token";

export type ConnectStep = "client" | "signin" | "done";

export type ConnectDrive = {
  step: ConnectStep;
  form: DriveForm;
  setForm: (form: DriveForm) => void;
  signIn: SignIn | null;
  mode: PasteMode;
  setMode: (mode: PasteMode) => void;
  pasted: string;
  setPasted: (text: string) => void;
  result: CloudDrive | null;
  error: string | null;
  busy: boolean;
  /** Saves the drive and starts its sign-in (first step). */
  create: () => Promise<void>;
  /** Starts the sign-in again (expired, or a reconnect). */
  restart: () => Promise<void>;
  /** Sends the pasted address or token. */
  finish: () => Promise<void>;
};

/** A sign-in already started for an existing drive (reconnect). */
export type Reconnect = { drive: CloudDrive; signIn: SignIn };

/**
 * The "Connect Google Drive" flow: OAuth client → sign in at Google → paste the address the
 * browser ended on. With `reconnect`, it starts at the sign-in for that drive.
 */
export function useConnectDrive(reconnect: Reconnect | null, onChanged: () => void): ConnectDrive {
  const [step, setStep] = useState<ConnectStep>(reconnect ? "signin" : "client");
  const [driveId, setDriveId] = useState<number | null>(reconnect?.drive.id ?? null);
  const [form, setForm] = useState(DEFAULT_DRIVE_FORM);
  const [signIn, setSignIn] = useState<SignIn | null>(reconnect?.signIn ?? null);
  const [mode, setMode] = useState<PasteMode>("address");
  const [pasted, setPasted] = useState("");
  const [result, setResult] = useState<CloudDrive | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const run = async (work: () => Promise<void>, stage: "create" | "connect" | "authorize") => {
    setBusy(true);
    setError(null);
    try {
      await work();
    } catch (e) {
      setError(cloudErrorText(stage, e));
    } finally {
      setBusy(false);
    }
  };

  const create = () =>
    run(async () => {
      const created = await cloudDrivesApi.create({ name: form.name.trim(), clientId: form.clientId.trim(), clientSecret: form.clientSecret.trim(), provider: "googleDrive" });
      setDriveId(created.drive.id);
      setSignIn(created.signIn);
      setStep("signin");
      onChanged();
      if (!created.signIn) setError(t("files.cloud.error.noRclone"));
    }, "create");

  const restart = async () => {
    if (driveId !== null) await run(async () => setSignIn(await cloudDrivesApi.connect(driveId)), "connect");
  };

  const finish = () =>
    run(async () => {
      if (driveId === null) return;
      const body = mode === "address" ? { redirectUrl: pasted.trim() } : { token: pasted.trim() };
      setResult(await cloudDrivesApi.authorize(driveId, body));
      setStep("done");
      onChanged();
    }, "authorize");

  return { step, form, setForm, signIn, mode, setMode, pasted, setPasted, result, error, busy, create, restart, finish };
}
