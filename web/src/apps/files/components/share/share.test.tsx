import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import type { ShareLink } from "@/api/shareLinks";
import { DEFAULT_OPTIONS } from "../../lib/shareOptions";
import { LinkRow } from "./LinkRow";
import { ShareForm } from "./ShareForm";
import { ShareResult } from "./ShareResult";

const link: ShareLink = {
  id: 1, path: "Photos/2024", name: "2024", isFolder: true, createdAt: "2026-12-01T00:00:00Z",
  expiresAt: null, maxDownloads: 10, downloads: 3, hasPassword: true, active: true,
};
const now = new Date("2026-12-10T00:00:00Z");

describe("LinkRow", () => {
  it("shows the path, limits, the lock and Revoke", () => {
    const html = renderToStaticMarkup(<LinkRow link={link} now={now} onRevoke={vi.fn()} />);
    expect(html).toContain("Photos/2024 · Never expires · 3 of 10 downloads");
    expect(html).toContain('aria-label="Password protected"');
    expect(html).toContain("Active");
    expect(html).toContain("Revoke");
  });

  it("marks a used-up link as inactive", () => {
    const html = renderToStaticMarkup(<LinkRow link={{ ...link, active: false, hasPassword: false }} now={now} onRevoke={vi.fn()} />);
    expect(html).toContain("Inactive");
    expect(html).not.toContain("Password protected");
  });
});

describe("ShareForm", () => {
  const props = { options: DEFAULT_OPTIONS, onChange: vi.fn(), onPasswordOn: vi.fn(), onLimitOn: vi.fn(), errors: {} };

  it("hides the password and limit fields until switched on", () => {
    const html = renderToStaticMarkup(<ShareForm {...props} passwordOn={false} limitOn={false} />);
    expect(html).toContain("7 days");
    expect(html).not.toContain('type="password"');
    expect(html).not.toContain('type="number"');
  });

  it("shows the fields and their errors when on", () => {
    const html = renderToStaticMarkup(<ShareForm {...props} passwordOn limitOn errors={{ password: "Too short" }} />);
    expect(html).toContain('type="password"');
    expect(html).toContain('type="number"');
    expect(html).toContain("Too short");
  });
});

describe("ShareResult", () => {
  it("shows the address read-only with Copy", () => {
    const html = renderToStaticMarkup(<ShareResult url="https://lar.local/s/abc" />);
    expect(html).toContain('value="https://lar.local/s/abc"');
    expect(html).toContain("readOnly");
    expect(html).toContain("Copy");
  });
});
