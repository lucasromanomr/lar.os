import { useCallback } from "react";
import type { RemoteMountDto } from "@/api/generated/RemoteMountDto";
import type { RemoteMountListDto } from "@/api/generated/RemoteMountListDto";
import { remoteMountsApi } from "@/api/remoteMounts";
import { useResource } from "../useResource";

/** Saved network locations, whether the helpers are installed, and list updates. */
export type RemoteMountsData = {
  list: RemoteMountListDto | null;
  failed: boolean;
  /** Puts a changed or new entry in the list without a reload. */
  upsert: (mount: RemoteMountDto) => void;
  /** Drops an entry that was deleted. */
  drop: (id: number) => void;
};

/** Loads the remote mounts once; callers update the list with what each call answers. */
export function useRemoteMounts(): RemoteMountsData {
  const load = useCallback(() => remoteMountsApi.list(), []);
  const { data, failed, set } = useResource(load);

  const upsert = useCallback((mount: RemoteMountDto) => {
    set((current) => {
      if (!current) return current;
      const known = current.mounts.some((m) => m.id === mount.id);
      return { ...current, mounts: known ? current.mounts.map((m) => (m.id === mount.id ? mount : m)) : [...current.mounts, mount] };
    });
  }, [set]);

  const drop = useCallback((id: number) => {
    set((current) => current && { ...current, mounts: current.mounts.filter((m) => m.id !== id) });
  }, [set]);

  return { list: data, failed, upsert, drop };
}
