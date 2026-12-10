// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Sidebar, SidebarSection } from "./Sidebar";
import { SidebarItem } from "./SidebarItem";

describe("Sidebar", () => {
  it("is a named navigation that marks the current item", () => {
    const onSelect = vi.fn();
    render(
      <Sidebar label="Places">
        <SidebarSection title="This server">
          <SidebarItem label="Data" selected onSelect={() => {}} />
          <SidebarItem label="Media" onSelect={onSelect} />
        </SidebarSection>
      </Sidebar>,
    );
    expect(screen.getByRole("navigation", { name: "Places" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Data" }).getAttribute("aria-current")).toBe("page");
    fireEvent.click(screen.getByRole("button", { name: "Media" }));
    expect(onSelect).toHaveBeenCalledOnce();
  });

  it("announces an unavailable item and ignores activation", () => {
    const onSelect = vi.fn();
    render(
      <Sidebar label="Places">
        <SidebarSection>
          <SidebarItem label="Camera" disabled onSelect={onSelect} />
        </SidebarSection>
      </Sidebar>,
    );
    const item = screen.getByRole("button", { name: "Camera" });
    expect(item.getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(item);
    expect(onSelect).not.toHaveBeenCalled();
  });
});
