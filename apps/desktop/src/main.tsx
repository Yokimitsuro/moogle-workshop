import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./app/App";
import { ScreenGuard } from "./app/ScreenGuard";
import "./styles/index.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ScreenGuard>
      <App />
    </ScreenGuard>
  </StrictMode>,
);
