import { Pencil, Plus, Trash2 } from "@/design/icons";
import { useCallback, useState } from "react";
import { activityApi } from "@/api/activity";
import type { ActivityChangeDto } from "@/api/generated/ActivityChangeDto";
import { AppIcon, Button, ListGroup, ListRow, type Tone } from "@/design";
import { locale, t } from "@/i18n";
import { relativeTime } from "../account/sessionText";
import shared from "../Settings.module.css";
import { useResource } from "../useResource";
import { describeChange } from "./describe";
import styles from "./Activity.module.css";

const VERB_LOOK = { add: { icon: Plus, tone: "green" }, edit: { icon: Pencil, tone: "blue" }, remove: { icon: Trash2, tone: "red" } } as const;

function Row({ c, now }: { c: ActivityChangeDto; now: number }) {
  const text = describeChange(c);
  const look = VERB_LOOK[text.verb];
  const area = text.area ? t(`settings.activity.area.${text.area}`) : text.raw;
  const when = relativeTime(c.at, now, locale) ?? t("notifications.now");
  const meta = [c.user, when, c.address].filter(Boolean).join(" · ");
  return (
    <ListRow leading={<AppIcon icon={look.icon} tone={look.tone as Tone} size={30} />}
      title={`${t(`settings.activity.verb.${text.verb}`)} · ${area}`}
      subtitle={<span className={styles.lines}>{text.detail && <span className={styles.detail}>{text.detail}</span>}<span>{meta}</span></span>} />
  );
}

/** Settings > Activity: every change made through LarOS, newest first, with who and from where. */
export function ActivityPage() {
  const first = useResource(useCallback(() => activityApi.page(), []));
  const [older, setOlder] = useState<{ items: ActivityChangeDto[]; next: number | null } | null>(null);
  const [busy, setBusy] = useState(false);
  const [now] = useState(() => Date.now());
  const items = [...(first.data?.items ?? []), ...(older?.items ?? [])];
  const next = older ? older.next : first.data?.next ?? null;

  const more = () => {
    if (next === null) return;
    setBusy(true);
    activityApi.page(next).then(
      (page) => setOlder((o) => ({ items: [...(o?.items ?? []), ...page.items], next: page.next })),
      () => {},
    ).finally(() => setBusy(false));
  };

  return (
    <div className={shared.page}>
      <ListGroup anchor="settings.activity.list" title={t("settings.activity.list")} footer={t("settings.activity.hint")}>
        {first.data && items.length === 0 && <li className={styles.empty}>{t("settings.activity.empty")}</li>}
        {items.map((c) => <Row key={c.id} c={c} now={now} />)}
        {next !== null && (
          <li className={styles.moreRow}><Button size="sm" disabled={busy} onClick={more}>{t("settings.activity.more")}</Button></li>
        )}
      </ListGroup>
    </div>
  );
}
