// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { useOpenAppRequests } from "@/apps/openRequests";
import type { NotificationDto } from "@/api/generated/NotificationDto";
import { NotificationList } from "./NotificationList";
import type { NotificationsModel } from "./useNotifications";

const NOW = Date.parse("2026-12-11T12:00:00Z");

const blocked: NotificationDto = {
  id: 7, category: "security", level: "warning", code: "sign_in_blocked",
  params: { address: "203.0.113.7", username: "admin" }, message: "blocked", createdAt: "2026-12-11T11:55:00Z", read: false,
};

function model(items: NotificationDto[]): NotificationsModel {
  const unread = items.filter((n) => !n.read).length;
  return { page: { items, unread }, refresh: vi.fn(), markRead: vi.fn(), markAllRead: vi.fn(), remove: vi.fn(), clear: vi.fn() };
}

describe("NotificationList", () => {
  it("words an event from the catalog and marks it read on tap", () => {
    const m = model([blocked]);
    render(<NotificationList model={m} now={NOW} />);
    fireEvent.click(screen.getByText("Sign-ins blocked from 203.0.113.7"));
    expect(m.markRead).toHaveBeenCalledWith(7);
  });

  it("opens the place an event is about and reports it", () => {
    const opened: string[] = [];
    function Shell() {
      useOpenAppRequests((id) => opened.push(id));
      return null;
    }
    const backup: NotificationDto = { ...blocked, id: 8, category: "backup", code: "backup_failed", params: { plan: "Photos", failed: "1", total: "3" } };
    const m = model([backup]);
    const onOpened = vi.fn();
    render(<><Shell /><NotificationList model={m} now={NOW} onOpened={onOpened} /></>);
    fireEvent.click(screen.getByText("Open Backups"));
    expect(m.markRead).toHaveBeenCalledWith(8);
    expect(opened).toEqual(["settings"]);
    expect(onOpened).toHaveBeenCalled();
  });

  it("dismisses one and offers to mark everything read", () => {
    const m = model([blocked]);
    render(<NotificationList model={m} now={NOW} />);
    fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(m.remove).toHaveBeenCalledWith(7);
    fireEvent.click(screen.getByRole("button", { name: "Mark all read" }));
    expect(m.markAllRead).toHaveBeenCalled();
  });

  it("shows the empty state without list actions", () => {
    render(<NotificationList model={model([])} now={NOW} />);
    expect(screen.getByText("No notifications")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Clear" })).toBeNull();
  });
});
