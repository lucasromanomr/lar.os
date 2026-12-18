import { useMemo, useState } from "react";
import type { JournalSource } from "@/api/journal";
import { LogFeedViewer } from "@/apps/installed/logs/LogFeedViewer";
import { ChoiceField, Section } from "@/design";
import { locale, t } from "@/i18n";
import { journalFeed } from "./journalFeed";
import styles from "./Advanced.module.css";

const SOURCES: readonly JournalSource[] = ["lar", "kernel", "system"];

/** The LarOS service's log, the kernel's or the whole machine's, live, with search and download. */
export function SystemLogsGroup() {
  const [source, setSource] = useState<JournalSource>("lar");
  const feed = useMemo(() => journalFeed(source, locale), [source]);
  const options = SOURCES.map((value) => ({ value, label: t(`settings.advanced.systemLogs.${value}`) }));
  return (
    <Section anchor="settings.advanced.systemLogs" inset={false} title={t("settings.advanced.systemLogs")}>
      <ChoiceField label={t("settings.advanced.systemLogs")} options={options} value={source} onChange={setSource} />
      <LogFeedViewer key={source} feed={feed} />
      <p className={styles.hint}>{t(`settings.advanced.systemLogs.${source}.hint`)}</p>
    </Section>
  );
}
