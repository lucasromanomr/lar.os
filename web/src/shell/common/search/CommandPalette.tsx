import { Search } from "@/design/icons";
import { Dialog } from "radix-ui";
import { type KeyboardEvent, useEffect, useId, useState } from "react";
import { cx, focusWithoutKeyboard, Spinner } from "@/design";
import { t } from "@/i18n";
import type { Command } from "./commands";
import { ResultRow } from "./ResultRow";
import styles from "./CommandPalette.module.css";

/** A block of results; the first (on-device matches) has no heading. */
export type ResultGroup = { id: string; label?: string; items: readonly Command[] };

type Props = {
  onOpenChange: (open: boolean) => void;
  query: string;
  onQuery: (query: string) => void;
  groups: readonly ResultGroup[];
  /** The server is still answering: a spinner shows and "nothing found" waits. */
  loading?: boolean;
};

/**
 * The global search box (⌘K, or the search button): type to find apps, Settings, files, Store
 * apps, links and actions, move with the arrows across every group and run with Enter. A
 * combobox with a listbox, so screen readers follow the highlighted row.
 */
export function CommandPalette({ onOpenChange, query, onQuery, groups, loading = false }: Props) {
  const [active, setActive] = useState(0);
  const listId = useId();
  const results = groups.flatMap((group) => group.items);
  const current = Math.min(active, Math.max(results.length - 1, 0));
  const rowId = (command: Command) => `${listId}-${command.id}`;
  const activeId = results[current] ? rowId(results[current]) : undefined;
  // Focus stays in the input, so the list does not scroll by itself: keep the highlighted row visible.
  useEffect(() => {
    if (activeId) document.getElementById(activeId)?.scrollIntoView?.({ block: "nearest" });
  }, [activeId]);

  const run = (command: Command | undefined) => {
    if (!command) return;
    onOpenChange(false);
    command.run();
  };
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (step && results.length) {
      event.preventDefault();
      setActive((current + step + results.length) % results.length);
    } else if (event.key === "Enter" && !event.nativeEvent.isComposing) {
      event.preventDefault();
      run(results[current]);
    }
  };
  // Where each group starts in the flat list the arrows walk.
  const starts = groups.map((_, i) => groups.slice(0, i).reduce((sum, group) => sum + group.items.length, 0));
  return (
    <Dialog.Root open onOpenChange={onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay className={styles.overlay} />
        <Dialog.Content className={cx(styles.palette, "sq", "material-thick")} aria-describedby={undefined} onOpenAutoFocus={focusWithoutKeyboard}>
          <Dialog.Title className="sr-only">{t("palette.title")}</Dialog.Title>
          <div className={styles.field}>
            <Search className={styles.searchIcon} aria-hidden="true" />
            <input
              className={styles.input}
              type="search"
              enterKeyHint="go"
              autoCapitalize="off"
              autoCorrect="off"
              spellCheck={false}
              role="combobox"
              aria-expanded="true"
              aria-controls={listId}
              aria-activedescendant={activeId}
              aria-label={t("palette.title")}
              placeholder={t("palette.placeholder")}
              value={query}
              onChange={(event) => {
                onQuery(event.currentTarget.value);
                setActive(0);
              }}
              onKeyDown={onKeyDown}
            />
            {loading && <Spinner size={18} label={t("palette.searching")} />}
          </div>
          <div id={listId} role="listbox" aria-label={t("palette.results")} className={styles.list}>
            {groups.map((group, groupIndex) => {
              const start = starts[groupIndex] ?? 0;
              if (group.items.length === 0) return null;
              return (
                <div key={group.id} role="group" aria-label={group.label ?? t("palette.results")}>
                  {group.label && <p className={styles.heading} aria-hidden="true">{group.label}</p>}
                  {group.items.map((command, index) => (
                    <ResultRow key={command.id} id={rowId(command)} command={command} selected={start + index === current} onHover={() => setActive(start + index)} onRun={() => run(command)} />
                  ))}
                </div>
              );
            })}
          </div>
          {results.length === 0 && !loading && <p className={styles.empty}>{t("palette.empty")}</p>}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
