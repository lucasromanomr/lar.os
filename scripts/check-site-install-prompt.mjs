import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { test } from "node:test";

const requireFromWeb = createRequire(new URL("../web/package.json", import.meta.url));
const { Window } = await import(requireFromWeb.resolve("happy-dom"));
const [html, i18n] = await Promise.all([
  readFile(new URL("../site/index.html", import.meta.url), "utf8"),
  readFile(new URL("../site/i18n.js", import.meta.url), "utf8"),
]);

test("copies the active locale and reveals the prompt when the clipboard is unavailable", async () => {
  const window = new Window({
    url: "https://laros.invalid/",
    settings: { disableJavaScriptFileLoading: true, disableJavaScriptEvaluation: true },
  });
  try {
    const { document } = window;
    const clipboard = {
      written: "",
      async writeText(text) { this.written = text; },
    };
    document.write(html);
    const runSite = new Function("window", "document", "localStorage", "navigator", "Event", i18n);
    runSite(window, document, window.localStorage, { languages: ["en-US"], clipboard }, window.Event);

    assert.match(document.getElementById("cmd").textContent.trim(), /get\.sh \| sudo bash$/);
    const prompt = document.getElementById("install-prompt");
    const details = prompt.closest("details");
    const copy = document.querySelector('[data-copy="install-prompt"]');
    const status = document.getElementById("install-prompt-status");

    copy.click();
    await Promise.resolve();
    assert.equal(status.textContent, "Copied");
    assert.equal(clipboard.written, prompt.textContent);
    assert.match(clipboard.written, /\| bash -s -- --check --json/);
    assert.match(clipboard.written, /--skip-docker/);
    assert.match(clipboard.written, /wait for my approval/);
    assert.equal(details.open, false);

    document.querySelector('.language button[value="pt"]').click();
    assert.equal(status.textContent, "");
    copy.click();
    await Promise.resolve();
    assert.equal(status.textContent, "Copiado");
    assert.equal(clipboard.written, prompt.textContent);
    assert.match(clipboard.written, /\| bash -s -- --check --json/);
    assert.match(clipboard.written, /--skip-docker/);
    assert.match(clipboard.written, /aguarde minha aprovação/);

    clipboard.writeText = async () => { throw new Error("Clipboard unavailable"); };
    copy.click();
    await Promise.resolve();
    assert.equal(details.open, true);
    assert.match(status.textContent, /manualmente/);
    assert.equal(window.getSelection().toString(), prompt.textContent);
  } finally {
    await window.close();
  }
});
