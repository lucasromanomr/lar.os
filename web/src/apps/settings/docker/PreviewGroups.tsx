import { useState } from "react";
import type { CleanupPlanDto } from "@/api/generated/CleanupPlanDto";
import { AppIcon, Button, ListGroup, ListRow } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { CATEGORY_ICON } from "./categoryIcons";
import { groupPlan, type PlanGroup, shortName } from "./dockerLogic";
import styles from "./Docker.module.css";

/** Rows shown per category before "Show all". */
const FIRST_ROWS = 5;

/** The preview: per category, what goes (largest first) and, folded away, what stays and why. */
export function PreviewGroups({ plan }: { plan: CleanupPlanDto }) {
  const groups = groupPlan(plan);
  if (groups.length === 0) return <p className={styles.callout}>{t("settings.docker.previewEmpty")}</p>;
  return <>{groups.map((g) => <Group key={g.category.kind} group={g} />)}</>;
}

function Group({ group }: { group: PlanGroup }) {
  const [all, setAll] = useState(false);
  const { category, remove, kept } = group;
  const shown = all ? remove : remove.slice(0, FIRST_ROWS);
  const nameOf = (name: string, kind: string) => (kind === "buildCache" ? t("settings.docker.buildCacheItem") : shortName(name));
  return (
    <ListGroup className="enter"
      title={<span className={styles.groupTitle}>
        <span className={styles.groupName}><AppIcon icon={CATEGORY_ICON[category.kind]} tone={category.tone} size={24} />{t(`settings.docker.category.${category.usage}`)}</span>
        <span className={styles.groupSize}>{formatBytes(group.bytes, locale)}</span>
      </span>}
      footer={kept.length > 0 ? <Kept group={group} /> : undefined}
    >
      {remove.length === 0 && <ListRow title={<span className={styles.muted}>{t("settings.docker.categoryNone")}</span>} />}
      {shown.map((item) => (
        <ListRow key={item.id} title={<span className={styles.itemName} data-plain={item.kind === "buildCache" || undefined} title={item.name}>{nameOf(item.name, item.kind)}</span>}
          trailing={<span className={styles.itemSize}>{formatBytes(item.sizeBytes, locale)}</span>} />
      ))}
      {remove.length > FIRST_ROWS && (
        <li className={styles.more}>
          <Button variant="plain" size="sm" onClick={() => setAll((v) => !v)}>
            {all ? t("settings.docker.showLess") : t("settings.docker.showAll", { count: remove.length })}
          </Button>
        </li>
      )}
    </ListGroup>
  );
}

function Kept({ group }: { group: PlanGroup }) {
  return (
    <details className={styles.kept}>
      <summary>{t("settings.docker.kept", { count: group.kept.length })}</summary>
      <ul>
        {group.kept.map(({ item, reason }) => (
          <li key={item.id}>
            <span className={styles.itemName} title={item.name}>{shortName(item.name)}</span>
            <span className={styles.reason}>{t(`settings.docker.reason.${reason}`)}</span>
          </li>
        ))}
      </ul>
    </details>
  );
}
