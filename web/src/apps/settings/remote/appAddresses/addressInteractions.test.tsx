// @vitest-environment happy-dom
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { t, type Locale, type MessageKey, type Vars } from "@/i18n";
import type * as I18n from "@/i18n";
import { AppAddressRow } from "./AppAddressRow";
import { ExposureNotice } from "./ExposureNotice";
import { fixture } from "./testAddressFixture";

const language = vi.hoisted(() => ({ current: "en" as Locale }));
vi.mock("@/i18n", async (original) => {
  const i18n = await original<typeof I18n>();
  const en = (await import("@/i18n/en.json")).default;
  const pt = (await import("@/i18n/pt-BR.json")).default;
  return { ...i18n, t: (key: MessageKey, vars?: Vars) => i18n.translate(language.current === "en" ? en : pt, en, key, vars) };
});

afterEach(() => { vi.unstubAllGlobals(); });

function measureRow() {
  let reportWidth = (_width: number) => {};
  vi.stubGlobal("ResizeObserver", class {
    constructor(private readonly report: ResizeObserverCallback) {}
    observe(target: Element) {
      if (target.tagName === "LI") {
        reportWidth = (width) => this.report([{ contentRect: { width } } as ResizeObserverEntry], this as unknown as ResizeObserver);
      }
    }
    disconnect() {}
  });
  return (width: number) => act(() => reportWidth(width));
}

it.each([
  { locale: "en", edit: "Edit", name: "Edit address for Notes", menuItem: "Edit address" },
  { locale: "pt-BR", edit: "Editar", name: "Editar endereço de Notes", menuItem: "Editar endereço" },
] as const)("offers one edit action at each row width and returns focus in $locale", async ({ locale, edit, name, menuItem }) => {
  language.current = locale;
  const user = userEvent.setup();
  const width = measureRow();
  render(<ul><AppAddressRow row={fixture} manage suffix=".example.com" /></ul>);
  const menu = screen.getByRole("button", { name: t("appAddresses.rows.actions", { app: fixture.name }) });
  const editor = () => screen.getByRole("dialog", { name });
  const editAction = { name };

  width(479);
  expect(screen.queryByRole("button", editAction)).toBeNull();
  await user.click(menu);
  await user.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: menuItem }));
  expect(editor()).toBeTruthy();
  width(480);
  await user.keyboard("{Escape}");
  await waitFor(() => expect(document.activeElement).toBe(menu));

  const button = screen.getByRole("button", editAction);
  expect(button.textContent).toBe(edit);
  await user.click(menu);
  expect(within(screen.getByRole("menu")).queryByRole("menuitem", { name: menuItem })).toBeNull();
  await user.keyboard("{Escape}");
  button.focus();
  await user.keyboard("{Enter}");
  expect(editor()).toBeTruthy();
  await user.keyboard("{Escape}");
  await waitFor(() => expect(document.activeElement).toBe(button));
});

it.each([
  ["en", "Learn more"],
  ["pt-BR", "Saiba mais"],
] as const)("keeps consent outside keyboard-opened optional guidance in %s", async (locale, label) => {
  language.current = locale;
  const user = userEvent.setup();
  const service = "http://192.168.0.2:3000";
  render(<ExposureNotice service={service} />);
  const button = screen.getByRole("button", { name: label });
  const section = document.getElementById(button.getAttribute("aria-controls") ?? "");
  expect(button.getAttribute("aria-expanded")).toBe("false");
  expect(section?.hidden).toBe(true);
  expect(screen.getByText(t("appAddresses.exposure")).closest("[hidden]")).toBeNull();
  expect(screen.getByText(t("appAddresses.adopt", { service })).closest("[hidden]")).toBeNull();
  await user.tab();
  expect(document.activeElement).toBe(button);
  await user.keyboard("{Enter}");
  expect(button.getAttribute("aria-expanded")).toBe("true");
  for (const key of ["access", "limit", "phones", "homeAssistant"] as const) {
    expect(screen.getByText(t(`appAddresses.${key}`)).closest("[hidden]")).toBeNull();
  }
  await user.keyboard(" ");
  expect(section?.hidden).toBe(true);
  expect(document.activeElement).toBe(button);
});
