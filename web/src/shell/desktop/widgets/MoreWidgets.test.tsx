// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { dockerSpaceApi } from "@/api/dockerSpace";
import type { Link } from "@/api/links";
import { FakeAudio } from "../../common/player/fakeAudio";
import { playAudio, setAudioFactory, stopPlayer } from "../../common/player/playerStore";
import { WidgetSettings } from "../../handheld/home/WidgetSettings";
import { WidgetView } from "../../handheld/home/WidgetView";
import { type HomeWidget, type WidgetKind, type WidgetList, newWidget } from "../../handheld/home/widgetModel";
import { shownLinks } from "./LinksWidget";

const store = vi.hoisted(() => ({ links: [] as Link[] }));
vi.mock("@/lib/serverUrl/serverAddresses", () => ({ serverUrl: (url: string) => url, useServerAddresses: () => ({}) }));
vi.mock("../../common/links/linksStore", () => ({ useLinks: () => ({ links: store.links, loaded: true }) }));

const link = (id: number, title: string): Link => ({ id, title, url: `http://${title}.lan`, icon: "glyph", iconUrl: null, createdAt: "2026-12-01T00:00:00Z" });
const draw = (kind: WidgetKind, patch: Partial<HomeWidget> = {}) => render(<WidgetView widget={{ ...newWidget(kind, kind), ...patch }} metrics={null} summary={null} />);

afterEach(() => {
  vi.restoreAllMocks();
  store.links = [];
  act(() => stopPlayer());
});

describe("shortcuts widget", () => {
  it("shows the picked links in their order, or all, as many as fit", () => {
    const links = [1, 2, 3, 4, 5, 6].map((n) => link(n, `site${n}`));
    expect(shownLinks(newWidget("links", "l"), links).map((l) => l.id)).toEqual([1, 2, 3, 4]);
    expect(shownLinks({ ...newWidget("links", "l"), links: [5, 99, 2] }, links).map((l) => l.id)).toEqual([5, 2]);
    expect(shownLinks({ ...newWidget("links", "l"), size: "wide" }, links)).toHaveLength(6);
  });

  it("opens each link in a new tab, and says how to add some when there are none", () => {
    const { unmount } = draw("links");
    expect(screen.getByText("Add links to the desktop or home screen first.")).toBeTruthy();
    unmount();
    store.links = [link(1, "router")];
    draw("links", { size: "wide" });
    const anchor = screen.getByRole("link", { name: "router" });
    expect(anchor.getAttribute("target")).toBe("_blank");
  });

  it("picks which links to show; turning all off goes back to all", () => {
    store.links = [link(1, "a"), link(2, "b")];
    let latest: WidgetList = { widgets: [] };
    function Harness() {
      const [list, setList] = useState<WidgetList>({ widgets: [newWidget("links", "links")] });
      const update = (change: (l: WidgetList) => WidgetList) => setList((l) => (latest = change(l)));
      return <WidgetSettings id="links" widgets={list.widgets} update={update} onClose={() => {}} />;
    }
    render(<Harness />);
    fireEvent.click(screen.getByRole("switch", { name: "a" }));
    expect(latest.widgets[0]?.links).toEqual([2]);
    fireEvent.click(screen.getByRole("switch", { name: "b" }));
    expect(latest.widgets[0]?.links).toBeUndefined();
  });
});

describe("now playing widget", () => {
  it("says how to start music, then shows the song with its controls", () => {
    setAudioFactory(() => new FakeAudio() as unknown as HTMLAudioElement);
    draw("player", { size: "wide" });
    expect(screen.getByText("Nothing playing. Open a song in Files.")).toBeTruthy();
    act(() => playAudio({ path: "Music/Album/01 Song.mp3", name: "01 Song.mp3" }));
    expect(screen.getByText("01 Song")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Pause" }));
    expect(screen.getByRole("button", { name: "Play" })).toBeTruthy();
  });
});

describe("Docker space widget", () => {
  it("adds up every category and says what a cleanup frees", async () => {
    const category = (sizeBytes: number) => ({ count: 1, sizeBytes, unusedCount: 0, unusedBytes: 0, reclaimableCount: 0, reclaimableBytes: 0 });
    vi.spyOn(dockerSpaceApi, "usage").mockResolvedValue({ images: category(3 * 1024 ** 3), containers: category(0), volumes: category(1024 ** 3), buildCache: category(0), reclaimableBytes: 512 * 1024 ** 2 });
    draw("docker", { size: "wide" });
    expect(await screen.findByText("4 GB")).toBeTruthy();
    expect(screen.getByText("512 MB reclaimable")).toBeTruthy();
    expect(screen.getByText("Images")).toBeTruthy();
  });
});
