import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./i18n";
import { detectLanguage } from "./i18n";
import "./index.css";

// Default theme is "system": follow prefers-color-scheme unless the
// user picked an explicit light/dark mode (stored in localStorage).
const storedTheme = (() => {
  try {
    return window.localStorage.getItem("mct-theme");
  } catch {
    return null;
  }
})();
const prefersDark = window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? true;
document.documentElement.lang = detectLanguage();
document.documentElement.classList.toggle(
  "dark",
  storedTheme === "light" ? false : storedTheme === "dark" ? true : prefersDark,
);

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
