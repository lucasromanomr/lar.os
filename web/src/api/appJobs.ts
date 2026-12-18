// Calls that start or follow app jobs (`/api/v1/apps`): install, update, roll back, remove,
// settings and the compose editor.
import type { AppUpdateDto } from "./generated/AppUpdateDto";
import type { AppVersionsDto } from "./generated/AppVersionsDto";
import type { AppComposeDto } from "./generated/AppComposeDto";
import type { AppFormDto } from "./generated/AppFormDto";
import type { ComposeCheckDto } from "./generated/ComposeCheckDto";
import type { EnvOverrideDto } from "./generated/EnvOverrideDto";
import type { LabelOverrideDto } from "./generated/LabelOverrideDto";
import type { PortOverrideDto } from "./generated/PortOverrideDto";
import type { PortProtocolDto } from "./generated/PortProtocolDto";
import type { VolumeOverrideDto } from "./generated/VolumeOverrideDto";
import type { AppNetworkDto } from "./generated/AppNetworkDto";
import type { AppSettingsDto } from "./generated/AppSettingsDto";
import type { AppSettingsPatch } from "./generated/AppSettingsPatch";
import type { AppSettingsSaved } from "./generated/AppSettingsSaved";
import type { ContainerEventDto } from "./generated/ContainerEventDto";
import type { GpuDto } from "./generated/GpuDto";
import type { GpuModeDto } from "./generated/GpuModeDto";
import type { ImagePolicyDto } from "./generated/ImagePolicyDto";
import type { ConvertRequest } from "./generated/ConvertRequest";
import type { ConvertedAppDto } from "./generated/ConvertedAppDto";
import type { CustomAppRequest } from "./generated/CustomAppRequest";
import type { InstallCostDto } from "./generated/InstallCostDto";
import type { InstallPreviewDto } from "./generated/InstallPreviewDto";
import type { InstallRequest } from "./generated/InstallRequest";
import type { AppPresenceDto } from "./generated/AppPresenceDto";
import type { JobDto } from "./generated/JobDto";
import type { JobLogDto } from "./generated/JobLogDto";
import type { JobLogLineDto } from "./generated/JobLogLineDto";
import type { PresenceDto } from "./generated/PresenceDto";
import type { PresenceEventDto } from "./generated/PresenceEventDto";
import type { PresenceOverviewDto } from "./generated/PresenceOverviewDto";
import type { JobTicketDto } from "./generated/JobTicketDto";
import type { PermissionsDto } from "./generated/PermissionsDto";
import type { PlannedPortDto } from "./generated/PlannedPortDto";
import type { PlannedEnvDto } from "./generated/PlannedEnvDto";
import type { LocalizedTextDto } from "./generated/LocalizedTextDto";
import type { RepairPermissionsDto } from "./generated/RepairPermissionsDto";
import type { RestartPolicyDto } from "./generated/RestartPolicyDto";
import type { ServiceImageDto } from "./generated/ServiceImageDto";
import { request } from "./client";

export type { AppComposeDto, ComposeCheckDto, EnvOverrideDto, LabelOverrideDto, PortOverrideDto, PortProtocolDto, VolumeOverrideDto };
export type { LocalizedTextDto, PlannedEnvDto };
export type { AppPresenceDto, JobLogDto, JobLogLineDto, PresenceDto, PresenceEventDto, PresenceOverviewDto };
export type { GpuDto, GpuModeDto, AppFormDto, AppNetworkDto, AppSettingsDto, AppSettingsPatch, AppSettingsSaved, AppUpdateDto, AppVersionsDto, ImagePolicyDto, RestartPolicyDto, ServiceImageDto, ContainerEventDto, ConvertRequest, ConvertedAppDto, CustomAppRequest, InstallPreviewDto, JobDto, JobTicketDto, PermissionsDto, PlannedPortDto, RepairPermissionsDto };

const app = (id: string) => `/v1/apps/${encodeURIComponent(id)}`;

