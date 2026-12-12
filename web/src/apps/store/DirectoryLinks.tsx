import type { StoreAppDto } from "@/api/apps";
import { Card, LinkButton, Section } from "@/design";
import { ExternalLink } from "@/design/icons";
import { locale, t } from "@/i18n";
import { DeviceGuide } from "./devices/DeviceGuide";
import { guideFor } from "./devices/guides";
import directory from "./directory.json";
import { projectFor } from "./directoryApps";
import styles from "./Directory.module.css";

const date = new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeZone: "UTC" });

/** Publisher links describe the upstream release, which can differ from the installable image. */
export function DirectoryLinks({ app, onOpenApp }: { app: StoreAppDto; onOpenApp: (id: string) => void }) {
  const project = projectFor(app);
  if (!project) return null;
  const guide = guideFor(project.repo);
  const releases = `https://github.com/${project.repo}/releases`;
  return (
    <Section inset={false} title={t("apps.store.directory.resources")}>
      <Card className={styles.project}>
        <div className={styles.links}>
          {guide && <DeviceGuide project={app.name} guide={guide} onOpenApp={onOpenApp} />}
          <LinkButton size="sm" href={project.guide} target="_blank" rel="noopener noreferrer">
            {t("apps.store.directory.docs")}
          </LinkButton>
          <LinkButton size="sm" variant="plain" icon={<ExternalLink aria-hidden="true" />} href={`${releases}/latest`} target="_blank" rel="noopener noreferrer">
            {t("apps.store.directory.latest")}
          </LinkButton>
        </div>
        <div className={styles.release}>
          <span>{t("apps.store.directory.note", { date: date.format(new Date(directory.checked)) })}</span>
          <LinkButton size="sm" variant="plain" href={`${releases}/tag/${encodeURIComponent(project.tag)}`} target="_blank" rel="noopener noreferrer">
            {project.tag}
          </LinkButton>
          <time dateTime={project.released}>{date.format(new Date(project.released))}</time>
        </div>
      </Card>
    </Section>
  );
}
