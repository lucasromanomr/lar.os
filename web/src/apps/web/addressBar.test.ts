// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from "vitest";
import { setCurrentUser } from "@/auth/currentUser";
import { addressBarVisible, resetAddressBars, setAddressBar } from "./addressBar";

afterEach(() => {
  vi.unstubAllGlobals();
  localStorage.clear();
  resetAddressBars();
  setCurrentUser(null);
});

it("keeps each account, shortcut and installed app independent", () => {
  setCurrentUser({ username: "ana", role: "member" });
  setAddressBar("web:link:7", false);
  expect(addressBarVisible("web:7")).toBe(true);
  expect(addressBarVisible("web:link:8")).toBe(true);
  setCurrentUser({ username: "alex", role: "admin" });
  expect(addressBarVisible("web:link:7")).toBe(true);
  setCurrentUser({ username: "ana", role: "member" });
  expect(addressBarVisible("web:link:7")).toBe(false);
});

it("can hide and restore without browser storage and clears temporary choices on sign-out", () => {
  vi.stubGlobal("localStorage", undefined);
  setAddressBar("web:reader", false);
  expect(addressBarVisible("web:reader")).toBe(false);
  setAddressBar("web:reader", true);
  expect(addressBarVisible("web:reader")).toBe(true);
  setAddressBar("web:reader", false);
  resetAddressBars();
  expect(addressBarVisible("web:reader")).toBe(true);
});
