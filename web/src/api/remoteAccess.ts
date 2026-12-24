// Remote access and HTTPS: certificates (`/api/v1/certificates`), Tailscale
// (`/api/v1/tailscale`), Cloudflare Tunnel (`/api/v1/cloudflare`) and the gateway routes the
// last two publish (`/api/v1/gateway/routes`).

import type { AppAddressEnabledBody } from "./generated/AppAddressEnabledBody";
import type { AppAddressLabelBody } from "./generated/AppAddressLabelBody";
import type { AppAddressExampleDto } from "./generated/AppAddressExampleDto";
import type { AppAddressNewAppsBody } from "./generated/AppAddressNewAppsBody";
import type { AppAddressesDto } from "./generated/AppAddressesDto";
import type { AppAddressSetupDto } from "./generated/AppAddressSetupDto";
import type { EnableAppAddressesBody } from "./generated/EnableAppAddressesBody";
import type { CloudflareOAuthFinishBody } from "./generated/CloudflareOAuthFinishBody";
import type { CloudflareOAuthStartBody } from "./generated/CloudflareOAuthStartBody";
import type { CloudflareOAuthStartDto } from "./generated/CloudflareOAuthStartDto";
import type { ConnectTunnelBody } from "./generated/ConnectTunnelBody";
import type { ConnectTunnelDto } from "./generated/ConnectTunnelDto";
import { request } from "./client";
import type { AcmeOverviewDto } from "./generated/AcmeOverviewDto";
import type { AcmeSettingsRequest } from "./generated/AcmeSettingsRequest";
import type { CertificateDto } from "./generated/CertificateDto";
import type { CreateExposureRequest } from "./generated/CreateExposureRequest";
import type { ExposureDto } from "./generated/ExposureDto";
import type { PublicationDto } from "./generated/PublicationDto";
import type { PublishBody } from "./generated/PublishBody";
import type { RouteDto } from "./generated/RouteDto";
import type { TailscaleSettingsDto } from "./generated/TailscaleSettingsDto";
import type { TailscaleStatusDto } from "./generated/TailscaleStatusDto";
import type { TunnelDto } from "./generated/TunnelDto";
import type { UpRequest } from "./generated/UpRequest";

/** Where the device downloads the home network's certificate authority. */
export const LOCAL_CA_URL = "/api/v1/certificates/local-ca.crt";
/** The same authority as an Apple configuration profile (iPhone, iPad, Mac). */
export const LOCAL_CA_PROFILE_URL = "/api/v1/certificates/local-ca.mobileconfig";

export const certificatesApi = {
  list: () => request<CertificateDto[]>("GET", "/v1/certificates"),
  enableLocal: () => request<CertificateDto>("POST", "/v1/certificates/local"),
  disableLocal: () => request<void>("DELETE", "/v1/certificates/local"),
  acme: () => request<AcmeOverviewDto>("GET", "/v1/certificates/acme"),
  saveAcme: (body: AcmeSettingsRequest) => request<AcmeOverviewDto>("PUT", "/v1/certificates/acme", body),
  issueAcme: () => request<void>("POST", "/v1/certificates/acme/issue"),
  saveCloudflareToken: (token: string) => request<void>("PUT", "/v1/certificates/dns/cloudflare", { token }),
};

export const tailscaleApi = {
  status: () => request<TailscaleStatusDto>("GET", "/v1/tailscale/status"),
  install: () => request<void>("POST", "/v1/tailscale/install"),
  startService: () => request<void>("POST", "/v1/tailscale/service"),
  up: (body: UpRequest) => request<void>("POST", "/v1/tailscale/up", body),
  down: () => request<void>("POST", "/v1/tailscale/down"),
  /** Turns Tailscale back on with the kept options (and the kept key when it must sign in again). */
  resume: () => request<void>("POST", "/v1/tailscale/resume"),
  /** The kept options and whether a key is kept; the key itself never comes back. */
  settings: () => request<TailscaleSettingsDto>("GET", "/v1/tailscale/settings"),
  forgetKey: () => request<void>("DELETE", "/v1/tailscale/saved-key"),
  logout: () => request<void>("POST", "/v1/tailscale/logout"),
  exposures: () => request<ExposureDto[]>("GET", "/v1/tailscale/exposures"),
  expose: (body: CreateExposureRequest) => request<ExposureDto>("POST", "/v1/tailscale/exposures", body),
  unexpose: (id: number) => request<void>("DELETE", `/v1/tailscale/exposures/${id}`),
};

export const cloudflareApi = {
  connect: (body: ConnectTunnelBody) => request<ConnectTunnelDto>("POST", "/v1/cloudflare/connect", body),
  startOAuth: (body: CloudflareOAuthStartBody) => request<CloudflareOAuthStartDto>("POST", "/v1/cloudflare/oauth/start", body),
  finishOAuth: (body: CloudflareOAuthFinishBody) => request<ConnectTunnelDto>("POST", "/v1/cloudflare/oauth/finish", body),
  forgetOAuth: () => request<void>("DELETE", "/v1/cloudflare/oauth"),
  tunnel: () => request<TunnelDto>("GET", "/v1/cloudflare/tunnel"),
  setTunnel: (token: string) => request<TunnelDto>("PUT", "/v1/cloudflare/tunnel", { token }),
  removeTunnel: (deleteOnCloudflare = false) => request<void>(
    "DELETE", deleteOnCloudflare ? "/v1/cloudflare/tunnel?deleteOnCloudflare=true" : "/v1/cloudflare/tunnel",
  ),
  publications: () => request<PublicationDto[]>("GET", "/v1/cloudflare/publications"),
  publish: (body: PublishBody) => request<PublicationDto>("POST", "/v1/cloudflare/publications", body),
  unpublish: (id: number) => request<void>("DELETE", `/v1/cloudflare/publications/${id}`),
};

export const routesApi = {
  list: () => request<RouteDto[]>("GET", "/v1/gateway/routes"),
};


const APP_ADDRESSES = "/v1/cloudflare/app-addresses";

/** Automatic public addresses and their guided setup. */
export const appAddressesApi = {
  read: () => request<AppAddressesDto>("GET", APP_ADDRESSES),
  setup: () => request<AppAddressSetupDto>("GET", `${APP_ADDRESSES}/setup`),
  preview: (hostname: string, zone: string, signal?: AbortSignal) => request<AppAddressExampleDto[]>(
    "GET", `${APP_ADDRESSES}/setup/preview?${new URLSearchParams({ hostname, zone })}`, undefined, signal,
  ),
  enable: (body: EnableAppAddressesBody) => request<void>("PUT", APP_ADDRESSES, body),
  disable: () => request<void>("DELETE", APP_ADDRESSES),
  setAutoNewApps: (body: AppAddressNewAppsBody) => request<void>("PUT", `${APP_ADDRESSES}/new-apps`, body),
  setName: (id: string, body: AppAddressLabelBody) => request<void>("PUT", `${APP_ADDRESSES}/${encodeURIComponent(id)}/label`, body),
  resetName: (id: string) => request<void>("DELETE", `${APP_ADDRESSES}/${encodeURIComponent(id)}/label`),
  setEnabled: (id: string, body: AppAddressEnabledBody) => request<void>("PUT", `${APP_ADDRESSES}/${encodeURIComponent(id)}/enabled`, body),
};
