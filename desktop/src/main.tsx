import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { Maintenance } from "./components/Maintenance";
import "./index.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
    <Maintenance />
  </StrictMode>
);
