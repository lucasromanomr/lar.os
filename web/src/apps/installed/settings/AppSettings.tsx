import { jobsApi } from "@/api/appJobs";
import { useAsync } from "@/lib/useAsync";
import { SettingsForm } from "./SettingsForm";

/** Per-app settings: automatic updates, restart policy, memory, network and read-only folders. */
export function AppSettings({ appId, busy }: { appId: string; busy: boolean }) {
  const loaded = useAsync(`settings:${appId}`, () => jobsApi.settings(appId));
  const gpu = useAsync("gpu", () => jobsApi.gpu());
  return loaded.data ? <SettingsForm key={appId} appId={appId} initial={loaded.data} gpu={gpu.data ?? null} busy={busy} /> : null;
}
