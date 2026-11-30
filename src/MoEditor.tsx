// The Text view's editor (CodeMirror 6). A Modelica diagram's text: its colors, indentation as it
// is typed, folds (its annotations folded away, each one shown and folded again at its line),
// search and replace, completion (keywords, the libraries' classes, a component's members), what
// a name is on hover, its declaration (F12, ⌘-click: a component's here, a class opened), its
// uses (⇧F12), the parser's errors as it is typed and the model check's errors and warnings
// (problems.tsx, in the background) where they are, F8 to the next one, rumoca's formatter. A
// schematic's netlist: the same, to read.
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { basicSetup } from "codemirror";
import { Annotation, EditorSelection, EditorState, StateEffect, type Extension, type Text } from "@codemirror/state";
import { EditorView, hoverTooltip, keymap } from "@codemirror/view";
import { foldEffect, foldedRanges, foldService, HighlightStyle, indentUnit, StreamLanguage, syntaxHighlighting, syntaxTree, unfoldEffect, type StreamParser } from "@codemirror/language";
import { indentWithTab, isolateHistory, redo, selectAll, undo } from "@codemirror/commands";
import { openSearchPanel } from "@codemirror/search";
import type { Completion, CompletionContext, CompletionResult } from "@codemirror/autocomplete";
import { linter, nextDiagnostic, previousDiagnostic, type Diagnostic } from "@codemirror/lint";
import { tags as t } from "@lezer/highlight";
import { AlignLeft, FoldVertical, ListChecks, LoaderCircle, Search, UnfoldVertical } from "lucide-react";
import { dirOf, openClass, useS } from "./store";
import { check as checkModel, type Problem } from "./problems";
import { moScopeOf } from "./geom";
import { ToolbarButton, ToolbarSeparator } from "./ui/toolbar";
import { cn } from "@/lib/utils";

// ------------------------------------------------------------------------------- the language

const KEYWORDS = new Set("algorithm and annotation assert block break class connect connector constant constrainedby der discrete each else elseif elsewhen encapsulated end enumeration equation expandable extends external false final flow for function if import impure in initial inner input loop model not operator or outer output package parameter partial protected public pure record redeclare replaceable return stream then true type when while within".split(" "));
const CLASS_KW = new Set("model block connector package function record type class operator".split(" "));
const TYPES = ["Real", "Integer", "Boolean", "String"];
const BUILTINS = "abs acos actualStream asin atan atan2 cardinality ceil change cos cosh cross delay der diagonal div edge exp fill floor getInstanceName homotopy identity inStream integer linspace log log10 matrix max min mod ndims noEvent ones outerProduct pre product reinit rem sample scalar semiLinear sign sin sinh size skew smooth spatialDistribution sqrt sum symmetric tan tanh terminal terminate time transpose vector zeros".split(" ");
const BUILTIN = new Set(BUILTINS);
// (after these a statement starts: an `if`, `for`, `when`, `while` there opens a block)
const STATEMENT = new Set(["equation", "algorithm", "public", "protected", "then", "else", "elseif", "elsewhen", "loop", "initial"]);
const OPENS = new Set(["if", "for", "when", "while"]);

interface MoState {
  /** classes and blocks (if, for, when, while) open */
  depth: number;
  /** brackets open */
  paren: number;
  comment: boolean;
  string: boolean;
  /** a statement starts here */
  stmt: boolean;
  /** what the name that comes next is: a class's (after `model`, `end`), a type, a declared one */
  next: "" | "class" | "type" | "decl";
}

function stringRest(stream: Parameters<StreamParser<MoState>["token"]>[0], s: MoState) {
  let escaped = false;
  for (let ch = stream.next(); ch != null; ch = stream.next()) {
    if (ch === '"' && !escaped) return (s.string = false), "string";
    escaped = !escaped && ch === "\\";
  }
  return "string";
}

