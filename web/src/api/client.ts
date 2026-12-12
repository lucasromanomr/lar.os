import type { ServerAddressesDto } from "./generated/ServerAddressesDto";
import type { SystemSummaryDto } from "./generated/SystemSummaryDto";
import type { LoginReplyDto } from "./generated/LoginReplyDto";
import type {
  AuthStatus,
  AuthUser,
  Credentials,
  ProcessInfo,
  ProcessSort,
  SystemMetrics,
} from "./contracts";
import { mockFetch } from "./mock";

/**
 * A non-2xx answer. `code` comes from the `{ error, code, params }` body, or is derived from
 * the status; `params` are the values a broken rule's translated text shows (a port, a name).
 */
export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string,
    readonly params: Readonly<Record<string, string>> = {},
  ) {
    super(message);
    this.name = "ApiError";
  }
}

type FetchLike = (input: string, init?: RequestInit) => Promise<Response>;

const useMock = import.meta.env.VITE_MOCK === "1";
let transport: FetchLike = useMock ? mockFetch : (input, init) => fetch(input, init);
let onUnauthorized: () => void = () => {};

/** Called on any 401 outside the sign-in calls, so the app can go back to the sign-in screen. */
export function setUnauthorizedHandler(handler: () => void): void {
  onUnauthorized = handler;
}

/** Reports a 401 from a call made outside `request` (uploads use XMLHttpRequest). */
export function notifyUnauthorized(): void {
  onUnauthorized();
}

/** Test seam: swap the network for a fake. */
export function setTransport(next: FetchLike): void {
  transport = next;
}

/** One API call. `signal` aborts it; an aborted call rejects like a lost connection (status 0). */
export async function request<T>(method: string, path: string, body?: unknown, signal?: AbortSignal): Promise<T> {
  let response: Response;
  try {
    response = await transport(`/api${path}`, {
      method,
      signal,
      credentials: "same-origin",
      headers: requestHeaders(body),
      // A Blob (an uploaded image) goes as raw bytes; anything else as JSON.
      body: body === undefined || body instanceof Blob ? body : JSON.stringify(body),
    });
  } catch (cause) {
    throw new ApiError(0, "network", cause instanceof Error ? cause.message : String(cause));
  }

  if (!response.ok) {
    const error = await readError(response);
    if (response.status === 401 && !signal?.aborted && !path.startsWith("/v1/auth/")) onUnauthorized();
    throw error;
  }
  // 204, and 202 from the power actions, carry no body.
  const text = await response.text();
  return (text ? JSON.parse(text) : undefined) as T;
}

function requestHeaders(body: unknown): Record<string, string> {
  if (body === undefined) return { Accept: "application/json" };
  const type = body instanceof Blob ? "application/octet-stream" : "application/json";
  return { Accept: "application/json", "Content-Type": type };
}

async function readError(response: Response): Promise<ApiError> {
  let message = response.statusText;
  let code = response.status === 401 ? "unauthorized" : `http_${response.status}`;
  let params: Record<string, string> = {};
  try {
    const body: unknown = await response.json();
    if (body && typeof body === "object") {
      const { error, code: bodyCode, params: bodyParams } = body as { error?: unknown; code?: unknown; params?: unknown };
      if (typeof error === "string") message = error;
      if (typeof bodyCode === "string") code = bodyCode;
      params = stringParams(bodyParams);
    }
  } catch {
    // Not JSON (proxy page, empty body): keep the status-based code.
  }
  return new ApiError(response.status, code, message, params);
}

/** Only the string values of an object; anything else in `params` is ignored. */
function stringParams(raw: unknown): Record<string, string> {
  if (!raw || typeof raw !== "object") return {};
  return Object.fromEntries(Object.entries(raw).filter((entry): entry is [string, string] => typeof entry[1] === "string"));
}

export const api = {
  authStatus: () => request<AuthStatus>("GET", "/v1/auth/status"),
  setup: (credentials: Credentials) => request<AuthUser>("POST", "/v1/auth/setup", credentials),
  /** The user, or a challenge when the account asks for a two-factor code (see `twoFactorApi.signIn`). */
  login: (credentials: Credentials) => request<LoginReplyDto>("POST", "/v1/auth/login", credentials),
  logout: () => request<void>("POST", "/v1/auth/logout"),
  summary: () => request<SystemSummaryDto>("GET", "/v1/system/summary"),
  /** Names and IPs of this server, to open saved addresses through the current one. */
  addresses: () => request<ServerAddressesDto>("GET", "/v1/system/addresses"),
  metrics: () => request<SystemMetrics>("GET", "/v1/system/metrics"),
  processes: (sort: ProcessSort, limit: number) =>
    request<ProcessInfo[]>("GET", `/v1/system/processes?sort=${sort}&limit=${limit}`),
};

/**
 * Live metrics: the SSE stream, or polling `/metrics` every 3 s while the stream is down
 * (always in mock mode). A dropped stream (a LarOS restart, Wi-Fi) is reopened with backoff
 * from 5 s to 1 min, and polling stops as soon as it is back. `onFailure` runs when the stream
 * drops and each time a poll fails, so the screen can say the data is missing or out of date.
 * Returns a function that stops everything.
 */
export function subscribeMetrics(onMetrics: (metrics: SystemMetrics) => void, onFailure: () => void = () => {}): () => void {
  let stopped = false;
  let timer: ReturnType<typeof setInterval> | undefined;
  let retry: ReturnType<typeof setTimeout> | undefined;
  let source: EventSource | undefined;
  let delay = 5_000;

  const poll = () => {
    if (stopped || timer) return;
    const tick = () =>
      api.metrics().then(
        (m) => !stopped && onMetrics(m),
        () => !stopped && onFailure(),
      );
    tick();
    timer = setInterval(tick, 3000);
  };
  const stopPolling = () => {
    clearInterval(timer);
    timer = undefined;
  };

  const open = () => {
    if (stopped) return;
    source = new EventSource("/api/v1/system/stream");
    source.onopen = () => {
      delay = 5_000;
      stopPolling();
    };
    source.addEventListener("metrics", (event) => {
      onMetrics(JSON.parse((event as MessageEvent<string>).data) as SystemMetrics);
    });
    source.onerror = () => {
      source?.close();
      onFailure();
      poll();
      retry = setTimeout(open, delay);
      delay = Math.min(delay * 2, 60_000);
    };
  };

  if (useMock || typeof EventSource === "undefined") poll();
  else open();

  return () => {
    stopped = true;
    source?.close();
    clearTimeout(retry);
    stopPolling();
  };
}
