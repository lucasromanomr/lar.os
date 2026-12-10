import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { SharePage } from "./SharePage";
import { SharedFile } from "./SharedFile";
import { UnlockForm } from "./UnlockForm";

describe("SharedFile", () => {
  it("shows the kind, size and a Download button", () => {
    const item = { name: "report.pdf", isFolder: false, sizeBytes: 2048, modified: "2026-12-10T12:00:00Z" };
    const html = renderToStaticMarkup(<SharedFile token="tok" item={item} />);
    expect(html).toContain("2 KB");
    expect(html).toContain("Download");
  });
});

describe("UnlockForm", () => {
  it("asks for the password with Open disabled until typed", () => {
    const html = renderToStaticMarkup(<UnlockForm token="tok" onUnlocked={vi.fn()} />);
    expect(html).toContain('type="password"');
    expect(html).toMatch(/<button[^>]*type="submit"[^>]*disabled/);
  });
});

describe("SharePage", () => {
  it("asks search engines not to index the page", () => {
    const html = renderToStaticMarkup(<SharePage token="tok" />);
    expect(html).toContain('<meta name="robots" content="noindex, nofollow"/>');
  });
});
