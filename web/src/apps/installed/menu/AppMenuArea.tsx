import { type CSSProperties, type ReactNode, useState } from "react";
import type { AppUpdateDto } from "@/api/appJobs";
import type { AppDto } from "@/api/apps";
import { ContextMenuArea } from "@/design";
import { activeJob, type JobsByApp } from "@/lib/appJobs/jobs";
import { appMenuItems } from "@/lib/appMenu";
import { RemoveDialog } from "../manage/RemoveDialog";
import { UpdateApprovalSheet } from "../manage/UpdateApprovalSheet";
import styles from "./AppMenu.module.css";

/** What every app's menu in a list shares. */
export type AppMenuContext = {
  updates: readonly AppUpdateDto[];
  jobs: JobsByApp;
  dockerAvailable: boolean;
  /** Something changed (an action finished): reload the list. */
  onChanged: () => void;
  /** An action failed; the window shows why. */
  onFailed: () => void;
};

type Props = {
  app: AppDto;
  menu: AppMenuContext;
  /** Position in its list: items appear one after the other. */
  index: number;
  children: ReactNode;
};

/** An app of the Apps list with the shared app menu: right-click, a touch hold or Shift+F10. */
export function AppMenuArea({ app, menu, index, children }: Props) {
  const [removing, setRemoving] = useState(false);
  const [approving, setApproving] = useState(false);
  const update = menu.updates.find((u) => u.appId === app.id);
  const items = appMenuItems(app, {
    ...(update?.approvalRequired ? { onUpdate: () => setApproving(true) } : {}),
    onRemove: () => setRemoving(true),
    onChanged: menu.onChanged,
    onFailed: menu.onFailed,
    updatable: update !== undefined,
    locked: !menu.dockerAvailable || activeJob(menu.jobs, app.id) !== undefined,
    job: activeJob(menu.jobs, app.id)?.kind ?? null,
  });
  return (
    <>
      <ContextMenuArea items={items}>
        <div role="presentation" className={styles.press} style={{ "--i": index } as CSSProperties}>
          {children}
        </div>
      </ContextMenuArea>
      <RemoveDialog app={app} open={removing} onOpenChange={setRemoving} />
      {update?.approvalRequired && <UpdateApprovalSheet app={app} update={update} open={approving} onOpenChange={setApproving} />}
    </>
  );
}
