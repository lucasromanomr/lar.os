import type { StoreAppDto } from "@/api/apps";
import { Card, Section } from "@/design";
import { locale, t } from "@/i18n";
import { SELECTION } from "./selection";
import styles from "./Verification.module.css";

const date = new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeZone: "UTC" });

function Check({ label, day }: { label: string; day: string | null }) {
  return (
    <div className={styles.row}>
      <dt>{label}</dt>
      <dd>{day
        ? <time dateTime={day}>{date.format(new Date(day))}</time>
        : <span className={styles.muted}>{t("apps.store.readiness.untested")}</span>}
      </dd>
    </div>
  );
}

/** A registry listing, a tested install and a tested restore are three different claims. */
export function StoreVerification({ app }: { app: Pick<StoreAppDto, "storeId" | "verification" | "version"> }) {
  const proof = app.verification;
  if (app.storeId !== SELECTION || !proof) return null;
  return (
    <Section inset={false} title={t("apps.store.readiness.review", { version: app.version })}>
      <Section inset={false} layout="grid" minItemWidth={255}>
        {proof.platforms.map((platform) => (
          <Card key={platform.arch} className={styles.platform}>
            <h4>{platform.arch === "amd64" ? "x86_64" : platform.arch.toUpperCase()}</h4>
            <dl className={styles.checks}>
              <Check label={t("apps.store.readiness.image")} day={proof.checked} />
              <Check label={t("apps.store.readiness.install")} day={platform.installed} />
              <Check label={t("apps.store.readiness.restore")} day={platform.restored} />
            </dl>
          </Card>
        ))}
      </Section>
      <details className={styles.identity}>
        <summary>{t("apps.store.readiness.identity")}</summary>
        <code>{proof.image}</code>
        <code>{proof.index}</code>
        {proof.platforms.map((p) => <code key={p.arch}>{p.arch} · {p.manifest}</code>)}
      </details>
    </Section>
  );
}
