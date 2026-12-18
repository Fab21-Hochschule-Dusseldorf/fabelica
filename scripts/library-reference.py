# The reference page of the Fabelica library, docs/reference/library.md, from the library itself,
# src-tauri/modelica/Fabelica/package.mo (which scripts/library.py writes in a regular format: one
# declaration a line, two spaces an indentation level), and from the examples that use each part
# (examples/*.mo, in the order of examples/index.json, linked to their entries in docs/examples/).
# Stdlib only; the same input gives the same page.
#
#   python3 scripts/library-reference.py [package.mo] [library.md]
import json, pathlib, re, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "src-tauri/modelica/Fabelica/package.mo"
OUT = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else ROOT / "docs/reference/library.md"

SKIP = {"Internal", "Previews"}  # (what the components are made of; the library's experiments)
GROUPS = {}  # (packages of packages, as the text has them, with their descriptions: their packages are listed as `Automation.Drives`)
KIND = {
    "FluidPort_a": "fluid port (a)", "FluidPort_b": "fluid port (b)",
    "HeatPort_a": "heat port (a)", "HeatPort_b": "heat port (b)",
    "RealInput": "Real input", "RealOutput": "Real output",
    "BooleanInput": "Boolean input", "BooleanOutput": "Boolean output", "IntegerOutput": "Integer output",
    "MeasureOut": "measuring point (out)", "MeasureIn": "measuring point (in)",
    "Frame_a": "MultiBody frame (a)", "Frame_b": "MultiBody frame (b)",
}


def anchor(full):
    """A class's own anchor, by its full name (the heading's, by its short name, may be another's too):
    the app's Properties link there (`fabelica-process-vessels-storagetank`)."""
    return '<a id="%s"></a>' % full.lower().replace(".", "-")

def top(s, ch):
    """Indices of `ch` in `s` outside strings and brackets (`"`: where a string starts outside brackets)."""
    depth, q, out = 0, False, []
    for i, c in enumerate(s):
        if q:
            q = c != '"' or s[i - 1] == "\\"
        elif c == '"':
            q = True
            if ch == '"' and depth == 0:
                out.append(i)
        else:
            if depth == 0 and s.startswith(ch, i):
                out.append(i)
            depth += (c in "([{") - (c in ")]}")
    return out


def decl(line):
    """A declaration `prefixes Type name[dims](mods) = default "description" annotation(...);`."""
    s = line.strip().rstrip(";")
    a = [i for i in top(s, "annotation(") if i == 0 or s[i - 1] == " "]
    placed = bool(a) and "Placement(" in s[a[0]:]
    s = s[:a[0]].rstrip() if a else s
    desc = ""
    m = re.search(r'"((?:[^"\\]|\\.)*)"$', s)
    if m and m.start() in top(s, '"'):  # (a string at its end, outside brackets)
        desc, s = m.group(1), s[:m.start()].rstrip()
    # (a conditional one, `BooleanInput Reverse if UseReverse`: there where its condition holds; an `if`
    # with a `then` after it is a binding's if-expression, `Height = if … then … else …`, kept)
    cond = [i for i in top(s, " if ") if " then " not in s[i:]]
    s = s[:cond[-1]].rstrip() if cond else s
    eq = top(s, "=")
    left, default = (s[:eq[0]].strip(), s[eq[0] + 1:].strip()) if eq else (s, "")
    words = left.split(" ")
    prefixes = []
    while words[0] in ("parameter", "final", "replaceable", "discrete", "constant", "input", "output", "package"):
        prefixes.append(words.pop(0))
    typ, name = words[0], " ".join(words[1:])
    mods = ""
    p = top(name, "(")
    if p:
        name, mods = name[:p[0]], name[p[0] + 1:-1]
    mod = {}
    for part in (mods[i + 1:j] for i, j in zip([-1] + top(mods, ","), top(mods, ",") + [len(mods)])):
        k, _, v = part.strip().removeprefix("each ").partition("=")
        mod[k.strip()] = v.strip().strip('"')
    if "package" in prefixes:  # replaceable package Medium = X constrainedby Y
        typ, name, default = "package", typ, default.split(" constrainedby ")[0]
    return dict(prefixes=prefixes, type=typ, name=name.replace(" ", ""), default=default, unit=mod.get("unit", ""),
                start=mod.get("start", ""), desc=desc.replace("%%", "%"), placed=placed)