export const jobsApi = {
  installCost: (id: string) => request<InstallCostDto>("GET", `${app(id)}/install-cost`),
  plan: (storeId: string) => request<InstallPreviewDto>("GET", `/v1/apps/plan?storeId=${encodeURIComponent(storeId)}`),
  install: (body: InstallRequest) => request<JobTicketDto>("POST", "/v1/apps/install", body),
  custom: (body: CustomAppRequest) => request<JobTicketDto>("POST", "/v1/apps/custom", body),
  convert: (body: ConvertRequest) => request<ConvertedAppDto>("POST", "/v1/apps/custom/convert", body),
  /** `approved`: the update's permissions, once the user allowed them (when `approvalRequired`). */
  update: (id: string, approved?: PermissionsDto) => request<JobTicketDto>("POST", `${app(id)}/update`, approved ? { approved } : {}),
  gpu: () => request<GpuDto>("GET", "/v1/apps/gpu"),
  settings: (id: string) => request<AppSettingsDto>("GET", `${app(id)}/settings`),
  saveSettings: (id: string, body: AppSettingsPatch) => request<AppSettingsSaved>("PATCH", `${app(id)}/settings`, body),
  compose: (id: string) => request<AppComposeDto>("GET", `${app(id)}/compose`),
  checkCompose: (id: string, yaml: string) => request<ComposeCheckDto>("POST", `${app(id)}/compose/check`, { yaml }),
  saveCompose: (id: string, yaml: string) => request<JobTicketDto>("PUT", `${app(id)}/compose`, { yaml }),
  resetCompose: (id: string) => request<JobTicketDto>("DELETE", `${app(id)}/compose`),
  rollback: (id: string) => request<JobTicketDto>("POST", `${app(id)}/rollback`),
  dataLocation: (id: string) => request<string | null>("GET", `${app(id)}/data-location`),
  moveData: (id: string, uuid: string) => request<JobTicketDto>("POST", `${app(id)}/move-data/${encodeURIComponent(uuid)}`),
  repairPermissions: (id: string) => request<RepairPermissionsDto>("POST", `${app(id)}/repair-permissions`),
  remove: (id: string, deleteData: boolean) => request<JobTicketDto>("DELETE", `${app(id)}?deleteData=${deleteData}`),
  jobs: () => request<JobDto[]>("GET", "/v1/apps/jobs"),
  jobLog: (jobId: number) => request<JobLogDto>("GET", `/v1/apps/jobs/${jobId}/log`),
  presence: (signal?: AbortSignal) => request<PresenceOverviewDto>("GET", "/v1/apps/presence", undefined, signal),
  updates: () => request<AppUpdateDto[]>("GET", "/v1/apps/updates"),
  versions: (id: string) => request<AppVersionsDto>("GET", `${app(id)}/versions`),
};

/** Live job and container events can stream here (not in mock mode, which has no server). */
export const canStreamEvents = import.meta.env.VITE_MOCK !== "1" && typeof EventSource !== "undefined";

export type EventHandlers = {
  onJob: (job: JobDto) => void;
  onApp: (event: ContainerEventDto) => void;
  /** An app's icon changed; `entry: null` means it goes (a failed install, a removal). */
  onPresence: (event: PresenceEventDto) => void;
  /** The stream opened (again): anything missed meanwhile should be reloaded. */
  onOpen: () => void;
  /** The stream broke; it is already closed. */
  onError: () => void;
};

/** Opens `GET /api/v1/apps/events`. Returns a function that closes it. */
export function streamAppEvents(handlers: EventHandlers): () => void {
  const source = new EventSource("/api/v1/apps/events");
  const read = <T,>(event: Event) => JSON.parse((event as MessageEvent<string>).data) as T;
  source.addEventListener("open", handlers.onOpen);
  source.addEventListener("job", (event) => handlers.onJob(read<JobDto>(event)));
  source.addEventListener("app", (event) => handlers.onApp(read<ContainerEventDto>(event)));
  source.addEventListener("presence", (event) => handlers.onPresence(read<PresenceEventDto>(event)));
  source.addEventListener("error", () => {
    source.close();
    handlers.onError();
  });
  return () => source.close();
}

export type JobLogHandlers = {
  onLine: (line: JobLogLineDto) => void;
  /** The job ended; its final snapshot, or `null` once the server no longer keeps it. */
  onDone: (job: JobDto | null) => void;
  /** The stream broke; it is already closed. */
  onError: () => void;
};

/** Opens `GET /api/v1/apps/jobs/{id}/log/stream`: kept lines, then live ones. Returns a function that closes it. */
export function streamJobLog(jobId: number, handlers: JobLogHandlers): () => void {
  const source = new EventSource(`/api/v1/apps/jobs/${jobId}/log/stream`);
  const read = <T,>(event: Event) => JSON.parse((event as MessageEvent<string>).data) as T;
  source.addEventListener("line", (event) => handlers.onLine(read<JobLogLineDto>(event)));
  source.addEventListener("done", (event) => {
    source.close();
    handlers.onDone(read<JobDto | null>(event));
  });
  source.addEventListener("error", () => {
    source.close();
    handlers.onError();
  });
  return () => source.close();
}
