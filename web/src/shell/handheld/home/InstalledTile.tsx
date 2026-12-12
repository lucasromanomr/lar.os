import { Boxes, EyeOff, FileText, Minus, Pencil } from "@/design/icons";
import { useState } from "react";
import type { AppDto } from "@/api/apps";
import { openAppSettings } from "@/apps/installed/openAppSettings";
import { RemoveDialog } from "@/apps/installed/manage/RemoveDialog";
import { AppIcon, ContextMenuArea } from "@/design";
import { t } from "@/i18n";
import { appMenuItems, openAppPage } from "@/lib/appMenu";
import { PresenceIcon } from "../../common/presence/PresenceIcon";
import { type AppIconEntry, iconFacts } from "../../common/presence/useAppIcons";
import edit from "./HomeEdit.module.css";
import styles from "../Handheld.module.css";

type Props = {
  entry: AppIconEntry;
  editing: boolean;
  onEditHome: () => void;
  /** Takes the icon off the home screen; the app stays installed. */
  onHide: () => void;
};

/**
 * An installed app on the home screen, or one still being installed (faint, with progress):
 * a tap opens its page (a ghost opens the live install log), a long press offers the app's
 * own actions plus Remove from Home Screen and Edit Home Screen.
 */
export function InstalledTile({ entry, editing, onEditHome, onHide }: Props) {
  const [removing, setRemoving] = useState<AppDto | null>(null);
  const facts = iconFacts(entry);
  const { app, appId } = entry;
  const open = () => (app ? openAppPage(app) : openAppSettings(appId, "joblog"));
  const button = (
    <button type="button" className={styles.gridApp} onClick={() => !editing && open()} aria-label={facts.name}>
      <PresenceIcon presence={facts.presence} progress={facts.progress} ghost={facts.ghost}>
        <AppIcon icon={Boxes} tone="indigo" size="var(--tile-size)" src={facts.src} />
      </PresenceIcon>
      <span className={styles.gridLabel}>{facts.name}</span>
    </button>
  );
  if (editing) {
    return (
      <div className={edit.tile}>
        {button}
        <button type="button" className={edit.remove} aria-label={t("home.removeAppNamed", { name: facts.name })} onPointerDown={(e) => e.stopPropagation()} onClick={onHide}>
          <Minus aria-hidden="true" />
        </button>
      </div>
    );
  }
  const own = app ? appMenuItems(app, { onRemove: setRemoving }) : [{ label: t("appMenu.installLog"), icon: <FileText />, onSelect: open }];
  return (
    <>
      <ContextMenuArea
        items={[
          ...own,
          { kind: "separator" },
          { label: t("home.removeApp"), icon: <EyeOff />, onSelect: onHide },
          { label: t("home.editHome"), icon: <Pencil />, onSelect: onEditHome },
        ]}
      >
        {button}
      </ContextMenuArea>
      {removing && <RemoveDialog app={removing} open onOpenChange={(isOpen) => !isOpen && setRemoving(null)} />}
    </>
  );
}
