import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { run, target } from "../site/connect/cloudflare/callback.mjs";

function state(origin, version = 1, nonceLength = 32) {
  return Buffer.concat([Buffer.of(version), Buffer.alloc(nonceLength), Buffer.from(origin)]).toString("base64url");
}

test("only canonical private and local origins are allowed", () => {
  for (const origin of [
    "http://127.255.255.254", "http://10.0.0.0:3000", "http://172.16.0.1",
    "http://172.31.255.255", "https://192.168.1.1:444", "http://169.254.0.1",
    "http://100.64.0.0", "http://100.127.255.255", "http://[::1]:3000",
    "http://[fc00::1]", "https://[fd01::1]", "http://[fe80::1]", "http://[febf::1]",
    "http://localhost", "https://home.local", "http://a.b.lan", "http://box.home.arpa",
  ]) {
    assert.equal(target(state(origin)), origin);
  }
  for (const origin of [
    "http://192.168.1.1.evil.example.com", "http://user@127.0.0.1",
    "javascript:alert(1)", "http://2130706433", "http://0x7f000001", "http://0177.0.0.1",
    "http://[::ffff:127.0.0.1]", "http://[::ffff:7f00:1]", "http://home.local.",
    "http://HOME.local", "HTTP://home.local", "http://home.local:80", "https://home.local:443",
    "http://home.local:080", "http://home.local:65536", "http://home.local/",
    "http://café.local", "http://xn--caf-dma.local", "http://xn--caf-dma.box.local",
    "http://172.15.255.255", "http://172.32.0.1", "http://100.63.255.255",
    "http://100.128.0.0", "http://[fe7f::1]", "http://[fec0::1]", "http://.local",
    "http://local", "http://home.example.com", "http://my-device.ts.net",
  ]) {
    assert.equal(target(state(origin)), null, origin);
  }
});

test("rejects invalid, noncanonical and oversized state", () => {
  assert.equal(target(state("http://home.local", 2)), null);
  assert.equal(target(state("http://home.local", 1, 10)), null);
  assert.equal(target("%%%"), null);
  assert.equal(target(state("http://home.local") + "="), null);
  assert.equal(target(state("http://" + "a".repeat(200) + ".local")), null);
  const invalidUtf8 = Buffer.concat([Buffer.of(1), Buffer.alloc(32), Buffer.of(0xff)]);
  assert.equal(target(invalidUtf8.toString("base64url")), null);
});

function page(search, hash = "") {
  const events = [];
  const elements = new Map();
  for (const id of ["card", "heading", "instructions", "paste", "label", "result", "copy", "status",
    "confirm", "destination", "origin", "proceed"]) {
    elements.set(id, {
      hidden: true,
      focus: () => events.push("focus"),
      select: () => events.push("select"),
      addEventListener(type, listener) { this[type] = listener; },
    });
  }
  const fake = {
    document: { documentElement: {}, getElementById: (id) => elements.get(id) },
    navigator: { language: "pt-BR" },
    history: { replaceState: (_state, _title, path) => events.push(["clear", path]) },
    location: { search, hash, pathname: "/connect/cloudflare/", replace: (url) => events.push(["redirect", url]) },
  };
  fake.top = fake.self = fake;
  return { fake, events, elements };
}

test("clears the address first and hands over a code only after the person confirms the address", () => {
  const pending = state("http://192.168.1.1:3000");
  const { fake, events, elements } = page("?code=test%2Bcode&state=" + pending + "&ignored=1");
  run(fake);
  assert.deepEqual(events, [["clear", "/connect/cloudflare/"]]);
  assert.equal(elements.get("confirm").hidden, false);
  assert.equal(elements.get("paste").hidden, true);
  assert.equal(elements.get("origin").textContent, "http://192.168.1.1:3000");
  elements.get("proceed").click();
  assert.deepEqual(events, [
    ["clear", "/connect/cloudflare/"],
    ["redirect", "http://192.168.1.1:3000/connect/cloudflare#code=test%2Bcode&state=" + pending],
  ]);
});

test("fallback offers a response, with clipboard and manual selection", async () => {
  const response = "code=fixture&state=" + state("https://home.example.com");
  const { fake, events, elements } = page("", "#" + response);
  run(fake);
  assert.deepEqual(events, [["clear", "/connect/cloudflare/"]]);
  assert.equal(fake.document.documentElement.lang, "pt-BR");
  assert.equal(elements.get("card").hidden, false);
  assert.equal(elements.get("paste").hidden, false);
  assert.equal(elements.get("result").textContent, response);
  await elements.get("copy").click();
  assert.deepEqual(events.slice(1), ["focus", "select"]);
  fake.navigator.clipboard = { writeText: async (text) => events.push(text) };
  await elements.get("copy").click();
  assert.equal(events.at(-1), response);
});

test("relays denied consent and rejects repeated or suspicious parameter input", () => {
  const pending = state("http://localhost");
  const prefix = "?state=" + pending;
  const denied = page(prefix + "&error=access_denied&iss=https%3A%2F%2Fexample.com");
  run(denied.fake);
  assert.equal(denied.events[1][1], "http://localhost/connect/cloudflare#state="
    + pending + "&error=access_denied&iss=https%3A%2F%2Fexample.com");
  for (const args of [
    [prefix + "&code=first&code=second"], [prefix + "&code=first", "#code=second"],
    [prefix + "&error=%3Cscript%3E"], [prefix + "&code=test&extra=a&extra=b"],
  ]) {
    const { fake, events, elements } = page(...args);
    run(fake);
    assert.deepEqual(events, [["clear", "/connect/cloudflare/"]]);
    assert.equal(elements.get("paste").hidden, true);
  }
});

test("does nothing in a frame", () => {
  const { fake, events, elements } = page("?code=fixture&state=" + state("http://localhost"));
  fake.top = {};
  run(fake);
  assert.deepEqual(events, []);
  assert.equal(elements.get("card").hidden, true);
});


test("callback assets and headers keep the page self-contained", () => {
  const html = readFileSync(new URL("../site/connect/cloudflare/index.html", import.meta.url), "utf8");
  assert.match(html, /default-src 'none'; script-src 'self'; style-src 'self'; base-uri 'none'; form-action 'none'/);
  assert.match(html, /name="referrer" content="no-referrer"/);
  assert.match(html, /name="robots" content="noindex"/);
  assert.deepEqual([...html.matchAll(/(?:src|href)="([^"]+)"/g)].map((match) => match[1]),
    ["./callback.css", "./callback.mjs"]);
  assert.match(html, /<label id="label" for="result">/);
  assert.match(html, /role="status"/);
});