const modelica: StreamParser<MoState> = {
  name: "modelica",
  startState: () => ({ depth: 0, paren: 0, comment: false, string: false, stmt: true, next: "" }),
  copyState: (s) => ({ ...s }),
  token(stream, s) {
    if (s.comment) {
      if (stream.skipTo("*/")) (stream.pos += 2), (s.comment = false);
      else stream.skipToEnd();
      return "comment";
    }
    if (s.string) return stringRest(stream, s);
    if (stream.eatSpace()) return null;
    if (stream.match("//")) return stream.skipToEnd(), "comment";
    if (stream.match("/*")) {
      s.comment = true;
      if (stream.skipTo("*/")) (stream.pos += 2), (s.comment = false);
      else stream.skipToEnd();
      return "comment";
    }
    if (stream.eat('"')) return (s.string = true), (s.stmt = false), stringRest(stream, s);
    if (stream.match(/^(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?/)) return (s.stmt = false), "number";
    const word = (stream.match(/^[A-Za-z_]\w*|^'(\\.|[^'\\])*'/) as RegExpMatchArray | null)?.[0];
    if (word) {
      const next = s.next;
      s.next = "";
      if (KEYWORDS.has(word)) {
        if (word === "end") return (s.depth = Math.max(0, s.depth - 1)), (s.next = "class"), (s.stmt = false), "keyword";
        if (OPENS.has(word) && s.stmt && next !== "class") s.depth++;
        if (word === "extends" || word === "constrainedby") s.next = "type";
        // (a class, by its name: a short one, `type Voltage = Real(…)`, has no end to wait for)
        const named = CLASS_KW.has(word) && (stream.match(/^\s+([A-Za-z_]\w*|'[^']*')(\s*=)?/, false) as RegExpMatchArray | null);
        if (named && !KEYWORDS.has(named[1])) {
          s.next = "class";
          if (!named[2]) s.depth++;
        }
        s.stmt = STATEMENT.has(word);
        return word === "true" || word === "false" ? "bool" : "keyword";
      }
      stream.match(/^(\.([A-Za-z_]\w*|'[^']*'))*/);
      s.stmt = false;
      if (next === "class") return "className.definition";
      if (next === "decl") return "variableName.definition";
      if (next === "type") return "typeName";
      const path = stream.current();
      if (TYPES.includes(path)) return (s.next = "decl"), "typeName";
      if (stream.match(/^\s*\(/, false)) return BUILTIN.has(path) ? "variableName.standard" : "variableName.function";
      // (a declaration: its type, then the component's name)
      const decl = stream.match(/^\s+(\[[^\]]*\]\s*)?([A-Za-z_]\w*)/, false) as RegExpMatchArray | null;
      if (decl && !KEYWORDS.has(decl[2])) return (s.next = "decl"), "typeName";
      return BUILTIN.has(path) ? "variableName.standard" : "variableName";
    }
    const ch = stream.next()!;
    if ("([{".includes(ch)) return s.paren++, (s.stmt = false), "bracket";
    if (")]}".includes(ch)) return (s.paren = Math.max(0, s.paren - 1)), "bracket";
    if (ch === ";") return (s.stmt = true), (s.next = ""), "punctuation";
    if (ch === ",") return "punctuation";
    s.stmt = false;
    return /[-+*/^=<>:.]/.test(ch) ? "operator" : "invalid";
  },
  indent(s, after, cx) {
    if (s.comment || s.string) return null;
    let d = s.depth + s.paren;
    const a = after.trim();
    if (s.depth > 0 && /^(end|equation|algorithm|initial\s+(equation|algorithm)|public|protected|else|elseif|elsewhen)\b/.test(a)) d--;
    if (/^[)\]}]/.test(a)) d--;
    return Math.max(0, d) * cx.unit;
  },
  languageData: {
    commentTokens: { line: "//", block: { open: "/*", close: "*/" } },
    indentOnInput: /^\s*(end|equation|algorithm|public|protected|else|elseif|elsewhen|[)\]}])$/,
    closeBrackets: { brackets: ["(", "[", "{", '"'] },
  },
};

const moLang = StreamLanguage.define(modelica);

