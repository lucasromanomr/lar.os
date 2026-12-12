import { useState } from "react";
import { Badge, Card, LinkButton, SearchField, Section, Select, Sheet } from "@/design";
import { ExternalLink } from "@/design/icons";
import { isMessageKey, locale, t } from "@/i18n";
import directory from "./directory.json";
import { categoryName } from "./logic";
import { DeviceGuide } from "./devices/DeviceGuide";
import { guideFor } from "./devices/guides";
import styles from "./Directory.module.css";

const categories = [...new Set(directory.apps.map((app) => app.category))];
const date = new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeZone: "UTC" });

function fold(text: string) {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLocaleLowerCase(locale);
}

function purpose(repo: string) {
  const key = "apps.store.directory.app." + repo;
  return isMessageKey(key) ? t(key) : "";
}

function guideTitle(repo: string) {
  const guide = guideFor(repo);
  return guide ? t(`devices.${guide.id}.title`) : "";
}

/** An offline reading list. Project links never grant a third party an install action. */
export function AppDirectory({ onClose }: { onClose: () => void }) {
  const [category, setCategory] = useState("");
  const [query, setQuery] = useState("");
  const term = fold(query.trim());
  const matches = directory.apps.filter((app) =>
    (!category || category === app.category) && fold([app.name, categoryName(app.category), purpose(app.repo), guideTitle(app.repo)].join(" ")).includes(term),
  );
  const options = categories.map((value) => ({ value, label: categoryName(value) }));
  return (
    <Sheet open onOpenChange={(open) => { if (!open) onClose(); }} size="lg" closeLabel={t("common.close")}
      title={t("apps.store.directory.title", { count: directory.apps.length })}
      description={t("apps.store.directory.note", { date: date.format(new Date(directory.checked)) })}>
      <div className={styles.controls}>
        <SearchField value={query} onChange={setQuery} placeholder={t("apps.store.directory.search")} clearLabel={t("common.clear")} />
        <Select label={t("apps.store.category")} hideLabel value={category} onChange={setCategory}
          options={[{ value: "", label: t("apps.store.directory.categories") }, ...options]} />
      </div>
      <div className={styles.groups}>
        {matches.length === 0 && <p role="status">{t("apps.store.noResults")}</p>}
        {categories.map((group) => {
          const apps = matches.filter((app) => app.category === group);
          return apps.length > 0 && (
            <Section key={group} inset={false} title={categoryName(group)} layout="grid" minItemWidth={310}>
              {apps.map((app) => <Project key={app.repo} app={app} onClose={onClose} />)}
            </Section>
          );
        })}
      </div>
    </Sheet>
  );
}

function Project({ app, onClose }: { app: typeof directory.apps[number]; onClose: () => void }) {
  const guide = guideFor(app.repo);
  const releases = `https://github.com/${app.repo}/releases`;
  return (
    <Card as="article" className={styles.project}>
      <h4>{app.name}</h4>
      <p>{purpose(app.repo)}</p>
      <div className={styles.release}>
        <a href={`${releases}/tag/${encodeURIComponent(app.tag)}`} target="_blank" rel="noopener noreferrer">
          <Badge>{app.tag}</Badge>
        </a>
        <time dateTime={app.released}>{date.format(new Date(app.released))}</time>
      </div>
      {guide && <DeviceGuide project={app.name} guide={guide} closeDirectory={onClose} />}
      <div className={styles.links}>
        <LinkButton size="sm" href={app.guide} target="_blank" rel="noopener noreferrer">{t("apps.store.directory.docs")}</LinkButton>
        <LinkButton size="sm" variant="plain" icon={<ExternalLink aria-hidden="true" />} href={`${releases}/latest`} target="_blank" rel="noopener noreferrer">
          {t("apps.store.directory.latest")}
        </LinkButton>
      </div>
    </Card>
  );
}
