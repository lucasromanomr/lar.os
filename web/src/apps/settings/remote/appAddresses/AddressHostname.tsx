import { Fragment } from "react";
import { hostnameParts } from "./hostnameParts";
import styles from "./AppAddressRow.module.css";

/** Shows a selectable hostname with breaks after dots and hyphens. */
export function AddressHostname({ hostname, prefix }: { hostname: string; prefix?: string }) {
  return <bdi className={styles.hostname} dir="ltr" translate="no">
    {prefix}
    {hostnameParts(hostname).map(({ text, start }) => (
      <Fragment key={start}>{start > 0 && <wbr />}{text}</Fragment>
    ))}
  </bdi>;
}
