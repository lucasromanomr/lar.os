import { sourceName } from "./selection";
import type { StoreAppDto } from "@/api/apps";
import { useContext } from "react";
import { Section } from "@/design";
import { t } from "@/i18n";
import { SourcesContext } from "./installed";
import { categoryName } from "./logic";
import styles from "./Detail.module.css";

/** The Information block: a card of label and value cells split by hairlines. */
export function DetailFacts({ app }: { app: StoreAppDto }) {
  const catalog = useContext(SourcesContext).get(app.storeId);
  const source = catalog ? sourceName(catalog) : app.storeId === "casaos" ? t("apps.store.known.builtin") : app.storeId;
  return (
    <Section inset={false} title={t("apps.store.information")}>
      <dl className={`${styles.facts} sq`}>
        <Fact label={t("apps.store.developer")} value={app.developer || app.author} />
        <Fact label={t("apps.store.category")} value={categoryName(app.category)} />
        <Fact label={t("apps.store.version")} value={app.version} />
        <Fact label={t("apps.store.updated")} value={app.updatedAt ?? ""} />
        <Fact label={t("apps.store.architectures")} value={app.architectures.join(", ") || t("apps.store.anyArch")} />
        <Fact label={t("apps.store.source")} value={source} />
        <Fact label={t("apps.store.systemAccess")} value={t(app.systemAccess ? "apps.store.systemAccess.yes" : "apps.store.systemAccess.no")} />
        <Fact label={t("apps.store.webPort")} value={app.webPort === null ? t("apps.store.noWebPage") : String(app.webPort)} />
      </dl>
    </Section>
  );
}

function Fact({ label, value }: { label: string; value: string }) {
  if (!value) return null;
  return (
    <div className={styles.fact}>
      <dt>{label}</dt>
      <dd>{value}</dd>
    </div>
  );
}
