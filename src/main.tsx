import { createRoot } from "react-dom/client";
import { isTauri } from "@tauri-apps/api/core";
import { native } from "./ipc";
import { App } from "./App";
import "./style.css";

const root = createRoot(document.getElementById("root")!);
if (isTauri()) root.render(<App api={native} />);
else if (import.meta.env.DEV && import.meta.env.MODE === "fixture")
  import("./fixture").then(({ fixture }) =>
    root.render(<App api={fixture} demo />),
  );
else
  root.render(
    <p>
      Open the Windows desktop app to read local events. For sample data, run
      npm run fixture.
    </p>,
  );
