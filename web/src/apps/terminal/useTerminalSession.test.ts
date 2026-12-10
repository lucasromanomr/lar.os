// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useTerminalSession } from "./useTerminalSession";

// xterm.js needs a real canvas; a stand-in records what the session does with it.
const xterm = vi.hoisted(() => ({
  instances: [] as { written: Uint8Array[]; data?: (d: string) => void; resize?: (s: { cols: number; rows: number }) => void; disposed: boolean }[],
}));
vi.mock("@xterm/xterm", () => ({
  Terminal: class {
    cols = 80;
    rows = 24;
    options = {};
    state = { written: [] as Uint8Array[], disposed: false } as (typeof xterm.instances)[number];
    constructor() {
      xterm.instances.push(this.state);
    }
    loadAddon() {}
    open() {}
    focus() {}
    write(bytes: Uint8Array) {
      this.state.written.push(bytes);
    }
    onData(listener: (d: string) => void) {
      this.state.data = listener;
      return { dispose: () => {} };
    }
    onResize(listener: (s: { cols: number; rows: number }) => void) {
      this.state.resize = listener;
      return { dispose: () => {} };
    }
    dispose() {
      this.state.disposed = true;
    }
  },
}));
vi.mock("@xterm/addon-fit", () => ({ FitAddon: class { fit() {} } }));

class FakeSocket {
  static OPEN = 1;
  static last: FakeSocket;
  readyState = 0;
  sent: unknown[] = [];
  closed = false;
  binaryType = "";
  onopen: (() => void) | null = null;
  onmessage: ((event: { data: ArrayBuffer | string }) => void) | null = null;
  onclose: (() => void) | null = null;
  constructor(readonly url: string) {
    FakeSocket.last = this;
  }
  send(data: unknown) {
    this.sent.push(data);
  }
  close() {
    this.closed = true;
  }
  open() {
    this.readyState = 1;
    this.onopen?.();
  }
}

beforeEach(() => {
  xterm.instances = [];
  vi.stubGlobal("WebSocket", FakeSocket);
});
afterEach(() => vi.unstubAllGlobals());

function mount() {
  const host = { current: document.createElement("div") };
  return renderHook(() => useTerminalSession(host));
}

describe("useTerminalSession", () => {
  it("connects with the terminal's size and shows output", () => {
    const { result } = mount();
    expect(result.current.kind).toBe("connecting");
    expect(FakeSocket.last.url).toMatch(/\/api\/v1\/terminal\/ws\?cols=80&rows=24$/);
    expect(FakeSocket.last.binaryType).toBe("arraybuffer");
    act(() => FakeSocket.last.open());
    expect(result.current.kind).toBe("open");
    act(() => FakeSocket.last.onmessage?.({ data: new Uint8Array([104, 105]).buffer }));
    expect(xterm.instances[0]?.written[0]).toEqual(new Uint8Array([104, 105]));
  });

  it("sends keys as bytes and resizes as a control message, only while open", () => {
    mount();
    xterm.instances[0]?.data?.("x");
    expect(FakeSocket.last.sent).toEqual([]);
    act(() => FakeSocket.last.open());
    xterm.instances[0]?.data?.("ls\r");
    xterm.instances[0]?.resize?.({ cols: 100, rows: 30 });
    expect(FakeSocket.last.sent[0]).toEqual(new TextEncoder().encode("ls\r"));
    expect(JSON.parse(String(FakeSocket.last.sent[1]))).toEqual({ type: "resize", cols: 100, rows: 30 });
  });

  it("reports the shell's exit code, and a dropped session as exited without one", () => {
    const first = mount();
    act(() => FakeSocket.last.open());
    act(() => FakeSocket.last.onmessage?.({ data: JSON.stringify({ type: "exit", code: 3 }) }));
    act(() => FakeSocket.last.onclose?.());
    expect(first.result.current).toEqual({ kind: "exited", code: 3 });

    const second = mount();
    act(() => FakeSocket.last.open());
    act(() => FakeSocket.last.onclose?.());
    expect(second.result.current).toEqual({ kind: "exited", code: null });
  });

  it("fails when the connection never opened (refused, no session)", () => {
    const { result } = mount();
    act(() => FakeSocket.last.onclose?.());
    expect(result.current.kind).toBe("failed");
  });

  it("closes the socket and the terminal on unmount without touching state", () => {
    const { unmount } = mount();
    const socket = FakeSocket.last;
    unmount();
    expect(socket.closed).toBe(true);
    expect(socket.onclose).toBeNull();
    expect(xterm.instances[0]?.disposed).toBe(true);
  });
});