/** A netlist: comments, directives, each line's element by its name. */
const spice: StreamParser<object> = {
  name: "spice",
  startState: () => ({}),
  token(stream) {
    if (stream.sol() && stream.match(/^\s*\*/)) return stream.skipToEnd(), "comment";
    if (stream.eatSpace()) return null;
    if (stream.match(/^(;|\$ )/)) return stream.skipToEnd(), "comment";
    const first = !stream.string.slice(0, stream.pos).trim();
    if (stream.match(/^\.\w+/)) return "keyword";
    if (stream.match(/^[-+]?(\d+\.?\d*|\.\d+)(e[-+]?\d+)?[a-zµ]*/i)) return "number";
    if (stream.match(/^(\{[^}]*\}|"[^"]*")/)) return "string";
    if (stream.match(/^[^\s=(),{}]+/)) return first ? "variableName.definition" : "variableName";
    stream.next();
    return "operator";
  },
  languageData: { commentTokens: { line: "*" } },
};
const spiceLang = StreamLanguage.define(spice);

const highlight = HighlightStyle.define([
  { tag: t.keyword, color: "var(--code-keyword)" },
  { tag: [t.typeName, t.className], color: "var(--code-type)" },
  { tag: t.definition(t.className), color: "var(--code-type)", fontWeight: "600" },
  { tag: t.definition(t.variableName), color: "var(--code-def)" },
  { tag: [t.function(t.variableName), t.standard(t.variableName)], color: "var(--code-fn)" },
  { tag: [t.number, t.bool], color: "var(--code-number)" },
  { tag: t.string, color: "var(--code-string)" },
  { tag: t.comment, color: "var(--code-comment)", fontStyle: "italic" },
  { tag: [t.operator, t.bracket, t.punctuation], color: "var(--code-punct)" },
  { tag: t.invalid, color: "var(--status-danger)" },
]);

const tint = (k: number) => `color-mix(in srgb, var(--selection) ${k}%, transparent)`;
const theme = EditorView.theme({
  "&": { height: "100%", fontSize: "12px", color: "var(--text)", backgroundColor: "transparent" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "var(--font-mono)", lineHeight: "18px" },
  ".cm-content": { caretColor: "var(--text-strong)", padding: "6px 0" },
  ".cm-gutters": { backgroundColor: "var(--surface-panel)", color: "var(--text-tertiary)", borderRight: "1px solid var(--border)" },
  ".cm-activeLine": { backgroundColor: tint(6) },
  ".cm-activeLineGutter": { backgroundColor: tint(12), color: "var(--text-strong)" },
  "&.cm-focused .cm-cursor": { borderLeftColor: "var(--text-strong)" },
  "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection": { backgroundColor: `${tint(28)} !important` },
  ".cm-selectionMatch": { backgroundColor: tint(14) },
  "&.cm-focused .cm-matchingBracket": { backgroundColor: tint(24), outline: "none" },
  ".cm-foldPlaceholder": { backgroundColor: "var(--surface-hover)", border: "1px solid var(--border)", color: "var(--text-secondary)", padding: "0 4px", margin: "0 2px" },
  ".cm-tooltip": { backgroundColor: "var(--menu-bg)", border: "1px solid var(--menu-border)", color: "var(--text)", borderRadius: "3px", boxShadow: "var(--elevation-float)" },
  ".cm-tooltip-autocomplete > ul": { fontFamily: "var(--font-mono)", fontSize: "12px" },
  ".cm-tooltip-autocomplete > ul > li[aria-selected]": { backgroundColor: "var(--menu-highlight)", color: "var(--text-strong)" },
  ".cm-completionDetail": { color: "var(--text-tertiary)", fontStyle: "normal", marginLeft: "1em" },
  ".cm-completionInfo": { maxWidth: "360px", fontSize: "12px", lineHeight: "16px" },
  ".cm-panels": { backgroundColor: "var(--surface-panel)", color: "var(--text)", fontSize: "12px" },
  ".cm-panels.cm-panels-bottom": { borderTop: "1px solid var(--border)" },
  ".cm-panels.cm-panels-top": { borderBottom: "1px solid var(--border)" },
  ".cm-textfield": { backgroundColor: "var(--surface-input)", border: "1px solid var(--border-control)", color: "var(--text)", borderRadius: "2px" },
  ".cm-button": { backgroundImage: "none", backgroundColor: "var(--surface-control)", border: "1px solid var(--border-control)", color: "var(--text)", borderRadius: "2px" },
  ".cm-searchMatch": { backgroundColor: "color-mix(in srgb, var(--status-warning) 22%, transparent)" },
  ".cm-searchMatch.cm-searchMatch-selected": { backgroundColor: "color-mix(in srgb, var(--status-warning) 45%, transparent)" },
  ".cm-panel.cm-panel-lint ul [aria-selected], .cm-panel.cm-panel-lint ul:focus [aria-selected]": { backgroundColor: "var(--menu-highlight)", color: "var(--text-strong)" },
  ".cm-panel.cm-panel-lint ul [aria-selected] .cm-diagnosticText": { color: "var(--text-strong)" },
  ".cm-diagnostic": { fontFamily: "var(--font-mono)", whiteSpace: "pre-wrap" },
  ".cm-diagnosticSource": { color: "var(--text-tertiary)" },
  ".cm-mo-hover": { padding: "4px 8px", maxWidth: "420px", fontSize: "12px", lineHeight: "16px" },
  ".cm-mo-hover b": { fontFamily: "var(--font-mono)", fontWeight: "500", color: "var(--text-strong)" },
  ".cm-mo-hover div + div": { color: "var(--text-secondary)" },
});

// ------------------------------------------------------------------------------- folds

/** Where the bracket opened at `open` of `doc` closes (-1: it does not): any of ( [ { counted
 *  alike, not in strings or comments. */
function closing(doc: string, open: number) {
  let d = 0;
  for (let i = open; i < doc.length; i++) {
    const c = doc[i];
    if (c === '"') {
      for (i++; i < doc.length && doc[i] !== '"'; i++) if (doc[i] === "\\") i++;
    } else if (c === "/" && doc[i + 1] === "/") {
      i = doc.indexOf("\n", i);
      if (i < 0) return -1;
    } else if (c === "/" && doc[i + 1] === "*") {
      i = doc.indexOf("*/", i + 2);
      if (i < 0) return -1;
      i++;
    } else if ("([{".includes(c)) d++;
    else if (")]}".includes(c) && --d === 0) return i;
  }
  return -1;
}

/** Where a line's `annotation(` opens its bracket, not in a string or a comment (-1: none). */
function annotationOpen(line: string) {
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (c === '"') for (i++; i < line.length && line[i] !== '"'; i++) { if (line[i] === "\\") i++; }
    else if (c === "/" && line[i + 1] === "/") return -1;
    else if (c === "/" && line[i + 1] === "*") {
      const e = line.indexOf("*/", i + 2);
      if (e < 0) return -1;
      i = e + 1;
    } else if (line.startsWith("annotation", i) && !/[\w.]/.test(line[i - 1] ?? "")) {
      const m = /^annotation\s*\(/.exec(line.slice(i));
      if (m) return i + m[0].length - 1;
    }
  }
  return -1;
}

/** The first bracket of a line that the line leaves open (-1: none). */
function leftOpen(line: string) {
  const open: number[] = [];
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (c === '"') {
      for (i++; i < line.length && line[i] !== '"'; i++) if (line[i] === "\\") i++;
    } else if (c === "/" && line[i + 1] === "/") break;
    else if ("([{".includes(c)) open.push(i);
    else if (")]}".includes(c)) open.pop();
  }
  return open[0] ?? -1;
}

