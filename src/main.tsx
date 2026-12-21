import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import "./styles/fonts.css";
import "./styles/global.css";
import "./styles/forms.css";

const ROOT_ELEMENT_ID = "root";

const container = document.getElementById(ROOT_ELEMENT_ID);
if (container === null) {
  throw new Error(`Élément #${ROOT_ELEMENT_ID} introuvable dans index.html`);
}

createRoot(container).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
