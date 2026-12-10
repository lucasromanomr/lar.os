import { useState } from "react";
import { cloudDrivesApi, type CloudDrive } from "@/api/cloudDrives";
import type { Reconnect } from "./useConnectDrive";
import { cloudErrorText } from "../lib/cloudErrors";

/** Which dialog the cloud view shows: none, add a drive, sign in again, or confirm removal. */
export type DriveDialog = { kind: "add" } | { kind: "reconnect"; start: Reconnect } | { kind: "remove"; drive: CloudDrive } | null;

/** Mount, unmount, remove and reconnect, each reloading the list and reporting refusals as a notice. */
export function useDriveActions(reload: () => void, onNotice: (text: string | null) => void) {
  const [dialog, setDialog] = useState<DriveDialog>(null);
  const act = async (work: () => Promise<unknown>, step: "connect" | "change") => {
    try {
      await work();
    } catch (e) {
      onNotice(cloudErrorText(step, e));
    }
    reload();
  };
  return {
    dialog,
    setDialog,
    mount: (drive: CloudDrive) => act(() => cloudDrivesApi.mount(drive.id), "change"),
    unmount: (drive: CloudDrive) => act(() => cloudDrivesApi.unmount(drive.id), "change"),
    remove: (drive: CloudDrive) => act(() => cloudDrivesApi.remove(drive.id), "change"),
    reconnect: (drive: CloudDrive) =>
      act(async () => setDialog({ kind: "reconnect", start: { drive, signIn: await cloudDrivesApi.connect(drive.id) } }), "connect"),
  };
}

export type DriveActions = ReturnType<typeof useDriveActions>;
