// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { copyText } from "./copyText";

const clipboard = Object.getOwnPropertyDescriptor(navigator, "clipboard");

function setClipboard(value: unknown) {
  Object.defineProperty(navigator, "clipboard", { value, configurable: true });
}

function setExecCommand(impl: () => boolean) {
  const exec = vi.fn(impl);
  Object.defineProperty(document, "execCommand", { value: exec, configurable: true });
  return exec;
}

afterEach(() => {
  if (clipboard) Object.defineProperty(navigator, "clipboard", clipboard);
  else Reflect.deleteProperty(navigator, "clipboard");
  vi.restoreAllMocks();
});

describe("copyText", () => {
  it("uses the Clipboard API when the page has it", async () => {
    const writeText = vi.fn(() => Promise.resolve());
    setClipboard({ writeText });
    const exec = setExecCommand(() => true);
    await expect(copyText("lar_abc")).resolves.toBe(true);
    expect(writeText).toHaveBeenCalledWith("lar_abc");
    expect(exec).not.toHaveBeenCalled();
  });

  it("falls back to a hidden field next to the button on plain HTTP", async () => {
    setClipboard(undefined);
    const box = document.createElement("div");
    const button = document.createElement("button");
    box.append(button);
    document.body.append(box);
    let copied = "";
    const exec = setExecCommand(() => {
      const field = box.querySelector("textarea");
      copied = field?.value ?? "";
      return true;
    });
    await expect(copyText("claude mcp add", button)).resolves.toBe(true);
    expect(exec).toHaveBeenCalledWith("copy");
    expect(copied).toBe("claude mcp add");
    expect(box.querySelector("textarea")).toBeNull();
    box.remove();
  });

  it("falls back when the Clipboard API refuses, and reports a copy that failed", async () => {
    setClipboard({ writeText: () => Promise.reject(new DOMException("denied", "NotAllowedError")) });
    setExecCommand(() => false);
    await expect(copyText("x")).resolves.toBe(false);
  });
});
