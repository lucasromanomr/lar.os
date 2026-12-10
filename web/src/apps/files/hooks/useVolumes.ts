import { useEffect, useState } from "react";
import { volumesApi, type Volume } from "@/api/volumes";

/** How often the sidebar looks for drives that were plugged in or shares that came back. */
const REFRESH_MS = 15_000;

/** Mounted USB drives and network shares, refreshed while the app is open. */
export function useVolumes(): Volume[] {
  const [volumes, setVolumes] = useState<Volume[]>([]);
  useEffect(() => {
    let live = true;
    const load = () => volumesApi.list().then((list) => live && setVolumes(list), () => {});
    void load();
    const timer = setInterval(load, REFRESH_MS);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, []);
  return volumes;
}
