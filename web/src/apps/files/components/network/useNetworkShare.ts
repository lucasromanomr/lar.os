import { useCallback, useState } from "react";
import { api } from "@/api/client";
import { sharesApi } from "@/api/shares";
import type { MessageKey } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import { networkErrorKey } from "../../lib/networkShare";

export type NewShare = { name: string; readOnly: boolean; guestAccess: boolean };

/** The share of one folder (if any), Samba's state and who is signed in, plus create / stop. */
export function useNetworkShare(path: string) {
  const state = useAsync(`network-share\n${path}`, () => Promise.all([sharesApi.overview(), api.authStatus()]));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<MessageKey | null>(null);
  const { reload } = state;

  const attempt = useCallback(
    async (change: () => Promise<unknown>) => {
      setBusy(true);
      setError(null);
      try {
        await change();
        reload();
      } catch (failure) {
        setError(networkErrorKey(failure));
      }
      setBusy(false);
    },
    [reload],
  );

  const [overview, auth] = state.data ?? [];
  const user = auth?.user?.username ?? null;
  return {
    loading: !state.data && !state.failed,
    failed: state.failed,
    status: overview?.status,
    share: overview?.shares.find((s) => s.path === path) ?? null,
    busy,
    error,
    create: (form: NewShare) =>
      attempt(() => sharesApi.create({ path, name: form.name.trim(), readOnly: form.readOnly, guestAccess: form.guestAccess, users: user && !form.guestAccess ? [user] : [] })),
    stop: (id: number) => attempt(() => sharesApi.remove(id)),
  };
}
