import { jobsApi, type ServiceImageDto } from "@/api/appJobs";
import { Badge, ListGroup, ListRow, Section } from "@/design";
import { locale, t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import { availableText, runningText, type Text } from "./versions";

type Props = {
  appId: string;
  /** Changes when a job ends, so the versions are read again. */
  refresh: string;
};

const say = (text: Text) => t(text.key, text.vars);

/** The build each service runs, and the newer version or build the daily check found. */
export function RunningVersions({ appId, refresh }: Props) {
  // Ages are counted from when the answer came, which keeps rendering pure.
  const loaded = useAsync(`versions:${appId}:${refresh}`, () => jobsApi.versions(appId).then((data) => ({ data, now: Date.now() })));
  if (!loaded.data || loaded.data.data.services.length === 0) return null;
  const { data, now } = loaded.data;
  return (
    <Section title={t("installed.versions.title")}>
      <ListGroup>
        {data.services.map((s) => (
          <ServiceRow key={s.service} service={s} now={now} />
        ))}
      </ListGroup>
    </Section>
  );
}

function ServiceRow({ service: s, now }: { service: ServiceImageDto; now: number }) {
  const available = availableText(s);
  const image = `${s.service} · ${s.image}${s.tag ? `:${s.tag}` : ""}`;
  const subtitle = available && s.kind === "newBuild" && s.availableDigest ? `${image} · ${t("installed.versions.newDigest", { build: s.availableDigest })}` : image;
  return (
    <ListRow
      title={say(runningText(s, now, locale))}
      subtitle={subtitle}
      trailing={
        available ? (
          <Badge tone="accent">{say(available)}</Badge>
        ) : s.pinned ? (
          <Badge>{t("installed.versions.pinned")}</Badge>
        ) : undefined
      }
    />
  );
}
