import { createRoot } from "react-dom/client";
import "@fontsource/barlow/latin-400.css";
import "@fontsource/barlow/latin-500.css";
import "@fontsource/barlow/latin-600.css";
import "@fontsource/crimson-text/latin-400.css";
import "@fontsource/crimson-text/latin-600.css";
import "./style.css";
import App from "./App";

createRoot(document.getElementById("root")!).render(<App />);
