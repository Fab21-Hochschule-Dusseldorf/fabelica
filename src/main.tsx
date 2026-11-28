import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource/ibm-plex-sans/400.css";
import "@fontsource/ibm-plex-sans/500.css";
import "@fontsource/ibm-plex-sans/600.css";
import "@fontsource/ibm-plex-mono/400.css";
import "@fontsource/ibm-plex-mono/500.css";
import "uplot/dist/uPlot.min.css";
import "./index.css";
import { App, installGuards } from "./App";
import { Boundary } from "./Boundary";
import { PlotWindow } from "./PlotWindow";
import { LinearWindow } from "./LinearPanel";

installGuards();

// (a document's plot in a window of its own: `?plot=<the document's window>`)
const plotOf = new URLSearchParams(location.search).get("plot");
// (a document's linear analysis in a window of its own: `?linear=<the document's window>`)
const linearOf = new URLSearchParams(location.search).get("linear");

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <Boundary>
      {plotOf ? <PlotWindow parent={plotOf} /> : linearOf ? <LinearWindow parent={linearOf} /> : <App />}
    </Boundary>
  </React.StrictMode>,
);

// documentation screenshots (dev builds only: see src/scenes.ts)
if (import.meta.env.DEV && !plotOf && !linearOf) void import("./scenes").then((m) => m.playScene());
