import type { EntryDto } from "./generated/EntryDto";
import type { ListingDto } from "./generated/ListingDto";
import type { SystemSummaryDto } from "./generated/SystemSummaryDto";
import type { TrashItemDto } from "./generated/TrashItemDto";
import type { TrashedDto } from "./generated/TrashedDto";
import type {
  AuthStatus,
  AuthUser,
  Credentials,
  ProcessInfo,
  ProcessSort,
  SystemMetrics,
} from "./contracts";
import type { TerminalClientMessage } from "./generated/TerminalClientMessage";
import type { TerminalServerMessage } from "./generated/TerminalServerMessage";

/** A non-2xx answer. `code` comes from the `{ error, code }` body, or is derived from the status. */
export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string,
  ) {
    super(message);
    this.name = "ApiError";
  }
}

type FetchLike = (input: string, init?: RequestInit) => Promise<Response>;

const useMock = import.meta.env.VITE_MOCK === "1";
// The fake backend is a separate chunk that production builds never load.
let transport: FetchLike = useMock
  ? (input, init) => import("./mock").then((m) => m.mockFetch(input, init))
  : (input, init) => fetch(input, init);
let onUnauthorized: () => void = () => {};

/** Called on any 401 outside the sign-in calls, so the app can go back to the sign-in screen. */
export function setUnauthorizedHandler(handler: () => void): void {
  onUnauthorized = handler;
}

/** Test seam: swap the network for a fake. */
export function setTransport(next: FetchLike): void {
  transport = next;
}

export async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  let response: Response;
  try {
    response = await transport(`/api${path}`, {
      method,
      credentials: "same-origin",
      headers: body === undefined ? { Accept: "application/json" } : { Accept: "application/json", "Content-Type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch (cause) {
    throw new ApiError(0, "network", cause instanceof Error ? cause.message : String(cause));
  }

  if (!response.ok) {
    const error = await readError(response);
    if (response.status === 401 && !path.startsWith("/v1/auth/")) onUnauthorized();
    throw error;
  }
  if (response.status === 204) return undefined as T;
  return (await response.json()) as T;
}

async function readError(response: Response): Promise<ApiError> {
  let message = response.statusText;
  let code = response.status === 401 ? "unauthorized" : `http_${response.status}`;
  try {
    const body: unknown = await response.json();
    if (body && typeof body === "object") {
      const { error, code: bodyCode } = body as { error?: unknown; code?: unknown };
      if (typeof error === "string") message = error;
      if (typeof bodyCode === "string") code = bodyCode;
    }
  } catch {
    // Not JSON (proxy page, empty body): keep the status-based code.
  }
  return new ApiError(response.status, code, message);
}

const q = encodeURIComponent;

export const api = {
  authStatus: () => request<AuthStatus>("GET", "/v1/auth/status"),
  setup: (credentials: Credentials) => request<AuthUser>("POST", "/v1/auth/setup", credentials),
  login: (credentials: Credentials) => request<AuthUser>("POST", "/v1/auth/login", credentials),
  logout: () => request<void>("POST", "/v1/auth/logout"),
  summary: () => request<SystemSummaryDto>("GET", "/v1/system/summary"),
  metrics: () => request<SystemMetrics>("GET", "/v1/system/metrics"),
  processes: (sort: ProcessSort, limit: number) =>
    request<ProcessInfo[]>("GET", `/v1/system/processes?sort=${sort}&limit=${limit}`),
  files: {
    list: (path: string) => request<ListingDto>("GET", `/v1/files/list?path=${q(path)}`),
    mkdir: (path: string) => request<EntryDto>("POST", "/v1/files/mkdir", { path }),
    rename: (path: string, newName: string) => request<EntryDto>("POST", "/v1/files/rename", { path, newName }),
    move: (from: string, toDir: string) => request<EntryDto>("POST", "/v1/files/move", { from, toDir }),
    trash: (path: string) => request<TrashedDto>("POST", "/v1/files/trash", { path }),
    listTrash: () => request<TrashItemDto[]>("GET", "/v1/files/trash"),
    restore: (id: number) => request<EntryDto>("POST", `/v1/files/trash/${id}/restore`),
    deleteForever: (id: number) => request<void>("DELETE", `/v1/files/trash/${id}`),
    /** A URL the browser can follow to download (or, with `inline`, preview) a file. */
    downloadUrl: (path: string, inline = false) =>
      `/api/v1/files/download?path=${q(path)}${inline ? "&inline=1" : ""}`,
    upload: uploadFile,
  },
};

/**
 * Streams one file to `dir`. Uses XMLHttpRequest because fetch has no upload progress.
 * `onProgress` gets 0..1. Rejects with ApiError like `request`.
 */
function uploadFile(
  dir: string,
  file: File,
  onProgress: (fraction: number) => void,
  signal?: AbortSignal,
): Promise<EntryDto> {
  const url = `/api/v1/files/upload?dir=${q(dir)}&name=${q(file.name)}`;
  if (useMock) {
    return transport(url, { method: "POST", body: file, signal }).then(async (response) => {
      onProgress(1);
      if (!response.ok) throw await readError(response);
      return (await response.json()) as EntryDto;
    });
  }
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open("POST", url);
    xhr.setRequestHeader("Content-Type", "application/octet-stream");
    xhr.upload.onprogress = (e) => e.lengthComputable && onProgress(e.loaded / e.total);
    xhr.onload = () => {
      const response = new Response(xhr.responseText || null, { status: xhr.status, statusText: xhr.statusText });
      if (xhr.status >= 200 && xhr.status < 300) {
        onProgress(1);
        response.json().then((entry) => resolve(entry as EntryDto), reject);
      } else {
        readError(response).then((error) => {
          if (xhr.status === 401) onUnauthorized();
          reject(error);
        }, reject);
      }
    };
    xhr.onerror = () => reject(new ApiError(0, "network", "upload failed"));
    xhr.onabort = () => reject(new ApiError(0, "aborted", "upload cancelled"));
    signal?.addEventListener("abort", () => xhr.abort());
    xhr.send(file);
  });
}

