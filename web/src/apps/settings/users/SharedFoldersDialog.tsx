import { useCallback, useState } from "react";
import { filesApi } from "@/api/files";
import type { SharedFolderRequest } from "@/api/generated/SharedFolderRequest";
import type { UserDto } from "@/api/generated/UserDto";
import { sharedFoldersApi } from "@/api/sharedFolders";
import { AppIcon, Button, Dialog, IconButton, ListGroup, ListRow, Select } from "@/design";
import { FolderShared, Trash2 } from "@/design/icons";
import { t } from "@/i18n";
import { shownName } from "../account/profileText";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import styles from "../account/Account.module.css";
import { addFolder, candidates, removeFolder, setWritable } from "./sharedFolderList";
import own from "./SharedFolders.module.css";

type Access = "read" | "write";

/** Picks the folders a member sees under "Shared with me" in Files, each read only or read & write. */
export function SharedFoldersDialog({ user, onClose }: { user: UserDto; onClose: () => void }) {
  const root = useResource(useCallback(() => filesApi.list(""), []));
  const stored = useResource(useCallback(() => sharedFoldersApi.forUser(user.id), [user.id]));
  const [edited, setEdited] = useState<SharedFolderRequest[] | null>(null);
  const [pick, setPick] = useState("");
  const action = useAction();
  const list = edited ?? stored.data?.map(({ path, writable }) => ({ path, writable })) ?? null;
  const free = candidates(root.data?.entries.filter((e) => e.kind === "dir").map((e) => e.name) ?? [], list ?? []);
  const picked = free.includes(pick) ? pick : (free[0] ?? "");
  const access = [
    { value: "read" as const, label: t("settings.users.folders.read") },
    { value: "write" as const, label: t("settings.users.folders.write") },
  ];
  const save = () => void action.run("save", () => sharedFoldersApi.setForUser(user.id, list ?? [])).then((ok) => ok && onClose());
  const failed = root.failed || stored.failed;
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("settings.users.folders.title", { name: shownName(user) })}
      description={t("settings.users.folders.hint")}
      actions={<>
        <Button onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="primary" disabled={action.busy !== null || list === null} onClick={save}>{t("common.save")}</Button>
      </>}>
      <ListGroup footer={failed ? t("settings.users.folders.loadFailed") : list?.length === 0 ? t("settings.users.folders.none") : undefined}>
        {list?.map((folder) => (
          <ListRow key={folder.path} leading={<AppIcon icon={FolderShared} tone="teal" size={30} />} title={folder.path}
            trailing={<div className={own.access}>
              <Select hideLabel label={t("settings.users.folders.access", { name: folder.path })} options={access}
                value={folder.writable ? "write" : "read"} onChange={(v: Access) => setEdited(setWritable(list, folder.path, v === "write"))} />
              <IconButton variant="ghost" label={t("settings.users.folders.remove", { name: folder.path })}
                onClick={() => setEdited(removeFolder(list, folder.path))}><Trash2 aria-hidden="true" /></IconButton>
            </div>} />
        ))}
      </ListGroup>
      {list && free.length > 0 && (
        <div className={own.add}>
          <Select label={t("settings.users.folders.add")} options={free.map((name) => ({ value: name, label: name }))} value={picked} onChange={setPick} />
          <Button onClick={() => setEdited(addFolder(list, picked))}>{t("settings.users.folders.addButton")}</Button>
        </div>
      )}
      {action.error && <p role="alert" className={styles.error}>{action.error}</p>}
    </Dialog>
  );
}
