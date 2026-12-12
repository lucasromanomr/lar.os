import type { StoreAppSummaryDto } from "@/api/apps";
import { AppIcon } from "@/design";
import { isFinished } from "@/lib/appJobs/jobs";
import { jobPresence } from "@/lib/appJobs/presence";
import { PresenceIcon } from "@/lib/appJobs/PresenceIcon";
import { useAppJob } from "@/lib/appJobs/useAppEvents";
import { useInstalled } from "./installed";
import { appGlyph } from "./logic";

/** The catalog picture keeps the source's branding and follows its installed app's activity. */
export function StoreIcon({ app, size, className }: { app: StoreAppSummaryDto; size: number; className?: string }) {
  const installed = useInstalled(app.id);
  const job = useAppJob(installed?.id ?? app.id);
  const active = job && !isFinished(job.phase) ? job : undefined;
  const presence = active ? jobPresence(active.kind, active.phase) : installed?.presence;
  const glyph = appGlyph(app.category);
  const icon = <AppIcon icon={glyph.icon} tone={glyph.tone} size={size} src={app.icon || null} className={className} />;
  if (!presence || presence === "running") return icon;
  return (
    <PresenceIcon presence={presence} progress={active?.progress ?? installed?.progress ?? null} ghost={!installed}>
      {icon}
    </PresenceIcon>
  );
}
