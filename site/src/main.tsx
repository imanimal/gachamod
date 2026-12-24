import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { drawGrain } from "./grain";
import "./styles.css";

// The page decides where it opens (scroll.ts); the browser doesn't put back the old position.
if ("scrollRestoration" in history) history.scrollRestoration = "manual";
// Until the logo opens, only the logo shows (App takes "opening" off, and "arriving" once everything has come in).
document.documentElement.classList.add("opening", "arriving");
drawGrain().catch(() => {}); // (without it the noise itself shows, as in styles.css)

createRoot(document.getElementById("root")!).render(<StrictMode><App /></StrictMode>);
