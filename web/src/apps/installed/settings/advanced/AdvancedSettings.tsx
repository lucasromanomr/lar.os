import { useState } from "react";
import type { AppSettingsDto } from "@/api/appJobs";
import { ComposeEditor } from "./ComposeEditor";
import { GeneralSection } from "./GeneralSection";
import { OverridesSection } from "./OverridesSection";

type Props = {
  appId: string;
  initial: AppSettingsDto;
  busy: boolean;
  /** Changes when a job of the app moves, to reload what the job changed. */
  refresh: string;
};

/** Name and icon, ports, variables, folders, labels and the compose editor of one app. */
export function AdvancedSettings({ appId, initial, busy, refresh }: Props) {
  const [settings, setSettings] = useState(initial);
  return (
    <>
      <div data-section="general">
        <GeneralSection appId={appId} settings={settings} onSaved={setSettings} />
      </div>
      {(["ports", "env", "volumes", "labels"] as const).map((kind) => (
        <div key={kind} data-section={kind}>
          <OverridesSection appId={appId} kind={kind} settings={settings} busy={busy} onSaved={setSettings} />
        </div>
      ))}
      <div data-section="compose">
        <ComposeEditor appId={appId} busy={busy} refresh={refresh} />
      </div>
    </>
  );
}
