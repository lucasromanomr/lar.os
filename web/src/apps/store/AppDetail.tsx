import { CircleAlert } from "@/design/icons";
import { storeApi, type StoreAppDto } from "@/api/apps";
import { AppIcon, Badge, Button, Card, EmptyState, Section, Spinner } from "@/design";
import { t } from "@/i18n";
import { useContext } from "react";
import { DetailFacts } from "./DetailFacts";
import { SourcesContext } from "./installed";
import { SimilarApps } from "./SimilarApps";
import { GetButton } from "./GetButton";
import { appGlyph, categoryName, paragraphs } from "./logic";
import { useAsync } from "@/lib/useAsync";
import styles from "./Detail.module.css";

/** Product page of one app: header band, screenshots, description, what's new, facts and similar apps. */
export function AppDetail({ id, onOpenApp }: { id: string; onOpenApp: (id: string) => void }) {
  const app = useAsync(id, () => storeApi.app(id));
  if (app.failed) {
    return <EmptyState icon={CircleAlert} title={t("common.loadFailed")} actions={<Button onClick={app.reload}>{t("common.retry")}</Button>} />;
  }
  if (!app.data) return <Spinner label={t("common.loading")} className={styles.spinner} />;
  return <DetailBody app={app.data} onOpenApp={onOpenApp} />;
}

function DetailBody({ app, onOpenApp }: { app: StoreAppDto; onOpenApp: (id: string) => void }) {
  const glyph = appGlyph(app.category);
  const thirdParty = useContext(SourcesContext).get(app.storeId)?.builtin === false;
  return (
    <article className={styles.detail}>
      <header className={`${styles.band} sq`} data-tone={glyph.tone}>
        <div className={styles.hero}>
          <span className={styles.icon}>
            <AppIcon icon={glyph.icon} tone={glyph.tone} size={112} src={app.icon || null} className={styles.iconTile} />
          </span>
          <div className={styles.heroText}>
            <h2 className={styles.name}>{app.name}</h2>
            <p className={styles.tagline}>{app.tagline}</p>
            <p className={styles.developer}>
              {app.developer || app.author}
              {thirdParty && <Badge className={styles.sourceBadge}>{t("apps.store.sources.thirdParty")}</Badge>}
            </p>
            <div className={styles.heroActions}>
              <GetButton app={app} size="md" />
            </div>
          </div>
        </div>
        <dl className={styles.strip}>
          <Meta label={t("apps.store.category")} value={categoryName(app.category)} />
          <Meta label={t("apps.store.version")} value={app.version} />
          <Meta label={t("apps.store.architectures")} value={app.architectures.join(", ") || t("apps.store.anyArch")} />
        </dl>
      </header>

      {app.screenshots.length > 0 && (
        <ul className={styles.shots} aria-label={t("apps.store.screenshots")}>
          {app.screenshots.map((src) => (
            <li key={src} className={`${styles.shot} sq`}>
              <img src={src} alt="" loading="lazy" />
            </li>
          ))}
        </ul>
      )}

      {app.description && (
        <Section inset={false} title={t("apps.store.about")}>
          <div className={styles.prose}>
            {paragraphs(app.description).map((p) => (
              <p key={p}>{p}</p>
            ))}
          </div>
        </Section>
      )}

      {app.releaseNotes && (
        <Section inset={false} title={t("apps.store.whatsNew")}>
          <Card>
            <p className={styles.version}>{t("apps.store.versionN", { version: app.version })}</p>
            <p className={styles.notes}>{app.releaseNotes}</p>
          </Card>
        </Section>
      )}

      <DetailFacts app={app} />
      <SimilarApps app={app} onOpenApp={onOpenApp} />
    </article>
  );
}

function Meta({ label, value }: { label: string; value: string }) {
  if (!value) return null;
  return (
    <div className={styles.meta}>
      <dt>{label}</dt>
      <dd>{value}</dd>
    </div>
  );
}
