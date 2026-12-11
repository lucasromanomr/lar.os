import { useCallback, useState } from "react";
import { filesApi } from "@/api/files";
import type { SharedFolderRequest } from "@/api/generated/SharedFolderRequest";
import { AppIcon, Button, ListGroup, ListRow } from "@/design";
import { ChevronLeft, Folder } from "@/design/icons";
import { t } from "@/i18n";
import { useResource } from "../useResource";
import { browsable, canShare, parentOf } from "./sharedFolderList";
import own from "./SharedFolders.module.css";

type Props = { chosen: readonly SharedFolderRequest[]; onAdd: (path: string) => void };

/** Walks the server's folders, from the root down, to pick one to share; the home folders stay hidden. */
export function FolderPicker({ chosen, onAdd }: Props) {
  const [at, setAt] = useState("");
  const listing = useResource(useCallback(() => filesApi.list(at), [at]));
  const children = browsable(listing.data?.entries.filter((e) => e.kind === "dir").map((e) => e.path) ?? []);
  const name = at.slice(at.lastIndexOf("/") + 1);
  return (
    <div className={own.picker}>
      <ListGroup title={at ? `${t("settings.users.folders.add")} · ${at}` : t("settings.users.folders.add")}
        footer={listing.failed ? t("settings.users.folders.loadFailed") : listing.data && children.length === 0 ? t("settings.users.folders.empty") : undefined}>
        {at && <ListRow leading={<AppIcon icon={ChevronLeft} tone="graphite" size={30} />} title={t("settings.users.folders.up")} onClick={() => setAt(parentOf(at))} />}
        {children.map((path) => (
          <ListRow key={path} leading={<AppIcon icon={Folder} tone="blue" size={30} />} title={path.slice(path.lastIndexOf("/") + 1)} onClick={() => setAt(path)} />
        ))}
      </ListGroup>
      {at && (
        <Button disabled={!canShare(at, chosen)} onClick={() => onAdd(at)}>{t("settings.users.folders.shareThis", { name })}</Button>
      )}
    </div>
  );
}
