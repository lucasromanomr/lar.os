import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { initAppearance } from "./design";
import { locale } from "./i18n";
import "./design/base/index.css";

document.documentElement.lang = locale;
initAppearance();

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
