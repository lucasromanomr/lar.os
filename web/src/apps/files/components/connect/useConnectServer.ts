import { useState } from "react";
import { ApiError } from "@/api/client";
import { remoteMountsApi } from "@/api/remoteMounts";
import type { MessageKey } from "@/i18n";
import { type ServerForm, EMPTY_SERVER, mountProblemKey, splitAddress, toMountRequest } from "../../lib/connectServer";

/** The "Connect to Server…" form: find the shares of a host, then mount one under Volumes. */
export function useConnectServer(onConnected: () => void) {
  const [form, setForm] = useState<ServerForm>(EMPTY_SERVER);
  const [found, setFound] = useState<string[]>([]);
  const [busy, setBusy] = useState<"find" | "connect" | null>(null);
  const [error, setError] = useState<MessageKey | null>(null);

  const find = async () => {
    const ready = splitAddress(form);
    setForm(ready);
    setBusy("find");
    setError(null);
    try {
      const { shares } = await remoteMountsApi.discover({ host: ready.host, kind: ready.kind });
      setFound(shares);
      if (shares.length === 0) setError("files.connect.error.noneFound");
      else if (!ready.share && shares.length === 1) setForm({ ...ready, share: shares[0] ?? "" });
    } catch (failure) {
      setFound([]);
      setError(failure instanceof ApiError && failure.code === "unavailable" ? "files.connect.error.helper" : "files.connect.error.noneFound");
    }
    setBusy(null);
  };

  const connect = async () => {
    const ready = splitAddress(form);
    setBusy("connect");
    setError(null);
    try {
      const mount = await remoteMountsApi.create(toMountRequest(ready));
      const problem = mountProblemKey(mount);
      if (problem) {
        // A mount that failed stays saved on the server; drop it so a corrected try can reuse the name.
        await remoteMountsApi.remove(mount.id).catch(() => {});
        setError(problem);
      } else {
        onConnected();
      }
    } catch (failure) {
      setError(mountProblemKey(failure));
    }
    setBusy(null);
  };

  return { form, setForm, found, busy, error, find, connect };
}
