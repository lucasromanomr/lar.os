import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError, setTransport, setUnauthorizedHandler } from "./client";
import { downloadUrl, filesApi, thumbnailUrl, uploadFile } from "./files";

/** Stand-in for XMLHttpRequest: records the request; the test plays the server's part. */
class FakeXhr {
  static last: FakeXhr;
  method = "";
  url = "";
  headers: Record<string, string> = {};
  body: unknown;
  status = 0;
  statusText = "";
  response: unknown = null;
  responseType = "";
  aborted = false;
  upload: { onprogress?: (event: { loaded: number }) => void } = {};
  onload?: () => void;
  onerror?: () => void;
  onabort?: () => void;
  constructor() {
    FakeXhr.last = this;
  }
  open(method: string, url: string) {
    this.method = method;
    this.url = url;
  }
  setRequestHeader(name: string, value: string) {
    this.headers[name] = value;
  }
  send(body: unknown) {
    this.body = body;
  }
  abort() {
    this.aborted = true;
    this.onabort?.();
  }
  answer(status: number, response: unknown, statusText = "") {
    Object.assign(this, { status, response, statusText });
    this.onload?.();
  }
}

beforeEach(() => vi.stubGlobal("XMLHttpRequest", FakeXhr));
afterEach(() => {
  vi.unstubAllGlobals();
  setUnauthorizedHandler(() => {});
});

const tricky = "A & B/#1 ?=%.txt";

describe("files URLs", () => {
  it("encode the whole path so it stays one query value", () => {
    expect(downloadUrl(tricky)).toBe("/api/v1/files/download?path=A%20%26%20B%2F%231%20%3F%3D%25.txt");
    expect(downloadUrl("a.png", true)).toBe("/api/v1/files/download?path=a.png&inline=1");
    expect(thumbnailUrl("x/y.pdf")).toBe("/api/v1/files/thumbnail?path=x%2Fy.pdf");
  });

  it("encode list and info paths the same way", async () => {
    const transport = vi.fn(async () => new Response("{}", { status: 200 }));
    setTransport(transport);
    await filesApi.list(tricky);
    await filesApi.info("..");
    expect(transport.mock.calls.map((call) => (call as unknown[])[0])).toEqual([
      "/api/v1/files/list?path=A%20%26%20B%2F%231%20%3F%3D%25.txt",
      "/api/v1/files/info?path=..",
    ]);
  });
});

describe("uploadFile", () => {
  const file = new File(["12345"], "a&b.txt");

  it("streams raw bytes to an encoded URL and reports progress", async () => {
    const onProgress = vi.fn();
    const done = uploadFile("My Docs", file, { overwrite: true, onProgress });
    const xhr = FakeXhr.last;
    expect(xhr.method).toBe("POST");
    expect(xhr.url).toBe("/api/v1/files/upload?dir=My%20Docs&name=a%26b.txt&overwrite=1");
    expect(xhr.headers["Content-Type"]).toBe("application/octet-stream");
    expect(xhr.body).toBe(file);
    xhr.upload.onprogress?.({ loaded: 3 });
    expect(onProgress).toHaveBeenCalledWith(3);
    xhr.answer(201, { name: "a&b.txt" });
    await expect(done).resolves.toEqual({ name: "a&b.txt" });
  });

  it("rejects with the server's code, or one derived from the status", async () => {
    const clash = uploadFile("", file);
    FakeXhr.last.answer(409, { error: "exists", code: "conflict" });
    await expect(clash).rejects.toMatchObject({ status: 409, code: "conflict", message: "exists" });
    const proxy = uploadFile("", file);
    FakeXhr.last.answer(413, null, "Payload Too Large");
    await expect(proxy).rejects.toMatchObject({ status: 413, code: "http_413", message: "Payload Too Large" });
  });

  it("sends an expired session back to sign-in", async () => {
    const handler = vi.fn();
    setUnauthorizedHandler(handler);
    const done = uploadFile("", file);
    FakeXhr.last.answer(401, { error: "sign in", code: "unauthorized" });
    await expect(done).rejects.toBeInstanceOf(ApiError);
    expect(handler).toHaveBeenCalledOnce();
  });

  it("maps network errors and cancellation to their own codes", async () => {
    const lost = uploadFile("", file);
    FakeXhr.last.onerror?.();
    await expect(lost).rejects.toMatchObject({ status: 0, code: "network" });
    const controller = new AbortController();
    const cancelled = uploadFile("", file, { signal: controller.signal });
    controller.abort();
    expect(FakeXhr.last.aborted).toBe(true);
    await expect(cancelled).rejects.toMatchObject({ code: "aborted" });
  });
});
