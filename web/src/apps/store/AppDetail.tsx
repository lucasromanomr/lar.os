import { Screenshots } from "./Screenshots";
import { StoreVerification } from "./StoreVerification";
import { StoreGuide } from "./StoreGuide";
import { SELECTION, selectionGuide } from "./selection";
import { sameRecipe, useSavedApps } from "./SavedApps";
import { CircleAlert, FolderPin, Check } from "@/design/icons";
import { storeApi, type StoreAppDto } from "@/api/apps";
import { StoreIcon } from "./StoreIcon";
import { Badge, Button, Card, EmptyState, LoadingView, Section } from "@/design";
import { t } from "@/i18n";
import { lazy, Suspense, useContext } from "react";
import { DetailFacts } from "./DetailFacts";
import { SourcesContext } from "./installed";
import { SimilarApps } from "./SimilarApps";
import { GetButton } from "./GetButton";
import { appGlyph, categoryName, paragraphs } from "./logic";
import { useAsync } from "@/lib/useAsync";
import styles from "./Detail.module.css";

const DirectoryLinks = lazy(() => import("./DirectoryLinks").then((module) => ({ default: module.DirectoryLinks })));

/** Product page of one app: header band, screenshots, description, what's new, facts and similar apps. */
export function AppDetail({ id, onOpenApp }: { id: string; onOpenApp: (id: string) => void }) {
  const app = useAsync(id, () => storeApi.app(id));
  if (app.failed) {
    return <EmptyState icon={CircleAlert} title={t("common.loadFailed")} actions={<Button onClick={app.reload}>{t("common.retry")}</Button>} />;
  }
  if (!app.data) return <LoadingView label={t("common.loading")} />;
  return <DetailBody app={app.data} onOpenApp={onOpenApp} />;
}

function DetailBody({ app, onOpenApp }: { app: StoreAppDto; onOpenApp: (id: string) => void }) {
  const { items, toggle, temporary } = useSavedApps();
  const saved = items.some((item) => sameRecipe(item, app));
  const glyph = appGlyph(app.category);
  const guide = selectionGuide(app);
  const images = app.screenshots.length || !app.thumbnail ? app.screenshots : [app.thumbnail];
  const thirdParty = useContext(SourcesContext).get(app.storeId)?.builtin === false;
  return (
    <article className={styles.detail}>
      <header className={`${styles.band} sq`} data-tone={glyph.tone}>
        <div className={styles.hero}>
          <span className={styles.icon}>
            <StoreIcon app={app} size={112} className={styles.iconTile} />
          </span>
          <div className={styles.heroText}>
            <h2 className={styles.name}>{app.name}</h2>
            <p className={styles.tagline}>{app.tagline}</p>
            <p className={styles.developer}>
              {app.developer || app.author}
              {app.storeId === SELECTION && <Badge className={styles.sourceBadge}>{t("apps.store.selection")}</Badge>}
              {thirdParty && <Badge className={styles.sourceBadge}>{t("apps.store.sources.thirdParty")}</Badge>}
            </p>
            <div className={styles.heroActions}>
              <GetButton app={app} size="md" />
              <Button aria-pressed={saved} title={t(saved ? "apps.store.saved.removeNamed" : "apps.store.saved.addHint", { name: app.name })}
                variant={saved ? "plain" : "secondary"} icon={saved ? <Check className={styles.saved} aria-hidden="true" /> : <FolderPin aria-hidden="true" />}
                onClick={() => toggle(app)}>
                {t(saved ? "apps.store.saved.on" : "apps.store.saved.add")}
              </Button>
              {temporary && <span role="status">{t("apps.store.saved.temporary")}</span>}
            </div>
          </div>
        </div>
        <dl className={styles.strip}>
          <Meta label={t("apps.store.category")} value={categoryName(app.category)} />
          <Meta label={t("apps.store.version")} value={app.version} />
          <Meta label={t("apps.store.architectures")} value={app.architectures.join(", ") || t("apps.store.anyArch")} />
        </dl>
      </header>

      <Screenshots images={images} name={app.name} captions={guide?.captions} />

      {app.description && (
        <Section inset={false} title={t("apps.store.about")}>
          <div className={styles.prose}>
            {paragraphs(app.description).map((p) => (
              <p key={p}>{p}</p>
            ))}
          </div>
        </Section>
      )}

      {guide && <StoreGuide guide={guide} />}
      {app.storeId === SELECTION && !guide && (
        <Suspense fallback={null}>
          <DirectoryLinks app={app} onOpenApp={onOpenApp} />
        </Suspense>
      )}

      {app.releaseNotes && (
        <Section inset={false} title={t("apps.store.whatsNew")}>
          <Card>
            <p className={styles.version}>{t("apps.store.versionN", { version: app.version })}</p>
            <p className={styles.notes}>{app.releaseNotes}</p>
          </Card>
        </Section>
      )}

      <StoreVerification app={app} />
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
