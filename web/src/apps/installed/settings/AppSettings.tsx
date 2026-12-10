import { jobsApi } from "@/api/appJobs";
import { useAsync } from "@/lib/useAsync";
import { AdvancedSettings } from "./advanced/AdvancedSettings";
import { SettingsForm } from "./SettingsForm";

type Props = {
  appId: string;
  busy: boolean;
  /** Changes when a job of the app moves, to reload what the job changed. */
  refresh: string;
};

/**
 * Per-app settings: automatic updates, restart policy, memory, network and read-only folders,
 * then the name, icon, ports, variables, folders, labels and the compose editor.
 */
export function AppSettings({ appId, busy, refresh }: Props) {
  const loaded = useAsync(`settings:${appId}`, () => jobsApi.settings(appId));
  const gpu = useAsync("gpu", () => jobsApi.gpu());
  if (!loaded.data) return null;
  return (
    <>
      <SettingsForm key={appId} appId={appId} initial={loaded.data} gpu={gpu.data ?? null} busy={busy} />
      <AdvancedSettings key={`advanced:${appId}`} appId={appId} initial={loaded.data} busy={busy} refresh={refresh} />
    </>
  );
}
