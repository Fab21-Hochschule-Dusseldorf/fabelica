import { Component, type ReactNode } from "react";
import { Button } from "./ui/button";

/** A render error shows its message (to copy into a bug report) instead of blanking the window.
 *  Continue renders the children again, after onReset put aside what likely threw (else the same
 *  error comes back at once); the document lives in the store, so nothing is lost. */
export class Boundary extends Component<{ children: ReactNode; onReset?: () => void }, { error: Error | null; copied: string }> {
  state = { error: null as Error | null, copied: "" };
  static getDerivedStateFromError(error: Error) {
    return { error, copied: "" };
  }
  render() {
    const e = this.state.error;
    if (!e) return this.props.children;
    const text = `${e.message}\n\n${e.stack ?? ""}`;
    const copy = () => {
      const no = () => this.setState({ copied: "Not copied: select the text and press ⌘C" });
      if (!navigator.clipboard) return no();
      navigator.clipboard.writeText(text).then(() => this.setState({ copied: "Copied" }), no);
    };
    return (
      <div className="fixed inset-0 z-50 flex items-center justify-center bg-scrim">
        <div className="flex w-[560px] flex-col gap-2 rounded-float border border-menu-border bg-menu-bg p-3 text-xs text-text shadow-dialog">
          <div className="text-sm font-medium text-status-danger">Something went wrong</div>
          <pre className="max-h-[40vh] select-text overflow-auto whitespace-pre-wrap font-mono text-2xs text-text-secondary">{text}</pre>
          <div className="flex items-center justify-end gap-2">
            {this.state.copied && <span className="mr-auto text-text-secondary">{this.state.copied}</span>}
            <Button onClick={copy}>Copy error</Button>
            <Button variant="primary" onClick={() => { this.props.onReset?.(); this.setState({ error: null, copied: "" }); }}>Continue</Button>
          </div>
        </div>
      </div>
    );
  }
}
