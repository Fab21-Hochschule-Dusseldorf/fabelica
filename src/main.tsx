import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource/ibm-plex-sans/400.css";
import "@fontsource/ibm-plex-sans/500.css";
import "@fontsource/ibm-plex-sans/600.css";
import "@fontsource/ibm-plex-mono/400.css";
import "@fontsource/ibm-plex-mono/500.css";
import "uplot/dist/uPlot.min.css";
import "./index.css";
import { App } from "./App";
import { installGuards } from "./commands";
import { Boundary } from "./Boundary";
import { PlotWindow } from "./PlotWindow";
import { LinearWindow } from "./LinearPanel";
import { keepCursorTime, useS } from "./store";
import { View3DWindow } from "./View3DWindow";

installGuards();

// (a document's plot in a window of its own: `?plot=<the document's window>`)
const plotOf = new URLSearchParams(location.search).get("plot");
// (a document's linear analysis in a window of its own: `?linear=<the document's window>`)
const linearOf = new URLSearchParams(location.search).get("linear");
// (a document's 3D view in a window of its own: `?view3d=<the document's window>`)
const view3dOf = new URLSearchParams(location.search).get("view3d");

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    {/* (Continue without the bottom panel, the dialog and the menu: what was opened last threw, likely) */}
    <Boundary onReset={() => useS.setState({ panel: null, dialog: null, menu: null })}>
      {plotOf ? <PlotWindow parent={plotOf} /> : linearOf ? <LinearWindow parent={linearOf} /> : view3dOf ? <View3DWindow parent={view3dOf} /> : <App />}
    </Boundary>
  </React.StrictMode>,
);

// (a document's window: the run's time cursor follows its plot's cursor A)
if (!plotOf && !linearOf && !view3dOf) keepCursorTime();

// documentation screenshots (dev builds only: see src/scenes.ts)
if (import.meta.env.DEV && !plotOf && !linearOf) void import("./scenes").then((m) => m.playScene(!!view3dOf));
