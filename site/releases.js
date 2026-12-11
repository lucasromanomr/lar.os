const githubReleases = "https://github.com/lucasromanomr/lar.os/releases";
const apiReleases = "https://api.github.com/repos/lucasromanomr/lar.os/releases";

function escapeHtml(text) {
  const entities = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
  return text.replace(/[&<>"']/g, (character) => entities[character]);
}

function inline(text) {
  const tokens = /`([^`]+)`|\*\*(.+?)\*\*|\[([^\]]+)\]\((https:\/\/[^\s)]+)\)/gi;
  return text.replace(tokens, (_, code, bold, label, url) => {
    if (code !== undefined) return `<code>${code}</code>`;
    if (bold !== undefined) return `<strong>${inline(bold)}</strong>`;
    return `<a href="${url}">${label}</a>`;
  });
}

/** Renders the site's Markdown subset and escapes all input before parsing. */
export function renderMarkdown(markdown) {
  const blocks = [];
  let lines = [];
  let kind;
  let fence;

  function flush() {
    if (kind === "code") blocks.push(`<pre><code>${lines.join("\n")}</code></pre>`);
    if (kind === "list") blocks.push(`<ul>${lines.map((line) => `<li>${inline(line)}</li>`).join("")}</ul>`);
    if (kind === "paragraph") blocks.push(`<p>${inline(lines.join(" "))}</p>`);
    kind = undefined;
    lines = [];
  }

  // shortcut: basic Markdown only. Use the GitHub link for other formatting.
  for (const line of escapeHtml(markdown).split(/\r?\n/)) {
    const marker = line.match(/^ {0,3}(`{3,}|~{3,})(.*)$/);
    if (fence) {
      if (marker?.[1].startsWith(fence) && !marker[2].trim()) {
        flush();
        fence = undefined;
      } else {
        lines.push(line);
      }
      continue;
    }

    const heading = line.match(/^ {0,3}(#{1,6})\s+(.+)$/);
    const bullet = line.match(/^ {0,3}[-+*]\s+(.+)$/);
    if (marker || heading || !line.trim()) {
      flush();
      if (marker) {
        fence = marker[1];
        kind = "code";
      } else if (heading) {
        const level = Math.min(heading[1].length + 2, 6);
        blocks.push(`<h${level}>${inline(heading[2])}</h${level}>`);
      }
    } else {
      const next = bullet ? "list" : "paragraph";
      if (kind !== next) flush();
      kind = next;
      lines.push(bullet ? bullet[1] : line.trim());
    }
  }
  flush();
  return blocks.join("\n");
}

function renderRelease(release, template, translatedNotes) {
  const card = template.content.cloneNode(true);
  card.querySelector('h2 [data-lang="en"]').textContent = release.name || release.tag_name;
  card.querySelector('h2 [data-lang="pt"]').textContent = `LarOS ${release.tag_name.replace(/^v/, "")}`;
  card.querySelector("code").textContent = release.tag_name;
  card.querySelector("time").dateTime = release.published_at || release.created_at;
  if (release.prerelease) {
    const badge = /-beta(?:[.-]|$)/i.test(release.tag_name) ? ".badge" : ".prerelease";
    card.querySelector(badge).hidden = false;
  }
  card.querySelector('.release-body[data-lang="en"]').innerHTML = renderMarkdown(release.body ?? "");
  if (translatedNotes) {
    card.querySelector('.release-body[data-lang="pt"]').innerHTML = renderMarkdown(translatedNotes);
  }
  card.querySelector("article > a").href = `${githubReleases}/tag/${encodeURIComponent(release.tag_name)}`;
  return card;
}

async function loadReleases() {
  const loading = document.getElementById("loading");
  const list = document.getElementById("releases");
  const template = document.getElementById("release");
  const translations = new Map(Object.entries(JSON.parse(document.getElementById("release-translations").textContent)));
  const cards = document.createDocumentFragment();
  const formatDates = () => {
    const format = new Intl.DateTimeFormat(document.documentElement.lang, { dateStyle: "long", timeZone: "UTC" });
    for (const date of list.querySelectorAll("time")) {
      date.textContent = format.format(new Date(date.dateTime));
    }
  };

  loading.hidden = false;
  try {
    const pageSize = 100;
    for (let page = 1; ; page++) {
      const response = await fetch(`${apiReleases}?per_page=${pageSize}&page=${page}`);
      if (!response.ok) throw new Error(`GitHub returned ${response.status}`);
      const releases = await response.json();
      for (const release of releases) {
        cards.append(renderRelease(release, template, translations.get(release.tag_name)));
      }
      if (releases.length < pageSize) break;
    }
    document.getElementById("empty").hidden = cards.hasChildNodes();
    list.append(cards);
    formatDates();
    document.addEventListener("laros-language-change", formatDates);
  } catch {
    document.getElementById("unavailable").hidden = false;
  } finally {
    loading.hidden = true;
  }
}

if (typeof document !== "undefined") loadReleases();