/** Callbacks of a terminal session. */
export type TerminalHandlers = {
  onOpen: () => void;
  onOutput: (bytes: Uint8Array) => void;
  /** The shell ended; null when a signal ended it. */
  onExit: (code: number | null) => void;
  /** The socket closed; `opened` is false when it never connected (no slot, no session...). */
  onClose: (opened: boolean) => void;
};

export type TerminalConnection = {
  input: (data: string) => void;
  resize: (cols: number, rows: number) => void;
  close: () => void;
};

/** Opens a shell on the server over `GET /api/v1/terminal/ws` (see docs/features/terminal.md). */
export async function connectTerminal(cols: number, rows: number, handlers: TerminalHandlers): Promise<TerminalConnection> {
  if (useMock) {
    const { mockTerminal } = await import("./mockTerminal");
    return mockTerminal(cols, rows, handlers);
  }
  const scheme = location.protocol === "https:" ? "wss" : "ws";
  const socket = new WebSocket(`${scheme}://${location.host}/api/v1/terminal/ws?cols=${cols}&rows=${rows}`);
  socket.binaryType = "arraybuffer";
  const encoder = new TextEncoder();
  let opened = false;
  socket.onopen = () => {
    opened = true;
    handlers.onOpen();
  };
  socket.onmessage = (event: MessageEvent<ArrayBuffer | string>) => {
    if (typeof event.data === "string") {
      try {
        const message = JSON.parse(event.data) as TerminalServerMessage;
        if (message.type === "exit") handlers.onExit(message.code);
      } catch {
        // Unknown control frame: ignore, like the server does.
      }
    } else {
      handlers.onOutput(new Uint8Array(event.data));
    }
  };
  socket.onclose = () => handlers.onClose(opened);
  const ready = () => socket.readyState === WebSocket.OPEN;
  return {
    input: (data) => ready() && socket.send(encoder.encode(data)),
    resize: (c, r) => {
      const message: TerminalClientMessage = { type: "resize", cols: c, rows: r };
      if (ready()) socket.send(JSON.stringify(message));
    },
    close: () => socket.close(),
  };
}

/**
 * Live metrics: the SSE stream, or polling `/metrics` every 3 s when the stream fails
 * (or in mock mode). Returns a function that stops everything.
 */
export function subscribeMetrics(onMetrics: (metrics: SystemMetrics) => void): () => void {
  let stopped = false;
  let timer: ReturnType<typeof setInterval> | undefined;
  let source: EventSource | undefined;

  const poll = () => {
    if (stopped || timer) return;
    const tick = () => api.metrics().then((m) => !stopped && onMetrics(m), () => {});
    tick();
    timer = setInterval(tick, 3000);
  };

  if (useMock || typeof EventSource === "undefined") {
    poll();
  } else {
    source = new EventSource("/api/v1/system/stream");
    source.addEventListener("metrics", (event) => {
      onMetrics(JSON.parse((event as MessageEvent<string>).data) as SystemMetrics);
    });
    source.onerror = () => {
      source?.close();
      poll();
    };
  }

  return () => {
    stopped = true;
    source?.close();
    clearInterval(timer);
  };
}