def is_group(lines, k):
    """Whether the package at line k is a group: its first member a package that holds models."""
    inner = next(((i, l) for i, l in enumerate(lines[k + 1:], k + 1) if l.strip()), None)
    if not inner or not (m := re.match(r"^    package (\w+) ", inner[1])):
        return False
    end = next((i for i in range(inner[0], len(lines)) if lines[i] == "    end %s;" % m.group(1)), len(lines))
    return any(re.match(r"^      (model|block) ", l) for l in lines[inner[0]:end])


def parse(text):
    """Packages in file order: (name, description, classes); a class: (kind, name, description, header, body lines)."""
    packages, pkg, cls, group = [], None, None, ""
    lines = text.splitlines()
    for k, line in enumerate(lines):
        # (a group, a package whose first member is a package of parts (not a medium package, of
        # functions): its packages are read as the others are, one level up, under its name)
        if (m := re.match(r'^  package (\w+) "(.*)"$', line)) and is_group(lines, k):
            group, GROUPS[m.group(1)] = m.group(1) + ".", m.group(2)
            continue
        if group:
            if line == "  end %s;" % group[:-1]:
                group = ""
                continue
            line = line[2:]
        if m := re.match(r'^  package (\w+) "(.*)"$', line):
            pkg = (group + m.group(1), m.group(2), [])
            packages.append(pkg)
        elif m := re.match(r'^    (?:partial )?(model|block|connector|type|package|function|record) (\w+)(.*)$', line):
            cls = [m.group(1), m.group(2), "", line.strip(), []]
            if d := re.match(r'^ "((?:[^"\\]|\\.)*)"', m.group(3)):
                cls[2] = d.group(1)
            elif d := re.search(r'"((?:[^"\\]|\\.)*)"(?: annotation\(.*\))?;$', m.group(3)):  # (short classes)
                cls[2] = d.group(1)
            pkg[2].append(cls)
        elif cls and (line.startswith("      ") or re.match(r"^    (protected|equation|initial equation|algorithm)$", line)):
            cls[4].append(line)
        elif re.match(r"^    end \w+;$", line):
            cls = None
    return packages


def public(body):
    """A class's public declarations: its lines up to `protected`, `equation`, `algorithm` or its annotation."""
    out = []
    for line in body:
        if re.match(r"^    (protected|equation|initial equation|algorithm)$|^      annotation\(", line):
            break
        if re.match(r"^      \S", line) and not re.match(r"^      (extends|import|inner|outer) |^      //", line):
            assert line.rstrip().endswith(";"), "one declaration a line: " + line
            out.append(decl(line))
    return out


def md(s):
    """Plain text in a table cell."""
    return s.replace("\\", "\\\\").replace("*", "\\*").replace("<", "&lt;").replace("|", "\\|")


def sentence(s):
    return md(s) + ("" if s.endswith((".", "!", "?")) else ".")


def code(s):
    return "`%s`" % s if s else ""


def table(head, rows):
    return ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)] + ["| " + " | ".join(r) + " |" for r in rows] + [""]


def enum(header):
    """`type T = enumeration(a "A", b "B") "…";` → its literals as text."""
    lits = re.match(r"type \w+ = enumeration\((.*?)\) \"", header).group(1)
    out = []
    for m in re.finditer(r'(\w+)(?: "([^"]*)")?', lits):
        out.append(code(m.group(1)) + (" (%s)" % md(m.group(2)) if m.group(2) and m.group(2) != m.group(1) else ""))
    return ", ".join(out)


def previews(packages):
    """Fabelica.Previews.<Class> → its description and the classes of that name it holds; only those drawn
    (__fabelica(preview(...)))."""
    out = {}
    for name, _, classes in packages:
        if name == "Previews":
            for _, c, desc, _, body in classes:
                if "__fabelica(preview(" in "\n".join(body):
                    # (with the classes of its name it holds a part of, `Pumps.Compressor`: as the app,
                    # it shows one of them, or any of that name where it holds none)
                    out[c] = (desc, set(re.findall(r"^\s*(?:Fabelica\.)?((?:\w+\.)+%s)\s+\w+" % c, "\n".join(body), re.M)))
    return out


def examples():
    """The examples, (title, text, link to its entry in the manual), in the manual's order."""
    index = json.loads((ROOT / "examples/index.json").read_text(encoding="utf-8"))
    return [(e["title"], (ROOT / "examples" / (e["name"] + ".mo")).read_text(encoding="utf-8"), "../examples/%s#%s" % (t["page"], e["name"].lower()))
            for t in index for e in t["examples"]]


