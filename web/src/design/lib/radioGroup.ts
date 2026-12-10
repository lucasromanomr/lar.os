import type { KeyboardEvent } from "react";
import { nextIndex } from "../components/Segmented/keys";

/** Props that make one button behave as an option of a native radio group. */
export type RadioItemProps = {
  role: "radio";
  "aria-checked": boolean;
  tabIndex: 0 | -1;
  onClick: () => void;
  onKeyDown: (event: KeyboardEvent<HTMLElement>) => void;
};

/**
 * Radio group behaviour for custom `role="radio"` buttons laid out as siblings inside a
 * `role="radiogroup"` element: one Tab stop (the checked option, or the first when none is), and
 * arrow keys, Home and End move the focus and select, as native radios do.
 * Returns a function that gives each option its props.
 */
export function radioGroupItems<T>(values: readonly T[], value: T, onChange: (next: T) => void): (item: T) => RadioItemProps {
  const selected = Math.max(0, values.indexOf(value));
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    const next = nextIndex(event.key, selected, values.length);
    const option = next === null ? undefined : values[next];
    if (next === null || option === undefined) return;
    event.preventDefault();
    onChange(option);
    event.currentTarget.parentElement?.querySelectorAll<HTMLElement>("[role=radio]")[next]?.focus();
  };
  return (item) => ({
    role: "radio",
    "aria-checked": item === value,
    tabIndex: values.indexOf(item) === selected ? 0 : -1,
    onClick: () => onChange(item),
    onKeyDown,
  });
}
