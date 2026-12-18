(() => {
  const storageKey = "laros-lang";
  const switcher = document.querySelector(".language");
  const buttons = switcher.querySelectorAll("button");
  const dates = document.querySelectorAll("time[datetime]");
  const page = document.getElementById("translations");
  const portuguese = {
    home: "Início",
    skip: "Ir para o conteúdo",
    navigation: "Navegação principal",
    allPosts: "Todos os artigos",
    requirements: "Requisitos",
    releaseNotes: "Notas de versão",
    installGuide: "Guia de instalação",
    language: "Idioma do site",
    copy: "Copiar",
    copied: "Copiado",
    copyManually: "A área de transferência não está disponível. Copie o texto manualmente.",
    ...JSON.parse(page?.textContent ?? "{}"),
  };

  const translations = [null, "alt", "aria-label", "content"].flatMap((attribute) => {
    const marker = attribute ? `data-i18n-${attribute}` : "data-i18n";
    return Array.from(document.querySelectorAll(`[${marker}]`), (element) => ({
      element,
      attribute,
      english: attribute ? element.getAttribute(attribute) : element.textContent,
      key: element.getAttribute(marker),
    }));
  });

  function setLanguage(language) {
    const isPortuguese = language === "pt";
    document.documentElement.lang = isPortuguese ? "pt-BR" : "en";
    for (const { element, attribute, english, key } of translations) {
      const value = isPortuguese ? portuguese[key] ?? english : english;
      if (attribute) element.setAttribute(attribute, value);
      else element.textContent = value;
    }
    for (const button of buttons) {
      button.setAttribute("aria-pressed", String(button.value === language));
    }
    const format = new Intl.DateTimeFormat(document.documentElement.lang, { dateStyle: "long", timeZone: "UTC" });
    for (const date of dates) date.textContent = format.format(new Date(date.dateTime));
    document.dispatchEvent(new Event("laros-language-change"));
  }

  let stored;
  try { stored = localStorage.getItem(storageKey); } catch { /* Storage may be blocked. */ }
  const preferred = navigator.languages.some((language) => language.toLowerCase().startsWith("pt"));
  setLanguage(stored === "pt" || stored === "en" ? stored : preferred ? "pt" : "en");

  switcher.hidden = false;
  for (const button of buttons) {
    button.addEventListener("click", () => {
      setLanguage(button.value);
      try { localStorage.setItem(storageKey, button.value); } catch { /* Still switch for this page. */ }
    });
  }

  for (const button of document.querySelectorAll("[data-copy]")) {
    const target = document.getElementById(button.dataset.copy);
    const status = document.getElementById(button.dataset.copyStatus ?? "");
    const [copy, copied] = button.children;
    let reset;
    button.hidden = false;
    if (status) document.addEventListener("laros-language-change", () => { status.textContent = ""; });
    button.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(target.textContent);
      } catch {
        target.closest("details")?.setAttribute("open", "");
        const range = document.createRange();
        range.selectNodeContents(target);
        const selection = window.getSelection();
        selection?.removeAllRanges();
        selection?.addRange(range);
        if (status) status.textContent = document.documentElement.lang === "pt-BR"
          ? portuguese.copyManually
          : "Clipboard unavailable. Copy the text manually.";
        return;
      }
      if (status) {
        status.textContent = copied.textContent;
        return;
      }
      copy.hidden = true;
      copied.hidden = false;
      clearTimeout(reset);
      reset = setTimeout(() => {
        copy.hidden = false;
        copied.hidden = true;
      }, 1500);
    });
  }
})();
