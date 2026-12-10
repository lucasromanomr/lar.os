// Starts a browser download from a URL without leaving the page.

/** Clicks a temporary `<a download>`, so the page stays where it is. */
export function startDownload(url: string, name: string): void {
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.rel = "noopener";
  document.body.append(link);
  link.click();
  link.remove();
}