def used(full, ex, most=6):
    """`See example …` for the examples that use class `full` (by its full name), the first `most` of
    them by name; or nothing."""
    links = ["[%s](%s)" % (i, link) for i, text, link in ex if re.search(re.escape(full) + r"(?![\w.])", text)]
    if len(links) > most + 2:  # (a list two longer: as it is)
        links = links[:most] + ["%d more of the [examples](../examples/index.md)" % (len(links) - most)]
    return [("See example " if len(links) == 1 else "See the examples ") + ", ".join(links) + ".", ""] if links else []


def model(kind, name, desc, body, pkg, prev, ex):
    out = [anchor("Fabelica.%s.%s" % (pkg, name)), "", "### %s" % name, "", "`Fabelica.%s.%s`: %s" % (pkg, name, sentence(desc)), ""] + used("Fabelica.%s.%s" % (pkg, name), ex)
    if name in prev and (not prev[name][1] or "%s.%s" % (pkg, name) in prev[name][1]):
        out += ["Preview (`Fabelica.Previews.%s`): %s" % (name, sentence(prev[name][0])), ""]
    ds = public(body)
    conns = [d for d in ds if d["placed"]]
    params = [d for d in ds if "parameter" in d["prefixes"] or d["type"] == "package"]
    vars_ = [d for d in ds if d not in conns and d not in params]
    if conns:
        opened = lambda d: d["start"] if d["type"].endswith("Input") else ""  # (an open input's value; an output's start is none)
        starts = any(opened(d) for d in conns)
        head = ["Connector", "Kind", "Unit"] + (["Open: value"] if starts else []) + ["Description"]
        rows = [[code(d["name"]), KIND.get(d["type"].rsplit(".", 1)[-1], code(d["type"])), d["unit"]]
                + ([code(opened(d))] if starts else []) + [md(d["desc"])] for d in conns]
        out += ["**Connectors**", ""] + table(head, rows)
    if params:
        rows = [[code(d["name"]), ("final " if "final" in d["prefixes"] else "") + ("replaceable package" if d["type"] == "package" else d["type"]),
                 code(d["default"]), d["unit"], md(d["desc"])] for d in params]
        out += ["**Parameters**", ""] + table(["Parameter", "Type", "Default", "Unit", "Description"], rows)
    if vars_:
        rows = [[code(d["name"]), d["type"], d["unit"], md(d["desc"])] for d in vars_]
        out += ["**Variables**", ""] + table(["Variable", "Type", "Unit", "Description"], rows)
    return out


