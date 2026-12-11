import { Search } from "@/design/icons";
import { Dialog } from "radix-ui";
import { type KeyboardEvent, useEffect, useId, useState } from "react";
import { AppIcon, cx, focusWithoutKeyboard } from "@/design";
import { t } from "@/i18n";
import type { Command } from "./commands";
import { rank } from "./rank";
import styles from "./CommandPalette.module.css";

type Props = { open: boolean; onOpenChange: (open: boolean) => void; commands: Command[] };

/**
 * ⌘K palette: type to find an app, a Settings page or an action, move with the arrows and run
 * with Enter. A combobox with a listbox, so screen readers follow the highlighted row.
 */
export function CommandPalette({ open, onOpenChange, commands }: Props) {
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const listId = useId();
  const results = rank(commands, query);
  const current = Math.min(active, Math.max(results.length - 1, 0));
  const activeId = results[current] ? `${listId}-${results[current].id}` : undefined;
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
    } else if (event.key === "Enter") {
      event.preventDefault();
      run(results[current]);
    }
  };
  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay className={styles.overlay} />
        <Dialog.Content className={cx(styles.palette, "sq", "material-thick")} aria-describedby={undefined} onOpenAutoFocus={focusWithoutKeyboard}>
          <Dialog.Title className="sr-only">{t("palette.title")}</Dialog.Title>
          <div className={styles.field}>
            <Search className={styles.searchIcon} aria-hidden="true" />
            <input
              className={styles.input}
              role="combobox"
              aria-expanded="true"
              aria-controls={listId}
              aria-activedescendant={activeId}
              aria-label={t("palette.title")}
              placeholder={t("palette.placeholder")}
              value={query}
              onChange={(event) => {
                setQuery(event.currentTarget.value);
                setActive(0);
              }}
              onKeyDown={onKeyDown}
            />
          </div>
          <div id={listId} role="listbox" aria-label={t("palette.results")} className={styles.list}>
            {results.map((command, index) => (
              // Pointer only: the keyboard drives the list from the input (aria-activedescendant).
              // oxlint-disable-next-line jsx-a11y/click-events-have-key-events
              <div
                key={command.id}
                id={`${listId}-${command.id}`}
                role="option"
                tabIndex={-1}
                aria-selected={index === current}
                className={styles.row}
                onPointerMove={() => setActive(index)}
                onClick={() => run(command)}
              >
                <AppIcon icon={command.icon} tone={command.tone} size={28} />
                <span className={styles.title}>{command.title}</span>
                <span className={styles.kind}>{t(`palette.kind.${command.kind}`)}</span>
              </div>
            ))}
          </div>
          {results.length === 0 && <p className={styles.empty}>{t("palette.empty")}</p>}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
