import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import "./styles.css";

// The page decides where it opens (the top, or a linked part once); the browser doesn't put back the old position.
if ("scrollRestoration" in history) history.scrollRestoration = "manual";
// Until the logo opens, only the logo shows (App takes this off).
document.documentElement.classList.add("opening");

createRoot(document.getElementById("root")!).render(<StrictMode><App /></StrictMode>);
