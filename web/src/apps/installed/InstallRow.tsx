import type { JobDto } from "@/api/appJobs";
import { AppIcon, Badge, ListRow, SidebarItem } from "@/design";
import { Boxes } from "@/design/icons";
import { t } from "@/i18n";
import { percent, phaseKey } from "@/lib/appJobs/jobs";
import { JobIcon } from "@/lib/appJobs/PresenceIcon";
import { openAppSettings } from "./openAppSettings";

/** A temporary row opens the live log until the app can have a details page. */
export function InstallRow({ job, sidebar }: { job: JobDto; sidebar?: boolean }) {
  const icon = <JobIcon job={job}><AppIcon icon={Boxes} tone="indigo" size={sidebar ? 28 : 30} src={job.appIcon} /></JobIcon>;
  const log = () => openAppSettings(job.appId, "joblog");
  const progress = job.progress > 0 ? `${percent(job)}%` : undefined;
  if (sidebar) return <SidebarItem label={job.appName} icon={icon} trailing={progress} onSelect={log} />;
  return (
    <ListRow leading={icon} title={job.appName} subtitle={t(phaseKey(job.phase))}
      trailing={progress && <Badge tone="accent">{progress}</Badge>} onClick={log} />
  );
}
