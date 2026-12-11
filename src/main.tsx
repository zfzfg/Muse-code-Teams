import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./i18n";
import "./index.css";

// Dark mode is the default; the stored setting (or localStorage in
// browser previews) may switch to light after the first load.
const storedTheme = (() => {
  try {
    return window.localStorage.getItem("mct-theme");
  } catch {
    return null;
  }
})();
document.documentElement.classList.toggle("dark", storedTheme !== "light");

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
