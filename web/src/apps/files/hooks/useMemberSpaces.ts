import { useEffect, useState } from "react";
import { sharedFoldersApi, type SharedFolder } from "@/api/sharedFolders";
import { setSpaceNames } from "@/api/spaces";
import { isAdmin } from "@/auth/currentUser";

/** The folders shared with the signed-in member; empty for administrators, who see everything. */
export function useMemberSpaces(): readonly SharedFolder[] {
  const [folders, setFolders] = useState<readonly SharedFolder[]>([]);
  useEffect(() => {
    if (isAdmin()) return;
    let live = true;
    sharedFoldersApi.mine().then((list) => {
      setSpaceNames(list);
      if (live) setFolders(list);
    }, () => {});
    return () => {
      live = false;
    };
  }, []);
  return folders;
}
