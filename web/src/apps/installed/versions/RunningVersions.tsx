import { jobsApi, type ServiceImageDto } from "@/api/appJobs";
import { Button, ListGroup, ListRow, Section } from "@/design";
import { locale, t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import { availableText, runningText, type Text } from "./versions";
import styles from "./RunningVersions.module.css";

type Props = {
  appId: string;
  /** Changes when a job ends, so the versions are read again. */
  refresh: string;
  onTags?: () => void;
};

const say = (text: Text) => t(text.key, text.vars);

/** The build each service runs, and the newer version or build the daily check found. */
export function RunningVersions({ appId, refresh, onTags }: Props) {
  // Ages are counted from when the answer came, which keeps rendering pure.
  const loaded = useAsync(`versions:${appId}:${refresh}`, () => jobsApi.versions(appId).then((data) => ({ data, now: Date.now() })));
  if (!loaded.data || loaded.data.data.services.length === 0) return null;
  const { data, now } = loaded.data;
  return (
    <Section inset={false} title={t("installed.versions.title")} action={onTags && (
      <Button size="sm" variant="plain" onClick={onTags}>{t("installed.advanced.imageTags")}</Button>
    )}>
      <ListGroup>
        {data.services.map((s) => (
          <ServiceRow key={s.service} service={s} now={now} />
        ))}
      </ListGroup>
    </Section>
  );
}

/** Title: the running version. Subtitle: what is newer, else the image (and whether it is pinned). */
function ServiceRow({ service: s, now }: { service: ServiceImageDto; now: number }) {
  const available = availableText(s);
  const image = `${s.service} · ${s.image}${s.tag ? `:${s.tag}` : ""}`;
  const digest = s.kind === "newBuild" && s.availableDigest ? ` (${s.availableDigest})` : "";
  const subtitle = available ? (
    <span className={styles.available}>{`${say(available)}${digest}`}</span>
  ) : s.pinned ? (
    `${t("installed.versions.pinned")} · ${image}`
  ) : (
    image
  );
  return <ListRow title={say(runningText(s, now, locale))} subtitle={subtitle} />;
}
