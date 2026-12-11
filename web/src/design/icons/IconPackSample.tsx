import { HugeiconsIcon } from "@hugeicons/react";
import * as H from "@hugeicons/core-free-icons";
import type { IconPack } from "../theme/iconPack";
import { PackSvg } from "./PackSvg";
import type { IconPackData } from "./packStore";
import samples from "./packs/samples.json";

// The same four icons as samples.json, as Hugeicons draws them in catalog.ts.
const HUGE = { Folder: H.Folder01Icon, Music: H.MusicNote01Icon, Settings: H.Settings02Icon, Camera: H.Camera01Icon };
const SAMPLES = samples as Record<string, IconPackData>;

/** A few icons drawn by `pack`, whatever pack is in use: the preview on its Settings card. */
export function IconPackSample({ pack, size = 22 }: { pack: IconPack; size?: number }) {
  const data = SAMPLES[pack];
  if (!data) {
    return (
      <>
        {Object.entries(HUGE).map(([name, icon]) => (
          <HugeiconsIcon key={name} icon={icon} size={size} strokeWidth={1.75} aria-hidden />
        ))}
      </>
    );
  }
  return (
    <>
      {Object.entries(data.icons).map(([name, body]) => (
        <PackSvg key={name} pack={data} body={body} size={size} strokeWidth={1.75} />
      ))}
    </>
  );
}
