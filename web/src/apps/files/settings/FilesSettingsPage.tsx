import { ArrowUpDown, Eye, Film, FolderOpen, Image, LayoutGrid, Trash2 } from "@/design/icons";
import { AppIcon, ListGroup, ListRow, Segmented, Select, Toggle } from "@/design";
import { isAdmin } from "@/auth/currentUser";
import { t } from "@/i18n";
import styles from "@/apps/settings/Settings.module.css";
import { setFilesPrefs, useFilesPrefs } from "../hooks/useFilesPrefs";
import type { SortKey } from "../lib/sort";
import { AccelerationGroup } from "./AccelerationGroup";

const SORT_KEYS: readonly SortKey[] = ["name", "modified", "size", "type"];

/**
 * Settings > Files: how folders open (view, order, hidden files, thumbnails) and how deleting
 * and videos behave, plus what the server converts videos on. Stored on this device only, like animations.
 */
export function FilesSettingsPage() {
  const prefs = useFilesPrefs();
  const toggle = (label: string, checked: boolean, change: (on: boolean) => void) => <Toggle label={label} checked={checked} onChange={change} />;
  return (
    <div className={styles.page}>
      <ListGroup title={t("files.prefs.folders")} footer={t("files.prefs.deviceOnly")}>
        <ListRow leading={<AppIcon icon={LayoutGrid} tone="blue" size={30} />} title={t("files.prefs.view")}
          trailing={<Segmented label={t("files.prefs.view")} value={prefs.view} onChange={(view) => setFilesPrefs({ view })}
            options={[{ value: "icons", label: t("files.view.icons") }, { value: "list", label: t("files.view.list") }, { value: "columns", label: t("files.view.columns") }]} />} />
        <ListRow leading={<AppIcon icon={ArrowUpDown} tone="indigo" size={30} />} title={t("files.prefs.sort")}
          trailing={<Select label={t("files.prefs.sort")} hideLabel value={prefs.sort.key} onChange={(key) => setFilesPrefs({ sort: { ...prefs.sort, key } })}
            options={SORT_KEYS.map((key) => ({ value: key, label: t(`files.sort.${key}`) }))} />} />
        <ListRow leading={<AppIcon icon={FolderOpen} tone="cyan" size={30} />} title={t("files.prefs.foldersFirst")}
          trailing={toggle(t("files.prefs.foldersFirst"), prefs.foldersFirst, (foldersFirst) => setFilesPrefs({ foldersFirst }))} />
        <ListRow leading={<AppIcon icon={Eye} tone="graphite" size={30} />} title={t("files.prefs.showHidden")} subtitle={t("files.prefs.showHidden.hint")}
          trailing={toggle(t("files.prefs.showHidden"), prefs.showHidden, (showHidden) => setFilesPrefs({ showHidden }))} />
        <ListRow leading={<AppIcon icon={Image} tone="purple" size={30} />} title={t("files.prefs.thumbnails")} subtitle={t("files.prefs.thumbnails.hint")}
          trailing={toggle(t("files.prefs.thumbnails"), prefs.thumbnails, (thumbnails) => setFilesPrefs({ thumbnails }))} />
      </ListGroup>
      <ListGroup title={t("files.prefs.behaviour")}>
        <ListRow leading={<AppIcon icon={Trash2} tone="red" size={30} />} title={t("files.prefs.confirmTrash")}
          trailing={toggle(t("files.prefs.confirmTrash"), prefs.confirmTrash, (confirmTrash) => setFilesPrefs({ confirmTrash }))} />
        <ListRow leading={<AppIcon icon={Film} tone="pink" size={30} />} title={t("files.prefs.autoplayNext")}
          trailing={toggle(t("files.prefs.autoplayNext"), prefs.autoplayNext, (autoplayNext) => setFilesPrefs({ autoplayNext }))} />
      </ListGroup>
      {isAdmin() && <AccelerationGroup />}
    </div>
  );
}
