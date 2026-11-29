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
import { useS } from "./store";

installGuards();

// (a document's plot in a window of its own: `?plot=<the document's window>`)
const plotOf = new URLSearchParams(location.search).get("plot");
// (a document's linear analysis in a window of its own: `?linear=<the document's window>`)
const linearOf = new URLSearchParams(location.search).get("linear");

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    {/* (Continue without the bottom panel, the dialog and the menu: what was opened last threw, likely) */}
    <Boundary onReset={() => useS.setState({ panel: null, dialog: null, menu: null })}>
      {plotOf ? <PlotWindow parent={plotOf} /> : linearOf ? <LinearWindow parent={linearOf} /> : <App />}
    </Boundary>
  </React.StrictMode>,
);

// documentation screenshots (dev builds only: see src/scenes.ts)
if (import.meta.env.DEV && !plotOf && !linearOf) void import("./scenes").then((m) => m.playScene());
