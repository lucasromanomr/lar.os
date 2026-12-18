// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import * as apps from "@/apps/openRequests";
import { setCurrentUser } from "@/auth/currentUser";
import { t } from "@/i18n";
import ptBR from "@/i18n/pt-BR.json";
import * as shell from "@/shell/common/search/GlobalSearch";
import * as settings from "../navigation";
import { searchSettings } from "../settingSearch";
import { TutorialsPage } from "./TutorialsPage";
import { topicTitle, visibleTopics } from "./topics";

afterEach(() => {
  cleanup();
  setCurrentUser(null);
  vi.restoreAllMocks();
});

describe("Help and tutorials", () => {
  it("opens a lesson directly from Settings search, including after closing the same result", () => {
    const target = searchSettings("tutorials recover")[0];
    expect(target?.anchor).toBe("tutorials.recovery.title");
    const { rerender } = render(<TutorialsPage target={target} />);
    const lesson = screen.getByText(t("tutorials.recovery.title")).closest("details");
    expect(lesson?.open).toBe(true);
    if (!lesson) throw new Error("Missing lesson");
    lesson.open = false;
    rerender(<TutorialsPage target={searchSettings("tutorials recover")[0]} />);
    expect(lesson.open).toBe(true);
  });

  it("keeps matching controls ahead of explanations", () => {
    const results = searchSettings("icon");
    expect(results[0]?.pageId).toBe("appearance");
    expect(results.at(-1)?.anchor).toBe("tutorials.appearance.title");
  });

  it("uses the same member permissions in search and the guide", () => {
    setCurrentUser({ username: "ana", role: "member" });
    render(<TutorialsPage target={{ pageId: "tutorials", anchor: "tutorials.store.title" }} />);
    expect(screen.getByText(t("tutorials.files.title"))).toBeTruthy();
    expect(screen.getByText(t("tutorials.security.title"))).toBeTruthy();
    for (const word of ["install", "backup", "docker", "icons"]) expect(searchSettings("tutorials " + word)).toEqual([]);
    expect(screen.queryByText(t("tutorials.store.title"))).toBeNull();
    expect(screen.queryByText(t("tutorials.tags.title"))).toBeNull();
    expect(screen.queryByText(t("tutorials.backup.title"))).toBeNull();
  });

  it("only navigates when asked, using the real app and settings destinations", () => {
    const search = vi.spyOn(shell, "openGlobalSearch").mockImplementation(() => {});
    const app = vi.spyOn(apps, "requestOpenApp").mockImplementation(() => {});
    const page = vi.spyOn(settings, "openSettingsPage").mockImplementation(() => {});
    const { container } = render(<TutorialsPage />);
    expect(search).not.toHaveBeenCalled();
    expect(app).not.toHaveBeenCalled();
    expect(page).not.toHaveBeenCalled();
    for (const topic of visibleTopics()) {
      const anchor = topicTitle(topic);
      const article = container.querySelector<HTMLElement>(`[data-anchor="${anchor}"]`);
      if (!article) throw new Error("Missing lesson " + anchor);
      const lesson = within(article);
      expect(ptBR[anchor]).toBeTruthy();
      fireEvent.click(lesson.getByText(t(anchor)));
      expect(lesson.getAllByRole("listitem")).toHaveLength(3);
      fireEvent.click(lesson.getByRole("button", { name: t("tutorials.open", { name: t(topic.label) }) }));
    }
    expect(search).toHaveBeenCalledOnce();
    expect(app.mock.calls).toEqual([["files"], ["store"], ["installed"], ["installed"]]);
    expect(page.mock.calls).toEqual([["files"], ["backups"], ["backups"], ["account"], ["appearance"]]);
  });
});
