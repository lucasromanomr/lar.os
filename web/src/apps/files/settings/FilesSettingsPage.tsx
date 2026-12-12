import { MemberSpace } from "@/apps/settings/users/MemberSpace";
import { ArrowDown, ArrowUpDown, Clock, Eraser, Eye, FolderOpen, Image, LayoutGrid, Trash2 } from "@/design/icons";
import { AppIcon, Button, ListGroup, ListRow, Segmented, Select, Toggle } from "@/design";
import { isAdmin } from "@/auth/currentUser";
import { t } from "@/i18n";
import styles from "@/apps/settings/Settings.module.css";
import { setFilesPrefs, useFilesPrefs } from "../hooks/useFilesPrefs";
import { clearRecents, useRecentCount } from "../hooks/useRecents";
import { SORT_KEYS } from "../lib/sort";
import { AccelerationGroup } from "./AccelerationGroup";
import { IndexGroup } from "./IndexGroup";
import { PlayerGroup } from "./PlayerGroup";

/**
 * Settings > Files: how folders open (view, order, hidden files, thumbnails) and how deleting
 * and the video player behave, the server's search index, plus what the server converts videos on. Stored on this device only, like animations.
 */
export function FilesSettingsPage() {
  const prefs = useFilesPrefs();
  const recentCount = useRecentCount();
  const toggle = (label: string, checked: boolean, change: (on: boolean) => void) => <Toggle label={label} checked={checked} onChange={change} />;
  return (
    <div className={styles.page}>
      <ListGroup anchor="files.prefs.folders" title={t("files.prefs.folders")} footer={t("files.prefs.deviceOnly")}>
        <ListRow leading={<AppIcon icon={LayoutGrid} tone="blue" size={30} />} title={t("files.prefs.view")}
          trailing={<Segmented label={t("files.prefs.view")} value={prefs.view} onChange={(view) => setFilesPrefs({ view })}
            options={[{ value: "icons", label: t("files.view.icons") }, { value: "list", label: t("files.view.list") }, { value: "columns", label: t("files.view.columns") }]} />} />
        <ListRow leading={<AppIcon icon={ArrowUpDown} tone="indigo" size={30} />} title={t("files.prefs.sort")}
          trailing={<Select label={t("files.prefs.sort")} hideLabel value={prefs.sort.key} onChange={(key) => setFilesPrefs({ sort: { ...prefs.sort, key } })}
            options={SORT_KEYS.map((key) => ({ value: key, label: t(`files.sort.${key}`) }))} />} />
        <ListRow leading={<AppIcon icon={ArrowDown} tone="indigo" size={30} />} title={t("files.prefs.direction")}
          trailing={<Select label={t("files.prefs.direction")} hideLabel value={prefs.sort.ascending ? "ascending" : "descending"}
            onChange={(value) => setFilesPrefs({ sort: { ...prefs.sort, ascending: value === "ascending" } })}
            options={[{ value: "ascending", label: t("files.sort.ascending") }, { value: "descending", label: t("files.sort.descending") }]} />} />
        <ListRow leading={<AppIcon icon={FolderOpen} tone="cyan" size={30} />} title={t("files.prefs.foldersFirst")}
          trailing={toggle(t("files.prefs.foldersFirst"), prefs.foldersFirst, (foldersFirst) => setFilesPrefs({ foldersFirst }))} />
        <ListRow leading={<AppIcon icon={Eye} tone="graphite" size={30} />} title={t("files.prefs.showHidden")} subtitle={t("files.prefs.showHidden.hint")}
          trailing={toggle(t("files.prefs.showHidden"), prefs.showHidden, (showHidden) => setFilesPrefs({ showHidden }))} />
        <ListRow leading={<AppIcon icon={Image} tone="purple" size={30} />} title={t("files.prefs.thumbnails")} subtitle={t("files.prefs.thumbnails.hint")}
          trailing={toggle(t("files.prefs.thumbnails"), prefs.thumbnails, (thumbnails) => setFilesPrefs({ thumbnails }))} />
      </ListGroup>
      <ListGroup anchor="files.recents.title" title={t("files.recents.title")} footer={t("files.prefs.showRecents.hint")}>
        <ListRow leading={<AppIcon icon={Clock} tone="red" size={30} />} title={t("files.prefs.showRecents")}
          trailing={toggle(t("files.prefs.showRecents"), prefs.showRecents, (showRecents) => setFilesPrefs({ showRecents }))} />
        <ListRow leading={<AppIcon icon={Eraser} tone="graphite" size={30} />} title={t("files.prefs.history")}
          trailing={<Button aria-label={t("files.recents.clear")} disabled={!recentCount} onClick={clearRecents}>{t("common.clear")}</Button>} />
      </ListGroup>
      <ListGroup anchor="files.prefs.behaviour" title={t("files.prefs.behaviour")}>
        <ListRow leading={<AppIcon icon={Trash2} tone="red" size={30} />} title={t("files.prefs.confirmTrash")}
          trailing={toggle(t("files.prefs.confirmTrash"), prefs.confirmTrash, (confirmTrash) => setFilesPrefs({ confirmTrash }))} />
      </ListGroup>
      {!isAdmin() && <MemberSpace />}
      <IndexGroup />
      <PlayerGroup />
      {isAdmin() && <AccelerationGroup />}
    </div>
  );
}
