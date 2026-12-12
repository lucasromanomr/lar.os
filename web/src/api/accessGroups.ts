// Administrator-managed app access groups, distinct from the direct grants on a user.
import { request } from "./client";
import type { AccessGroupDto } from "./generated/AccessGroupDto";

const groups = "/v1/app-access/groups";

/** Each change presents the revision shown to the administrator. */
export const accessGroups = {
  list: () => request<AccessGroupDto[]>("GET", groups),
  save: (value: AccessGroupDto) => request<AccessGroupDto>("POST", groups, value),
  remove: (group: AccessGroupDto) => request<void>("DELETE", groups + "/" + group.id + "/" + group.revision),
};