const CLASS_HEAD = /^\s*(?:(?:encapsulated|partial|expandable|pure|impure|replaceable|redeclare|final|inner|outer|operator)\s+)*(?:model|block|connector|package|function|record|type|class)\s+([A-Za-z_]\w*)\b(?!\s*=)/;
const CLASS_HEADS = new RegExp(CLASS_HEAD.source, "m");
const SECTION = /^\s*(equation|algorithm|initial\s+equation|initial\s+algorithm|public|protected)\s*$/;
const indentOf = (s: string) => s.length - s.trimStart().length;

/** What a line folds: a class to its `end`, a bracket to where it closes, a section (equation …)
 *  its lines indented further. */
const folds = foldService.of((state, lineStart) => {
  const line = state.doc.lineAt(lineStart), doc = state.doc;
  const c = CLASS_HEAD.exec(line.text);
  if (c) {
    const end = new RegExp(`^\\s*end\\s+${c[1]}\\s*;`);
    for (let n = line.number + 1; n <= doc.lines; n++) if (end.test(doc.line(n).text)) return n > line.number + 1 ? { from: line.to, to: doc.line(n - 1).to } : null;
    return null;
  }
  const open = leftOpen(line.text);
  if (open >= 0) {
    const close = closing(state.sliceDoc(line.from), open);
    return close > 0 && line.from + close > line.to ? { from: line.from + open + 1, to: line.from + close } : null;
  }
  // (an annotation within its line: folded there, its arrow in the gutter to show it and fold it again)
  const ann = annotationOpen(line.text);
  if (ann >= 0 && !SECTION.test(line.text) && !inside(proseOf(state.doc), line.from + ann)) {
    const close = closing(line.text, ann);
    if (close > ann + 1) return { from: line.from + ann + 1, to: line.from + close };
  }
  if (SECTION.test(line.text)) {
    let last = line.number;
    for (let n = line.number + 1; n <= doc.lines; n++) {
      const l = doc.line(n).text;
      if (!l.trim()) continue;
      if (indentOf(l) <= indentOf(line.text)) break;
      last = n;
    }
    return last > line.number ? { from: line.to, to: doc.line(last).to } : null;
  }
  return null;
});

