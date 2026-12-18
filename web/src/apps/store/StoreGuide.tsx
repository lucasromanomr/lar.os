import { Card, LinkButton, Section } from "@/design";
import { ExternalLink } from "@/design/icons";
import { t } from "@/i18n";
import type { selectionGuide } from "./selection";
import styles from "./Detail.module.css";

/** A practical first task and the data to protect, available before or after installing. */
export function StoreGuide({ guide }: { guide: NonNullable<ReturnType<typeof selectionGuide>> }) {
  return (
    <Section inset={false} title={t("apps.store.guide")}>
      <Card as="article" className={styles.guide}>
        <h4>{guide.title}</h4>
        <ol>
          {guide.steps.split("\n").map((step) => <li key={step}>{step}</li>)}
        </ol>
        <h5>{t("apps.store.guide.storage")}</h5>
        <p>{guide.storage}</p>
        <LinkButton href={guide.project} target="_blank" rel="noopener noreferrer" icon={<ExternalLink aria-hidden="true" />}>
          {t("apps.store.guide.project")}
        </LinkButton>
      </Card>
    </Section>
  );
}
