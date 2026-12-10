import { useMemo } from "react";
import { openSettingsPage } from "@/apps/settings/navigation";
import { chooseAppearance } from "@/design/theme/appearance";
import { type Command, buildCommands } from "./commands";

type Options = { openApp: (id: string) => void; showMissionControl: () => void; signOut: () => void };

/** The palette's commands, wired to the desktop; rebuilt only when those actions change. */
export function usePaletteCommands({ openApp, showMissionControl, signOut }: Options): Command[] {
  return useMemo(
    () =>
      buildCommands({
        openApp,
        openSettings: (pageId) => {
          openSettingsPage(pageId);
          openApp("settings");
        },
        setTheme: (theme) => chooseAppearance({ theme }),
        showMissionControl,
        signOut,
      }),
    [openApp, showMissionControl, signOut],
  );
}
