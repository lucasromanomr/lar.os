import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { locale } from "./i18n";
import { bindDocument, settings } from "./settings/store";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/shell.css";
import "./styles/handheld.css";
import "./styles/apps.css";
import "./styles/files.css";

document.documentElement.lang = locale;
bindDocument(settings);
void settings.load();

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
