import { useRef } from "react";
import { useElementWidth } from "../../hooks/useElementWidth";
import { Select } from "../Select/Select";
import { Segmented, type SegmentedProps } from "./Segmented";
import styles from "./Segmented.module.css";

/** Full-width choice in a labelled form. A compact pane gets a native picker without horizontal scrolling. */
export function ChoiceField<T extends string>(props: SegmentedProps<T>) {
  const ref = useRef<HTMLDivElement>(null);
  const width = useElementWidth(ref);
  // Budget for translated labels and touch padding. Measure the field, not the browser.
  const compact = width > 0 && width < props.options.length * 128;
  return (
    <div ref={ref} className={styles.field}>
      {compact ? <Select {...props} hideLabel /> : <Segmented {...props} />}
    </div>
  );
}