def page(packages):
    lib = re.match(r'package Fabelica "(.*)"', SRC.read_text(encoding="utf-8")).group(1)
    prev = previews(packages)
    ex = examples()
    out = [
        "# The Fabelica library", "",
        "<!-- Generated by scripts/library-reference.py from src-tauri/modelica/Fabelica/package.mo: do not edit. -->", "",
        '!!! note "Generated"',
        "    This page is generated from the library itself. After a change to `scripts/library.py`, write the library and this page again:",
        "",
        "    ```sh",
        "    python3 scripts/library.py src-tauri/modelica/Fabelica/package.mo",
        "    python3 scripts/library-reference.py",
        "    ```", "",
        sentence(lib), "",
        "Units are plant units (bar, °C, %, m³/h, mm, kW), as each parameter and connector says; inside, every part works in SI. "
        "A connector's *Open: value* is what an input takes while nothing is connected to it and no value is set in its properties; "
        "without one it is 0 or false. Every fluid part has a `replaceable package Medium`: the net's `NetMedium` sets it. "
        "*Variables* are what a part computes besides its connectors, to plot or to read in Real time. "
        "A *preview* is the short experiment the Component Library draws for the class; a class with signal connectors alone and no preview of its own shows a step response instead.", "",
    ]
    out += ["| Package | Contents |", "|---|---|"]
    for name, desc, classes in packages:
        if name not in SKIP:
            names = [c[1] for c in classes if c[0] in ("model", "block", "connector", "package") and c[1] not in SKIP]
            out.append("| [%s](#%s) | %s |" % (name, name.lower().replace(".", ""), ", ".join(names)))
    out.append("")
    for name, desc, classes in packages:
        if name in SKIP:
            continue
        out += ["## %s" % name, "", sentence(desc), ""]
        if "." in name:
            out += ["In the group `Fabelica.%s`: %s" % (name.split(".")[0], sentence(GROUPS[name.split(".")[0]])), ""]
        if name == "Interfaces":
            rows = [[code(c[1]), md(c[2])] for c in classes if c[0] == "connector"]
            # (each one's anchor, the Properties link of a connector placed in a diagram: at its table)
            out += ["".join(anchor("Fabelica.Interfaces." + c[1]) for c in classes if c[0] == "connector"), ""]
            out += table(["Connector", "Description"], rows)
            meas = next(c for c in classes if c[1] == "MeasureOut")
            out += ["The fields of `MeasureOut` (outputs) and `MeasureIn` (the same, inputs):", ""]
            out += table(["Field", "Unit", "Description"], [[code(d["name"]), d["unit"], md(d["desc"])] for d in public(meas[4])])
            continue
        if name == "Media":
            for kind, c, desc, _, body in classes:
                consts = [decl(l) for l in body if l.startswith("      constant ")]
                out += [anchor("Fabelica.Media." + c), "", "### %s" % c, "", "`Fabelica.Media.%s` (a medium package): %s" % (c, sentence(desc)), ""] + used("Fabelica.Media." + c, ex)
                out += table(["Constant", "Value", "Unit", "Description"], [[code(d["name"]), code(d["default"]), d["unit"], md(d["desc"])] for d in consts])
            continue
        types = [c for c in classes if c[0] == "type"]
        if types:
            out += table(["Type", "Values", "Description"], [[code(c[1]), enum(c[3]), md(c[2])] for c in types])
        for kind, c, desc, _, body in classes:
            if kind in ("model", "block"):
                out += model(kind, c, desc, body, name, prev, ex)
            # (a package of ready-made parts within, Handling's Fab21: each a class of the library with values
            # set, `extends Fabelica.Handling.Gripper(...)`; its table, an anchor for each)
            elif kind == "package" and (subs := [(m.group(1), m.group(2), e.group(1)) for k, l in enumerate(body[:-1])
                                                 if (m := re.match(r'^      model (\w+) "((?:[^"\\]|\\.)*)"$', l)) and (e := re.match(r"^        extends Fabelica\.([\w.]+)\(", body[k + 1]))]):
                full = "Fabelica.%s.%s" % (name, c)
                out += [anchor(full), "", "### %s" % c, "", "`%s`: %s" % (full, sentence(desc)), ""] + used(full, ex)
                rows = [[anchor("%s.%s" % (full, n)) + code(n), "[%s](#%s)" % (b.rsplit(".", 1)[-1], ("fabelica." + b).lower().replace(".", "-")), md(d)] for n, d, b in subs]
                out += table(["Class", "Of", "Description"], rows)
    return "\n".join(out).rstrip() + "\n"


def selftest():
    d = decl('      parameter Real Kvs(unit = "m3/h") = 10.0 "Flow coefficient kVS, fully open";')
    assert (d["name"], d["type"], d["default"], d["unit"], d["desc"], d["placed"]) == ("Kvs", "Real", "10.0", "m3/h", "Flow coefficient kVS, fully open", False), d
    d = decl('      Interfaces.RealInput TOpen(unit = "s", start = 10) "Time to open fully" annotation(Placement(transformation(extent = {{-120, 50}, {-100, 70}})));')
    assert (d["name"], d["start"], d["placed"], d["desc"]) == ("TOpen", "10", True, "Time to open fully"), d
    d = decl('      replaceable package Medium = Modelica.Media.Water.StandardWater constrainedby Modelica.Media.Interfaces.PartialTwoPhaseMedium "Two-phase medium";')
    assert (d["name"], d["type"], d["default"]) == ("Medium", "package", "Modelica.Media.Water.StandardWater"), d
    d = decl('      parameter Real PortHeights[2](unit = "m") = {0, ShellLength} "Height of its ports";')
    assert (d["name"], d["default"], d["unit"]) == ("PortHeights[2]", "{0, ShellLength}", "m"), d
    d = decl('      Modelica.Fluid.Interfaces.FluidPort_b N[2](redeclare each package Medium = Medium) "Feed water, steam" annotation(Placement(transformation(extent = {{-10, -110}, {10, -90}})));')
    assert (d["name"], d["type"], d["placed"], d["unit"]) == ("N[2]", "Modelica.Fluid.Interfaces.FluidPort_b", True, ""), d


if __name__ == "__main__":
    selftest()
    OUT.write_text(page(parse(SRC.read_text(encoding="utf-8"))), encoding="utf-8")
    print(OUT)
