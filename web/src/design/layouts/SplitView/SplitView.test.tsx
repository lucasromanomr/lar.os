// @vitest-environment happy-dom
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { TitleSlotContext } from "../../hooks/titleSlot";
import { SplitView } from "./SplitView";

/** ResizeObserver whose reported width the test sets, since happy-dom does no layout. */
let observers: ((width: number) => void)[] = [];
class FakeResizeObserver {
  constructor(private readonly callback: ResizeObserverCallback) {}
  observe() {
    observers.push((width) => this.callback([{ contentRect: { width } } as ResizeObserverEntry], this as unknown as ResizeObserver));
  }
  disconnect() {}
}
const resize = (width: number) => act(() => observers.forEach((report) => report(width)));

beforeEach(() => {
  observers = [];
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
});
afterEach(() => vi.unstubAllGlobals());

function view(onDismiss?: () => void, sidebarVisible = true) {
  return render(
    <SplitView sidebar={<button type="button">Recents</button>} sidebarVisible={sidebarVisible} onDismiss={onDismiss} dismissLabel="Hide sidebar">
      <p>content</p>
    </SplitView>,
  );
}

describe("SplitView", () => {
  it("shows the sidebar beside the panel on a wide window", () => {
    const onDismiss = vi.fn();
    view(onDismiss);
    resize(900);
    expect(screen.getByRole("main").textContent).toBe("content");
    expect(screen.queryByRole("button", { name: "Hide sidebar" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Recents" }));
    expect(onDismiss).not.toHaveBeenCalled();
  });

  it("floats the sidebar on a narrow window and hides it on a pick or a click beside it", () => {
    const onDismiss = vi.fn();
    view(onDismiss);
    resize(500);
    fireEvent.click(screen.getByRole("button", { name: "Recents" }));
    fireEvent.click(screen.getByRole("button", { name: "Hide sidebar" }));
    expect(onDismiss).toHaveBeenCalledTimes(2);
  });

  it("never floats without a way to dismiss it, or while it is hidden", () => {
    view(undefined);
    resize(500);
    expect(screen.queryByRole("button", { name: "Hide sidebar" })).toBeNull();
  });

  it("hides the sidebar column when asked", () => {
    const { container } = view(vi.fn(), false);
    resize(500);
    expect(container.querySelector("[hidden]")).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Hide sidebar" })).toBeNull();
  });
  it("puts a collapse button at the top of the sidebar", () => {
    const onToggle = vi.fn();
    render(
      <SplitView sidebar={<p>entries</p>} sidebarToggle={{ label: "Hide sidebar", showLabel: "Show sidebar", onToggle }}>
        <p>content</p>
      </SplitView>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Hide sidebar" }));
    expect(onToggle).toHaveBeenCalledOnce();
  });

  it("puts the toggle in the window's title bar when there is one, open or collapsed", () => {
    const slot = document.createElement("div");
    document.body.append(slot);
    const onToggle = vi.fn();
    const draw = (visible: boolean) => (
      <TitleSlotContext value={slot}>
        <SplitView sidebar={<p>entries</p>} sidebarVisible={visible} sidebarToggle={{ label: "Hide sidebar", showLabel: "Show sidebar", onToggle }}>
          <p>content</p>
        </SplitView>
      </TitleSlotContext>
    );
    const { rerender } = render(draw(true));
    const hide = within(slot).getByRole("button", { name: "Hide sidebar" });
    expect(hide.getAttribute("aria-pressed")).toBe("true");
    expect(screen.getAllByRole("button", { name: "Hide sidebar" })).toHaveLength(1);
    rerender(draw(false));
    fireEvent.click(within(slot).getByRole("button", { name: "Show sidebar" }));
    expect(onToggle).toHaveBeenCalledOnce();
    slot.remove();
  });
});
