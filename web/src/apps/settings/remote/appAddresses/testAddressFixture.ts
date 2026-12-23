import type { AddressRow } from "./addressPresentation";

/** A representative row returned by the app address API. */
export const fixture: AddressRow = {
  appId: "notes", name: "Notes", icon: null, hostname: "notes-home.example.com",
  automaticHostname: "notes-home.example.com", state: "active",
  label: null, custom: false, ignoredLabel: null, reason: null, handMadeHostnames: [],
};