/** What is inside each `annotation(…)` of a text. */
function annotations(doc: string) {
  const out: { from: number; to: number }[] = [];
  const re = /\bannotation\s*\(/g, skip = prose(doc);
  for (let m = re.exec(doc); m; m = re.exec(doc)) {
    if (inside(skip, m.index)) continue;
    const open = m.index + m[0].length - 1, close = closing(doc, open);
    if (close > open + 1) out.push({ from: open + 1, to: close });
    if (close > 0) re.lastIndex = close;
  }
  return out;
}

/** The annotations folded away, or all shown again. */
function foldAnnotations(v: EditorView, fold: boolean) {
  const all = annotations(v.state.doc.toString());
  if (fold) return v.dispatch({ effects: all.map((r) => foldEffect.of(r)) });
  const effects: ReturnType<typeof unfoldEffect.of>[] = [];
  foldedRanges(v.state).between(0, v.state.doc.length, (from, to) => void (all.some((r) => r.from === from && r.to === to) && effects.push(unfoldEffect.of({ from, to }))));
  v.dispatch({ effects });
}

// ------------------------------------------------------------------------------- names

/** Classes (full name, description, kind) and a class's components (name, type, description,
 *  prefix), as the backend lists them; a diagram's own components by their declarations. */
type Name = [string, string, string];
type Member = [string, string, string, string];

const DECL = /^[ \t]*(?:(?:public|protected|parameter|constant|input|output|flow|stream|discrete|inner|outer|replaceable|redeclare|final|each)\s+)*([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*)(?:\s*\[[^\]]*\])?\s+([A-Za-z_]\w*)/gm;

/** The components a text declares: name → type as written. */
function declared(doc: string) {
  const out = new Map<string, string>();
  for (const m of doc.matchAll(DECL)) if (!KEYWORDS.has(m[1]) && !KEYWORDS.has(m[2])) out.set(m[2], m[1]);
  return out;
}

/** The names the editor knows: the classes (asked once per editor), members by class (cached). */
function useNames() {
  const path = useS((s) => s.path), libraries = useS((s) => s.libraries);
  const ref = useRef({ names: [] as Name[], byName: new Map<string, Name>(), members: new Map<string, Promise<Member[]>>(), dir: dirOf(path), libraries });
  useEffect(() => {
    const r = ref.current;
    Object.assign(r, { dir: dirOf(path), libraries, members: new Map() });
    let on = true;
    void invoke<Name[]>("mo_names", { dir: r.dir, libraries }).then((n) => on && Object.assign(r, { names: n, byName: new Map(n.map((x) => [x[0], x])) }), () => {});
    return () => void (on = false);
  }, [path, libraries]);
  return ref;
}
type Names = ReturnType<typeof useNames>["current"];

/** A class's members, the class as named inside class `scope` (a library class's copy). */
const membersOf = (n: Names, cls: string, scope = "") => {
  const key = `${scope} ${cls}`;
  if (!n.members.has(key)) n.members.set(key, invoke<Member[]>("mo_members", { name: cls, dir: n.dir, libraries: n.libraries, scope }).catch(() => []));
  return n.members.get(key)!;
};

/** The class of a component path (`tank`, `tank.port`), its last part's member entry if it is
 *  one; none: no component of this text. */
async function typeOf(n: Names, doc: string, path: string): Promise<{ type: string; member?: Member } | null> {
  const [head, ...rest] = path.split(".");
  let type = declared(doc).get(head);
  if (!type) return null;
  let member: Member | undefined, scope = moScopeOf(doc);
  for (const seg of rest) {
    member = (await membersOf(n, type, scope)).find((m) => m[0] === seg);
    scope = "";
    if (!member) return null;
    type = member[1];
  }
  return { type, member };
}

const KIND: Record<string, string> = { package: "namespace", function: "function", type: "type", connector: "interface", record: "class", model: "class", block: "class", class: "class", operator: "class" };

function completer(names: { current: Names }) {
  return async (ctx: CompletionContext): Promise<CompletionResult | null> => {
    const w = ctx.matchBefore(/[A-Za-z_]\w*(\.\w*)*$/);
    if (!w || (w.from === w.to && !ctx.explicit)) return null;
    // (not in a comment or a string)
    if (/comment|string/.test(syntaxTree(ctx.state).resolveInner(ctx.pos, -1).name)) return null;
    const n = names.current, doc = ctx.state.doc.toString(), dot = w.text.lastIndexOf(".");
    if (dot < 0) {
      const top = new Set(n.names.map((x) => x[0].split(".")[0]));
      const options: Completion[] = [
        ...[...KEYWORDS].map((k) => ({ label: k, type: "keyword" })),
        ...TYPES.map((k) => ({ label: k, type: "type" })),
        ...BUILTINS.map((k) => ({ label: k, type: "function" })),
        ...[...declared(doc)].map(([k, ty]) => ({ label: k, type: "variable", detail: ty, boost: 2 })),
        ...[...top].map((k) => ({ label: k, type: "namespace", boost: 1 })),
        // (a class by its own name: written with its full one)
        ...n.names.filter((x) => x[0].includes(".") && x[2] !== "package").map(([q, d, k]) => ({ label: q.slice(q.lastIndexOf(".") + 1), detail: q, info: d || undefined, type: KIND[k] ?? "class", apply: q, boost: -1 })),
      ];
      return { from: w.from, options, validFor: /^\w*$/ };
    }
    const head = w.text.slice(0, dot), from = w.from + dot + 1;
    const of = await typeOf(n, doc, head);
    if (of) {
      const members = await membersOf(n, of.type, of.member ? "" : moScopeOf(doc));
      return { from, validFor: /^\w*$/, options: members.map(([m, ty, d, p]) => ({ label: m, type: p === "parameter" || p === "constant" ? "constant" : "property", detail: [p, ty.slice(ty.lastIndexOf(".") + 1)].filter(Boolean).join(" "), info: d || undefined })) };
    }
    const seen = new Map<string, Completion>();
    for (const [q, d, k] of n.names) {
      if (!q.startsWith(head + ".")) continue;
      const rest = q.slice(head.length + 1);
      if (!rest.includes(".")) seen.set(rest, { label: rest, type: KIND[k] ?? "class", detail: k, info: d || undefined });
    }
    return seen.size ? { from, options: [...seen.values()], validFor: /^\w*$/ } : null;
  };
}

/** The dotted name at `pos` of a document, up to the part `pos` is in. */
function nameAt(doc: Text, pos: number) {
  const line = doc.lineAt(pos), at = pos - line.from;
  for (const m of line.text.matchAll(/[A-Za-z_]\w*(\.[A-Za-z_]\w*)*/g)) {
    if (m.index! > at || m.index! + m[0].length < at) continue;
    const end = m[0].indexOf(".", at - m.index!);
    const text = end < 0 ? m[0] : m[0].slice(0, end);
    return { from: line.from + m.index!, to: line.from + m.index! + text.length, text };
  }
  return null;
}

/** What a name is: a class (its kind, description), a component (its class), a member. */
async function describe(n: Names, doc: string, name: string): Promise<{ title: string; text: string; cls?: string } | null> {
  const c = n.byName.get(name);
  if (c) return { title: `${c[2]} ${c[0]}`, text: c[1], cls: c[0] };
  if (KEYWORDS.has(name)) return null;
  const of = await typeOf(n, doc, name);
  if (!of) return null;
  const cls = n.byName.get(of.type);
  if (of.member) return { title: `${of.member[3] ? of.member[3] + " " : ""}${of.member[1]} ${name}`, text: of.member[2], cls: cls?.[0] };
  return { title: `${of.type} ${name}`, text: cls?.[1] ?? "", cls: cls?.[0] ?? of.type };
}

const hover = (names: { current: Names }) =>
  hoverTooltip(async (view, pos) => {
    const at = nameAt(view.state.doc, pos);
    const d = at && (await describe(names.current, view.state.doc.toString(), at.text));
    if (!at || !d) return null;
    return {
      pos: at.from, end: at.to, above: true,
      create: () => {
        const dom = document.createElement("div"), head = document.createElement("div"), b = document.createElement("b");
        dom.className = "cm-mo-hover";
        b.textContent = d.title;
        head.append(b);
        dom.append(head);
        if (d.text) dom.append(Object.assign(document.createElement("div"), { textContent: d.text }));
        if (d.cls) dom.append(Object.assign(document.createElement("div"), { textContent: "F12 or ⌘-click: go to its declaration" }));
        return { dom };
      },
    };
  });

// ------------------------------------------------------------------------------- problems

/** A problem as a diagnostic: its severity, rumoca's code, its notes; one of no place in the
 *  text at the model's name. */
function diagnostic(doc: Text, p: Omit<Problem, "source">): Diagnostic {
  const len = doc.length, said = { severity: p.severity, source: p.code ?? undefined, message: [p.message, ...p.notes].join("\n") };
  if (p.from != null) return { from: Math.min(p.from, len), to: Math.min(Math.max(p.to ?? p.from, p.from), len), ...said };
  const m = CLASS_HEADS.exec(doc.toString());
  const from = m ? m.index + m[0].length - m[1].length : 0;
  return { from, to: m ? from + m[1].length : Math.min(len, doc.line(1).to), ...said };
}

/** A component's declaration in a text: its name there. */
function declarationOf(doc: string, name: string) {
  const skip = prose(doc);
  for (const m of doc.matchAll(DECL)) {
    const at = m.index! + m[0].length - name.length;
    if (m[2] !== name || KEYWORDS.has(m[1]) || inside(skip, at)) continue;
    return { from: at, to: at + name.length };
  }
  return null;
}

/** Where the name at the cursor is declared: a component of this text, at its declaration; a
 *  class, or a member's (the class of what it is a member of), opened. */
function goToDeclaration(v: EditorView, names: Names, pos = v.state.selection.main.head) {
  const at = nameAt(v.state.doc, pos);
  if (!at || KEYWORDS.has(at.text)) return false;
  const doc = v.state.doc.toString(), dot = at.text.lastIndexOf(".");
  const here = dot < 0 && declarationOf(doc, at.text);
  if (here) return v.dispatch({ selection: { anchor: here.from, head: here.to }, scrollIntoView: true }), true;
  if (names.byName.has(at.text)) return void openClass(at.text), true;
  if (dot < 0) return false;
  const owner = at.text.slice(0, dot);
  // (neither a class nor a component of this text: not taken, ⌘-click adds a cursor)
  if (!names.byName.has(owner) && !declared(doc).has(owner.split(".")[0])) return false;
  void (names.byName.has(owner) ? Promise.resolve(owner) : typeOf(names, doc, owner).then((t) => t?.type)).then((cls) => cls && openClass(cls));
  return true;
}

/** A document's strings and comments, kept per document (the fold service asks line by line). */
const proses = new WeakMap<object, [number, number][]>();
const proseOf = (doc: { toString(): string }) => proses.get(doc) ?? proses.set(doc, prose(doc.toString())).get(doc)!;

/** Whether `at` is in one of `prose`'s places. */
const inside = (places: [number, number][], at: number) => places.some(([a, b]) => at >= a && at < b);

/** The places of a text in strings and comments, [from, to) each. */
function prose(doc: string) {
  const out: [number, number][] = [];
  for (let i = 0; i < doc.length; i++) {
    const c = doc[i], from = i;
    if (c === '"') {
      for (i++; i < doc.length && doc[i] !== '"'; i++) if (doc[i] === "\\") i++;
      out.push([from, i + 1]);
    } else if (c === "/" && doc[i + 1] === "/") {
      i = doc.indexOf("\n", i);
      if (i < 0) i = doc.length;
      out.push([from, i]);
    } else if (c === "/" && doc[i + 1] === "*") {
      i = doc.indexOf("*/", i + 2);
      i = i < 0 ? doc.length : i + 1;
      out.push([from, i + 1]);
    }
  }
  return out;
}

/** Every use of the name at the cursor (its last part), selected: not in strings and comments,
 *  nor another's member (`a.t` for `t`) unless the name is a member itself. */
function selectUses(v: EditorView) {
  const at = nameAt(v.state.doc, v.state.selection.main.head);
  if (!at) return false;
  const word = at.text.slice(at.text.lastIndexOf(".") + 1), doc = v.state.doc.toString(), skip = prose(doc);
  // (a member by its whole name, `tank.level`, not `pump.level`; its last part selected)
  const whole = at.text.replace(/\./g, "\\."), lead = at.text.length - word.length;
  const ranges = [...doc.matchAll(new RegExp(`(?<![\\w'.])${whole}(?![\\w'])`, "g"))]
    .filter((m) => !inside(skip, m.index!))
    .map((m) => EditorSelection.range(m.index! + lead, m.index! + lead + word.length));
  if (!ranges.length) return false;
  const main = Math.max(0, ranges.findIndex((r) => r.from <= v.state.selection.main.head && v.state.selection.main.head <= r.to));
  v.dispatch({ selection: EditorSelection.create(ranges, main), scrollIntoView: true });
  return true;
}

// ------------------------------------------------------------------------------- the editor

/** A change the store made (its text set from elsewhere): not written back to it. */
const fromStore = Annotation.define<boolean>();
/** A check done: its problems underlined anew (a linter runs again on its document's changes only). */
const checkedAnew = StateEffect.define<null>();

/** `text` replacing a view's document, as a change of what differs (the cursor and folds stay
 *  where the text around them did), an undo step of its own. */
function replace(v: EditorView, text: string, annotations: Annotation<unknown>[] = []) {
  const was = v.state.doc.toString();
  if (was === text) return;
  let a = 0, b = 0;
  while (a < was.length && a < text.length && was[a] === text[a]) a++;
  while (b < was.length - a && b < text.length - a && was[was.length - 1 - b] === text[text.length - 1 - b]) b++;
  v.dispatch({ changes: { from: a, to: was.length - b, insert: text.slice(a, text.length - b) }, annotations: [isolateHistory.of("full"), ...annotations] });
}

/** The editor in view: the menu bar's Undo, Redo, Select All, Find are its own. */
let active: EditorView | null = null;
export function editorCommand(id: string) {
  const v = active;
  const run: Record<string, (v: EditorView) => boolean> = { undo, redo, "select-all": selectAll, find: openSearchPanel };
  if (!v || !run[id]) return false;
  run[id](v);
  v.focus();
  return true;
}

/** The editor in view (the scenes drive it). */
export const activeEditor = () => active;

const ANNOTATIONS = "fabelica.editor.annotations";
const pref = () => { try { return localStorage.getItem(ANNOTATIONS) !== "shown"; } catch { return true; } };

/** A note of the editor's own (the formatter's), until the next edit. */
type Note = string | null;

/** A Modelica diagram's text, edited (the store's `text`: the diagram it becomes on leaving the
 *  view, a save, a run). */
export function MoEditor() {
  const host = useRef<HTMLDivElement>(null), view = useRef<EditorView | null>(null);
  const names = useNames();
  const [note, setNote] = useState<Note>(null);
  const [cursor, setCursor] = useState<[number, number]>([1, 1]);
  const [folded, setFolded] = useState(pref);
  const chk = useS((s) => s.check), text = useS((s) => s.text), problems = useS((s) => s.problems.check);

  const format = async () => {
    const v = view.current;
    if (!v) return;
    const text = v.state.doc.toString();
    const out = await invoke<string>("mo_format", { text }).catch((e) => (setNote(`Not formatted: ${e}`), null));
    if (out == null || view.current !== v || v.state.doc.toString() !== text) return;
    replace(v, out);
    if (folded) foldAnnotations(v, true);
    setNote(out === text ? "Formatted: nothing to change" : "Formatted (⌘Z: as it was)");
  };
  const toggleAnnotations = () => {
    const v = view.current, next = !folded;
    if (v) foldAnnotations(v, next);
    setFolded(next);
    try { localStorage.setItem(ANNOTATIONS, next ? "folded" : "shown"); } catch { /* (a private window: not kept) */ }
  };
  const actions = useRef({ format });
  actions.current = { format };

  useEffect(() => {
    // (the parser's errors as it is typed; the check's, while the text is the one it checked)
    const lint = linter(async (v) => {
      const text = v.state.doc.toString();
      const found = await invoke<Omit<Problem, "source">[]>("mo_check", { text }).catch(() => []);
      const s = useS.getState(), checked = found.length || s.check.text !== text ? [] : s.problems.check;
      return [...found, ...checked].map((p) => diagnostic(v.state.doc, p));
    }, { delay: 350, needsRefresh: (u) => u.transactions.some((tr) => tr.effects.some((e) => e.is(checkedAnew))) });
    const extensions: Extension[] = [
      basicSetup,
      keymap.of([
        { key: "F8", run: nextDiagnostic },
        { key: "Shift-F8", run: previousDiagnostic },
        { key: "F12", run: (v) => goToDeclaration(v, names.current) },
        { key: "Shift-F12", run: selectUses },
        { key: "Shift-Alt-f", run: () => (void actions.current.format(), true) },
        indentWithTab,
      ]),
      moLang,
      indentUnit.of("  "),
      syntaxHighlighting(highlight),
      theme,
      folds,
      lint,
      moLang.data.of({ autocomplete: completer(names) }),
      hover(names),
      EditorView.domEventHandlers({
        mousedown(e, v) {
          if (!(e.metaKey || e.ctrlKey) || e.button !== 0) return false;
          // (a name: to its declaration; else ⌘-click adds a cursor)
          const pos = v.posAtCoords({ x: e.clientX, y: e.clientY });
          if (pos == null || !goToDeclaration(v, names.current, pos)) return false;
          e.preventDefault();
          return true;
        },
      }),
      EditorView.updateListener.of((u) => {
        if (u.docChanged && !u.transactions.some((tr) => tr.annotation(fromStore))) {
          useS.setState({ text: u.state.doc.toString(), dirty: true });
          setNote(null);
        }
        if (u.selectionSet || u.docChanged) {
          const head = u.state.selection.main.head, line = u.state.doc.lineAt(head);
          setCursor([line.number, head - line.from + 1]);
        }
      }),
    ];
    const v = new EditorView({ parent: host.current!, state: EditorState.create({ doc: useS.getState().text ?? "", extensions }) });
    view.current = active = v;
    if (pref()) foldAnnotations(v, true);
    v.focus();
    const off = useS.subscribe((s, was) => {
      // (the text set from elsewhere: a save naming the model anew, a scene)
      if (s.text !== was.text && s.text != null && s.text !== v.state.doc.toString()) replace(v, s.text, [fromStore.of(true)]);
      // (a check done: its problems underlined)
      if (s.problems.check !== was.problems.check) v.dispatch({ effects: checkedAnew.of(null) });
      // (a problem gone to: its place shown, once)
      if (s.reveal && s.reveal !== was.reveal) {
        const len = v.state.doc.length;
        v.dispatch({ selection: { anchor: Math.min(s.reveal.from, len), head: Math.min(s.reveal.to, len) }, scrollIntoView: true });
        v.focus();
        useS.setState({ reveal: null });
      }
    });
    // (a problem gone to from the diagram: the text opened for it)
    const r = useS.getState().reveal;
    if (r) v.dispatch({ selection: { anchor: Math.min(r.from, v.state.doc.length), head: Math.min(r.to, v.state.doc.length) }, scrollIntoView: true }), useS.setState({ reveal: null });
    return () => {
      off();
      v.destroy();
      if (active === v) active = null;
      view.current = null;
    };
  }, [names]);

  const current = chk.text != null && chk.text === text;
  const errors = problems.filter((p) => p.severity === "error").length, warnings = problems.length - errors;
  const counted = [errors && `${errors} error${errors > 1 ? "s" : ""}`, warnings && `${warnings} warning${warnings > 1 ? "s" : ""}`].filter(Boolean).join(", ");
  const tone = note || !current ? "text-text-tertiary" : errors ? "text-status-danger" : warnings ? "text-status-warning" : chk.quick ? "text-text-tertiary" : "text-status-success";
  const said =
    note ? note
    : current && errors ? `✗ ${counted} · ${problems.find((p) => p.severity === "error")?.message ?? ""} (F8: the next)`
    : current && chk.quick ? `No errors so far${chk.busy ? " · checking the model …" : " · the full check follows"}`
    : current && chk.k === "ok" ? `✓ ${chk.summary}${counted ? ` · ${counted} (F8: the next)` : ""}`
    : chk.busy ? "Checking the model …"
    : chk.at ? "Edited since the check · checked again in a moment"
    : "Modelica text of this diagram · it becomes the diagram when you switch back, save or run";
  return (
    <div className="flex h-full flex-col">
      <div role="toolbar" aria-label="Text" className="flex h-9 shrink-0 items-center gap-0.5 border-b border-border bg-surface-panel px-1.5 text-text-secondary">
        <ToolbarButton label="Check model now" icon={chk.busy ? <LoaderCircle className="animate-spin" /> : <ListChecks />} disabled={chk.busy} onClick={() => void checkModel(true)}
          className={cn(current && !chk.quick && chk.k === "ok" && !warnings && "text-status-success", current && errors > 0 && "text-status-danger")}>Check</ToolbarButton>
        <ToolbarSeparator />
        <ToolbarButton label="Format" hotkey="⇧⌥F" icon={<AlignLeft />} onClick={() => void format()} />
        <ToolbarButton label={folded ? "Show annotations" : "Fold annotations"} icon={folded ? <UnfoldVertical /> : <FoldVertical />} pressable active={folded} onClick={toggleAnnotations} />
        <ToolbarButton label="Find and replace" hotkey="⌘F" icon={<Search />} onClick={() => view.current && openSearchPanel(view.current)} />
      </div>
      <div ref={host} className="min-h-0 flex-1" />
      <div className="flex shrink-0 items-center gap-3 border-t border-border px-3 py-1 font-mono text-2xs">
        <button type="button" role="status" aria-label="Check" onClick={() => useS.setState({ panel: "problems" })} className={cn("min-w-0 flex-1 truncate text-left", tone)} title={said}>{said}</button>
        <span className="shrink-0 text-text-tertiary">Ln {cursor[0]}, Col {cursor[1]}</span>
      </div>
    </div>
  );
}

/** A schematic's netlist, to read (searched, folded, copied). */
export function NetlistView({ text }: { text: string }) {
  const host = useRef<HTMLDivElement>(null), view = useRef<EditorView | null>(null);
  useEffect(() => {
    const v = new EditorView({ parent: host.current!, state: EditorState.create({ doc: "", extensions: [basicSetup, EditorState.readOnly.of(true), spiceLang, syntaxHighlighting(highlight), theme] }) });
    view.current = active = v;
    return () => {
      v.destroy();
      if (active === v) active = null;
    };
  }, []);
  useEffect(() => void (view.current && replace(view.current, text)), [text]);
  return <div ref={host} aria-label="Netlist" className="h-full" />;
}
