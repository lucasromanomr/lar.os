import { useLayoutEffect, useRef } from "react";
import { requestOpenApp } from "@/apps/openRequests";
import { AppIcon, Button, Card } from "@/design";
import { ChevronDown } from "@/design/icons";
import { t } from "@/i18n";
import { openGlobalSearch } from "@/shell/common/search/GlobalSearch";
import { openSettingsPage } from "../navigation";
import type { Destination } from "../settingSearch";
import shared from "../Settings.module.css";
import { type Topic, topicTitle, visibleTopics } from "./topics";
import styles from "./Tutorials.module.css";

/** Local guides with shortcuts to the real screens. Reading never starts a task. */
export function TutorialsPage({ target }: { target?: Destination | null }) {
  return (
    <div className={shared.page}>
      <p className={styles.intro}>{t("tutorials.intro")}</p>
      <div className={styles.topics}>
        {visibleTopics().map((topic) => <Lesson key={topic.id} topic={topic} target={target} />)}
      </div>
    </div>
  );
}

function Lesson({ topic, target }: { topic: Topic; target?: Destination | null }) {
  const details = useRef<HTMLDetailsElement>(null);
  const title = topicTitle(topic);
  useLayoutEffect(() => {
    // A fresh result must also reopen a lesson the reader just collapsed.
    if (details.current && target?.anchor === title) details.current.open = true;
  }, [target, title]);

  const open = () => {
    if (topic.id === "search") openGlobalSearch();
    else if ("page" in topic) openSettingsPage(topic.page);
    else requestOpenApp(topic.app);
  };

  return (
    <Card as="article" data-anchor={title} padding="none">
      <details className={styles.lesson} ref={details}>
        <summary>
          <AppIcon icon={topic.icon} tone={topic.tone} size={32} />
          <span className={styles.headline}>
            {t(title)}
            <span className={styles.reason}>{t(`tutorials.${topic.id}.why`)}</span>
          </span>
          <ChevronDown aria-hidden="true" className={styles.chevron} />
        </summary>
        <div className={styles.body}>
          <ol>
            {([1, 2, 3] as const).map((step) => <li key={step}>{t(`tutorials.${topic.id}.${step}`)}</li>)}
          </ol>
          <Button onClick={open} variant="primary">{t("tutorials.open", { name: t(topic.label) })}</Button>
        </div>
      </details>
    </Card>
  );
}
