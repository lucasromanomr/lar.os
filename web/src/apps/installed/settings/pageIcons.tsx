import { Code, Folder, KeyRound, Layers, Link2, Network, Pencil, ShieldCheck, SlidersHorizontal, Tag } from "@/design/icons";
import type { ReactNode } from "react";
import type { SettingsPage } from "./pages";
import styles from "./AppSettings.module.css";

/** The glyph of each settings page, in the sheet's list and on the app's page, tinted with the accent like menu icons. */
export const PAGE_ICONS: Record<SettingsPage, ReactNode> = {
  general: <span className={styles.glyph}><Pencil aria-hidden="true" /></span>,
  runtime: <span className={styles.glyph}><SlidersHorizontal aria-hidden="true" /></span>,
  protection: <span className={styles.glyph}><ShieldCheck aria-hidden="true" /></span>,
  dependencies: <span className={styles.glyph}><Link2 aria-hidden="true" /></span>,
  imageTags: <span className={styles.glyph}><Layers aria-hidden="true" /></span>,
  ports: <span className={styles.glyph}><Network aria-hidden="true" /></span>,
  env: <span className={styles.glyph}><KeyRound aria-hidden="true" /></span>,
  volumes: <span className={styles.glyph}><Folder aria-hidden="true" /></span>,
  labels: <span className={styles.glyph}><Tag aria-hidden="true" /></span>,
  compose: <span className={styles.glyph}><Code aria-hidden="true" /></span>,
};
