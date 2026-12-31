# Fabelica, fabelica's own Modelica library (the plant's process parts, heat, automation, their media
# and signal connectors): the generator of src-tauri/modelica/Fabelica/package.mo. Parameters and
# signals in plant units (bar, degC, %, m3/h, mm, kW, kg/s); inside, Modelica.Fluid and Modelica.Media in SI.
import math, re, sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "package.mo"

# ---- icon helpers (DIN EN ISO 10628-2, DIN EN 62424) -------------------------------------------
C = "{63, 63, 70}"; W = "{255, 255, 255}"; G = "{134, 239, 172}"; Y = "{253, 230, 138}"; BLUE = "{37, 99, 235}"; FLUID = "{168, 123, 0}"
FLUID_LINE = 0.45  # (as thick as a fluid connection, 3 px)
WATER_L = "{147, 197, 253}"; WATER = "{191, 219, 254}"; RED = "{220, 38, 38}"; DARKBLUE = "{30, 64, 175}"; ORANGE = "{251, 146, 60}"; DIRT = "{180, 83, 9}"
# ---- ISA-101 (#24): the symbols' colors as roles of a high-performance HMI's palette. A Modelica icon
# holds fixed RGB values, no roles: the symbols use the light values only, and a reader (fabelica, an
# HMI) maps each value to its role and that role's dark value (Resources/Palette/isa101.json, written
# below, with the values the symbols use). Colour only for what is abnormal; states in greys, and as a
# word. Connectors keep their domain's color.
ISA = {
    "light": {"display_background": "#E0E0E0", "behind_tabs": "#C0C0C0", "grouping_box": "#E8E8E8", "separator": "#D8D8D8", "process_line": "#A0A0A4", "heading": "#3F3F3F",
              "data_foreground": "#475CA7", "state_indicator_bg": "#D4D4D4", "eu_text": "#919191", "normal_band": "#93C2E4", "transition": "#93C2E4", "state_off": "#808080",
              "disabled": "#808080", "state_on": "#F0F0F0", "on": "#FFFFFF", "frame": "#000000", "font_default": "#000000", "urgent_alarm": "#E21F28", "high_alarm": "#EC8629",
              "medium_alarm": "#F5E11B", "low_alarm": "#916AAD", "setpoint_cyan": "#0E9BAA", "good_green": "#2E9E4F", "non_operating": "#C8C8C8"},
    "dark": {"display_background": "#1A1A1F", "behind_tabs": "#0F1318", "grouping_box": "#25252B", "separator": "#2E2E36", "process_line": "#5A5A66", "heading": "#ECECEC",
             "data_foreground": "#4DA3FF", "setpoint_cyan": "#22D3EE", "good_green": "#2ECC71", "state_indicator_bg": "#2E2E36", "eu_text": "#A8A8A8", "normal_band": "#22406A",
             "non_operating": "#17171C", "transition": "#3A6EA5", "state_off": "#48484A", "disabled": "#48484A", "state_on": "#8E8E93", "on": "#25252B", "frame": "#3A3A42",
             "font_default": "#ECECEC", "urgent_alarm": "#E63946", "high_alarm": "#FF9F0A", "medium_alarm": "#FFC107", "low_alarm": "#BF5AF2"},
    "alarm_priority": {"urgent": {"level": 1, "bg": "urgent_alarm", "fg": "#FFFFFF"}, "high": {"level": 2, "bg": "high_alarm", "fg": "#FFFFFF"},
                       "medium": {"level": 3, "bg": "medium_alarm", "fg": "#3F3F3F"}, "low": {"level": 4, "bg": "low_alarm", "fg": "#FFFFFF"}},
}
def rgbof(h): return "{%d, %d, %d}" % tuple(int(h[k:k + 2], 16) for k in (1, 3, 5))
def isa(role): return rgbof(ISA["light"][role])
# (the values the symbols use, and their roles: `transition` shares normal_band's light value, so the
# symbols use normal_band only; the lines' near-black {63, 63, 70}, drawn for white paper, is heading)
ON, OFF = isa("state_on"), isa("state_off")   # a state: open, running, on, active; and closed, stopped, off
CONTENT = isa("normal_band")                  # what a vessel holds, one muted fill whatever its medium
VALUE, SETPOINT, EU = isa("data_foreground"), isa("setpoint_cyan"), isa("eu_text")
ABNORMAL = isa("high_alarm")                  # a drive's discrepancy, a fault
NEUTRAL = isa("process_line")                 # a deposit, a layer that is no state
STEEL = isa("grouping_box")                   # a wall, an insulation: a body, no state
def hexof(rgb): return "#%02X%02X%02X" % tuple(int(v) for v in rgb.strip("{}").split(","))
def palette_json():
    """Resources/Palette/isa101.json: the roles, light and dark, and the values the symbols use with
    their roles, so a reader maps a symbol's color to its role (and so to the dark value)."""
    used = {"{63, 63, 70}": "heading", "{255, 255, 255}": "on", ON: "state_on", OFF: "state_off", CONTENT: "normal_band", VALUE: "data_foreground",
            SETPOINT: "setpoint_cyan", EU: "eu_text", ABNORMAL: "high_alarm", NEUTRAL: "process_line", STEEL: "grouping_box",
            isa("urgent_alarm"): "urgent_alarm", isa("medium_alarm"): "medium_alarm", isa("low_alarm"): "low_alarm", isa("good_green"): "good_green", isa("non_operating"): "non_operating"}
    return {"_note": "ISA-101 palette of the Fabelica library (fabelica#24). The symbols use the light values only; `symbols` lists the values they use and their roles, so a reader maps a value to its role and the role to its dark value. Colours outside it are kept on purpose: the connectors' domain colours and a light emitting diode's own colour.",
            "roles": ISA["light"], "dark": ISA["dark"], "alarm_priority": ISA["alarm_priority"], "symbols": {hexof(k): v for k, v in used.items()}}
# (an alarm's priority, #24: ISA-18.2's 1 urgent to 4 low, drawn as the palette's alarm_priority says, a box
# in its color with its number in it, so that it is told without the color too)
PRIO = "Fabelica.Automation.Logic.AlarmPriority"
LEVELS = ("Urgent", "High", "Medium", "Low")
def alarm(ext, cases, shown=None):
    """An alarm's box: the first of `cases` (condition, one of LEVELS, or None: a state, on) that holds
    gives its fill and number; none, off. `shown`: only while that holds."""
    def chain(f, last):
        return " ".join("%s %s then %s" % ("if" if k == 0 else "elseif", c, f(ISA["alarm_priority"][p.lower()] if p else None)) for k, (c, p) in enumerate(cases)) + " else " + last
    vis = ", visible = DynamicSelect(false, %s)" % shown if shown else ""
    return ('Rectangle(extent = %s, lineColor = %s, fillColor = DynamicSelect(%s, %s), fillPattern = FillPattern.Solid%s), Text(extent = %s, textString = DynamicSelect("", %s), textColor = DynamicSelect(%s, %s)%s)'
            % (ext, C, W, chain(lambda a: isa(a["bg"]) if a else ON, OFF), vis, ext, chain(lambda a: '"%d"' % a["level"] if a else '""', '""'), W, chain(lambda a: rgbof(a["fg"]) if a else W, W), vis))
def URGENT(cond):
    """An active element's protective function (Protect latched, a drive's Trip), its alarm of priority 1
    Urgent (ISA-18.2, #24): the box over its lamp, shown only while it holds."""
    return alarm("{{64, -30}, {90, -52}}", [(cond, "Urgent")], cond)
def by_priority(cond, state=True):
    """A switch's cases by its parameter Priority: cond its priority's alarm; with Priority None a state."""
    return [("%s and Priority == %s.%s" % (cond, PRIO, l), l) for l in LEVELS] + ([(cond, None)] if state else [])
PRIORITY = ("Its alarm's priority while %s (ISA-18.2: 1 Urgent, a protective function, a trip; 2 High; 3 Medium; 4 Low): %s in the palette's alarm color with its number; None, no alarm")
def fmt(v):
    v = round(v, 1); return str(int(v)) if v == int(v) else str(v)
def pts(ps): return "{" + ", ".join("{%s, %s}" % (fmt(x), fmt(y)) for x, y in ps) + "}"
def dome(cx, cy, rx, ry, n=9):
    p = [(cx + rx * math.cos(math.pi * k / (n - 1)), cy + ry * math.sin(math.pi * k / (n - 1))) for k in range(n)]
    return p + [p[0]]
UNIT_OF = re.compile(r'^(.*\)) \+ " ([^"]+)"$')  # (`String(x, …) + " unit"`)
EXTENT = re.compile(r'^\{\{(-?[\d.]+), (-?[\d.]+)\}, \{(-?[\d.]+), (-?[\d.]+)\}\}$')
def text(ext, s, color=None, dyn=None):
    """A text; a live value with its unit (`String(x) + " unit"`) as two (ISA-101, #24): the number in
    its color, right-aligned to the extent's middle, the unit in eu_text left of it."""
    u, e = UNIT_OF.match(dyn or ""), EXTENT.match(ext)
    # (one value and its unit only: a choice of texts or another string piece in it stays one text)
    if u and (re.search(r"\b(if|else)\b", u.group(1)) or '+ "' in u.group(1)):
        u = None
    if color == VALUE and u and e:
        x1, y1, x2, y2 = (float(v) for v in e.groups())
        mid, gap = (x1 + x2) / 2, max(2.0, 0.12 * abs(y1 - y2))
        number = 'Text(extent = {{%s, %s}, {%s, %s}}, textString = DynamicSelect("", %s), textColor = %s, horizontalAlignment = TextAlignment.Right)' % (fmt(min(x1, x2)), fmt(y1), fmt(mid - gap / 2), fmt(y2), u.group(1), VALUE)
        unit = 'Text(extent = {{%s, %s}, {%s, %s}}, textString = DynamicSelect("", "%s"), textColor = %s, horizontalAlignment = TextAlignment.Left)' % (fmt(mid + gap / 2), fmt(y1), fmt(max(x1, x2)), fmt(y2), u.group(2), EU)
        return number + ", " + unit
    ts = 'DynamicSelect("", %s)' % dyn if dyn else '"%s"' % s
    return "Text(extent = %s, textString = %s%s)" % (ext, ts, ", textColor = %s" % color if color else "")
def name(ext="{{-150, 140}, {150, 100}}"): return text(ext, "%name")
def icon(*gs): return "annotation(Icon(graphics = {" + ", ".join(gs) + "}))"
# (a class's own invariants, each instance's candidates for a proof by induction: `__fabelica(invariants = {…})`)
def invariants(ic, *inv): return ic[:-1] + ", __fabelica(invariants = {%s}))" % ", ".join('"%s"' % i.replace("\\", "\\\\").replace('"', '\\"') for i in inv)
def poly(p, fill=W, line=C, pat="Solid"):
    return "Polygon(points = %s, lineColor = %s, fillColor = %s, fillPattern = FillPattern.%s)" % (pts(p), line, fill, pat)
def line(p, color=C, thick=None):
    return "Line(points = %s, color = %s%s)" % (pts(p), color, ", thickness = %s" % thick if thick else "")
def ell(ext, fill=W, line=C):
    return "Ellipse(extent = %s, lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)" % (ext, line, fill)
def rect(ext, fill=W, line=C, pat="Solid"):
    return "Rectangle(extent = %s, lineColor = %s, fillColor = %s, fillPattern = FillPattern.%s)" % (ext, line, fill, pat)
def dynfill(cond): return "DynamicSelect(%s, %s)" % (W, cond)
def state(cond, _white=W):
    """A fill by a state (ISA-101): white in the design, then the palette's on or off grey. (Its white
    taken now: W is a medium's name further down.)"""
    return "DynamicSelect(%s, if %s then %s else %s)" % (_white, cond, ON, OFF)
def graphics(g):
    """The graphics a string of them holds (text() gives a value and its unit as two): split at the
    commas outside brackets and strings."""
    out, depth, quoted, start = [], 0, False, 0
    for i, ch in enumerate(g):
        if ch == '"':
            quoted = not quoted
        elif not quoted and ch in "({":
            depth += 1
        elif not quoted and ch in ")}":
            depth -= 1
        elif not quoted and ch == "," and depth == 0:
            out.append(g[start:i].strip())
            start = i + 1
    return out + [g[start:].strip()]
def with_attr(g, a): return ", ".join(x[:-1] + ", " + a + ")" for x in graphics(g))
def vis(g, v):
    """A graphic shown as the part's parameters say: visible = DynamicSelect(static, expression)
    (each of a value's and its unit's)."""
    return with_attr(g, v)
STAND = 'visible = DynamicSelect(true, Position == TankPosition.Vertically)'
LIE = 'visible = DynamicSelect(false, Position == TankPosition.Horizontally)'
def half_ellipse(cx, cy, rx, ry, left, n=13):
    a0 = math.pi / 2 if left else -math.pi / 2
    return [(cx + rx * math.cos(a0 + math.pi * k / (n - 1)), cy + ry * math.sin(a0 + math.pi * k / (n - 1))) for k in range(n)]
bowL = [(-80, 40), (0, 0), (-80, -40), (-80, 40)]; bowR = [(80, 40), (0, 0), (80, -40), (80, 40)]
stubs = [line([(-100, 0), (-80, 0)]), line([(80, 0), (100, 0)])]
OPEN = state("Position > 1")
PCT = 'String(Position, format = ".0f") + " %"'

# ---- the parts ------------------------------------------------------------------------------
# (ISO 10628-2's inlet and outlet of a substance: a block arrow the way it goes, its port on the right)
ARROW_IN = [(-80, 25), (20, 25), (20, 50), (80, 0), (20, -50), (20, -25), (-80, -25), (-80, 25)]
ARROW_OUT = [(80, 25), (-20, 25), (-20, 50), (-80, 0), (-20, -50), (-20, -25), (80, -25), (80, 25)]
MEDIUM = '      replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium (set by the net\'s NetMedium)";\n'
GAS = '      replaceable package Medium = Modelica.Media.Air.DryAirNasa constrainedby Modelica.Media.Interfaces.PartialMedium "Medium: a gas (set by the net\'s NetMedium)";\n'
def port(n, ext, b=False, desc=""):
    return '      Modelica.Fluid.Interfaces.FluidPort_%s %s(redeclare package Medium = Medium)%s annotation(Placement(transformation(extent = %s)));\n' % ("b" if b else "a", n, ' "%s"' % desc if desc else "", ext)
def placement(ext, rot):
    """A connector's placement: rotated about its own centre (Modelica rotates about the origin)."""
    if rot is None:
        return "extent = %s" % ext
    import re
    x1, y1, x2, y2 = map(float, re.findall(r"-?\d+(?:\.\d+)?", ext))
    cx, cy, hw, hh = (x1 + x2) / 2, (y1 + y2) / 2, abs(x2 - x1) / 2, abs(y2 - y1) / 2
    return "origin = {%s, %s}, extent = {{-%s, -%s}, {%s, %s}}, rotation = %s" % (fmt(cx), fmt(cy), fmt(hw), fmt(hh), fmt(hw), fmt(hh), rot)
def rin(n, ext, unit, desc, start=None, rot=None, boolean=False):
    kind = "BooleanInput" if boolean else "RealInput"
    mods = []
    if unit: mods.append('unit = "%s"' % unit)
    if start is not None: mods.append("start = %s" % start)
    return '      Interfaces.%s %s%s "%s" annotation(Placement(transformation(%s)));\n' % (kind, n, "(%s)" % ", ".join(mods) if mods else "", desc, placement(ext, rot))
def rout(n, ext, unit, desc, boolean=False, rot=None):
    kind = "BooleanOutput" if boolean else "RealOutput"
    return '      Interfaces.%s %s%s "%s" annotation(Placement(transformation(%s)));\n' % (kind, n, '(unit = "%s")' % unit if unit else "", desc, placement(ext, rot))
def par(t, n, v, unit, desc):
    return '      parameter %s %s%s = %s "%s";\n' % (t, n, '(unit = "%s")' % unit if unit else "", v, desc)

KV = "Internal.KvResistance"

parts = {}
# (a package of packages: its description, its packages; where the first of them stands)
GROUPS = {"Process": ('"The plant\'s process parts: the net\'s medium and boundaries (Net), pipes and fittings (Fittings), valves (Valves), pumps, compressors and turbines (Pumps), vessels (Vessels), measuring points and indicators (Measurements), heat exchangers and heaters (HeatExchangers), burners (Combustion), separators (Separators), reactors (Reactors), refrigeration and heat pump cycles (Refrigeration), bulk solids conveyed (Bulk), road traffic in a tunnel and at a car park (Traffic), machines as their motion (Machines); fluid parts on Modelica.Fluid, bulk solids and a tunnel\'s air as balances"',
                     ["Net", "Fittings", "Valves", "Pumps", "Vessels", "Measurements", "HeatExchangers", "Combustion", "Separators", "Reactors", "Refrigeration", "Bulk", "Traffic", "Machines"]),
          "Automation": ('"The drives of valves and pumps (Drives), controllers and the blocks a control loop is built of (Control), interlocks and sequences (Logic), the measurement as the PLC sees it (Instrumentation), the controllers and logic as a PLC runs them (Sampled), model predictive control (Predictive), controllers learned on the plant (Learned), the services, procedures and parameters of a process equipment assembly after VDI/VDE/NAMUR 2658 (MTP), sequences of steps and transitions with branches (Sequence), messages over an MQTT broker (MQTT), what the model is to do, watched in each run (Requirements)"', ["Drives", "Control", "Logic", "Sequence", "Instrumentation", "Sampled", "Predictive", "Learned", "MTP", "MQTT", "Requirements"])}

# System -----------------------------------------------------------------------------------------
parts["Net"] = ('"Net parametrization and the net\'s boundaries"', [
'''    model NetMedium "Net parametrization: the medium of its fluid net; fabelica writes it into every component of the net"
      replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium of the net";
      Modelica.Fluid.Interfaces.FluidPort_a A(redeclare package Medium = Medium) annotation(Placement(transformation(extent = {{-10, -110}, {10, -90}})));
    equation
      // (no flow: like Modelica.Fluid's absolute sensors)
      A.m_flow = 0;
      A.h_outflow = Medium.h_default;
      A.Xi_outflow = Medium.X_default[1:Medium.nXi];
      A.C_outflow = zeros(Medium.nC);
      %s;
    end NetMedium;
''' % icon("Rectangle(extent = {{-80, 45}, {80, -45}}, radius = 20, lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)" % (C, W), text("{{-70, 30}, {70, -30}}", "Net", C), line([(0, -45), (0, -100)]), name("{{-150, 95}, {150, 55}}")),
'''    model PressureBoundary "Boundary of the net at a fixed pressure and temperature: a source or a sink; its arrow, running, the way the fluid goes"
''' + MEDIUM + par("Real", "Pressure", "1.0", "bar", "Pressure p, absolute (a source feeds only what is below it; an open tank is at its AmbientPressure)") + par("Real", "Temperature", "20.0", "degC", "Temperature T of what flows out") + par("Real", "X[Medium.nX]", "Medium.reference_X", "kg/kg", "Mass fractions of what flows out: a mixture's components (LiquidMixture: A, B, C, D, I)") + port("A", "{{90, -10}, {110, 10}}", b=True) + '''      Real m_flow(unit = "kg/s") = -A.m_flow "Mass flow into the net";
    protected
      // (the MSL's source checks its fractions strictly, none below 0, their sum 1 within 1e-10: it gets
      // them with a rounding below 0 as a 0 and summing to 1, what is wrong beyond that this assert says)
      Modelica.Fluid.Sources.Boundary_pT node(redeclare package Medium = Medium, p = Pressure*1e5, T = Temperature + 273.15, X = {max(X[i], 0) for i in 1:Medium.nX}/max(sum({max(X[i], 0) for i in 1:Medium.nX}), 1e-12), nPorts = 1);
    equation
      // (a fraction a rounding below 0 is a 0: the media take it so)
      assert(min(X) > -1e-9 and abs(sum(X) - 1) < 1e-6, "PressureBoundary: its mass fractions X must not be negative and must sum to 1; their least is " + String(min(X)) + ", their sum " + String(sum(X)));
      connect(node.ports[1], A);
      %s;
    end PressureBoundary;
''' % icon("Polygon(points = DynamicSelect(%s, if m_flow >= 0 then %s else %s), lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)" % (pts(ARROW_IN), pts(ARROW_IN), pts(ARROW_OUT), C, W), line([(80, 0), (100, 0)]), name("{{-150, 100}, {150, 60}}")),
'''    model FlowBoundary "Boundary of the net at a given mass flow and specific enthalpy: flow into the net, A to the net positive"
''' + MEDIUM + par("Real", "Enthalpy", "100.0", "kJ/kg", "Specific enthalpy h of what flows in") + rin("MassFlow", "{{-120, -10}, {-100, 10}}", "kg/s", "Mass flow into the net in kg/s", start="0") + port("A", "{{90, -10}, {110, 10}}", b=True) + '''    protected
      Modelica.Fluid.Sources.MassFlowSource_h node(redeclare package Medium = Medium, use_m_flow_in = true, h = Enthalpy*1e3, nPorts = 1);
    equation
      connect(MassFlow, node.m_flow_in);
      connect(node.ports[1], A);
      %s;
    end FlowBoundary;
''' % icon(poly([(-80, 25), (20, 25), (20, 50), (80, 0), (20, -50), (20, -25), (-80, -25), (-80, 25)]), text("{{-70, 18}, {15, -18}}", "F"), line([(80, 0), (100, 0)]),
           text("{{-100, -55}, {100, -90}}", None, VALUE, 'String(MassFlow, format = ".2f") + " kg/s"'), name("{{-150, 100}, {150, 60}}")),
])

# Fittings ---------------------------------------------------------------------------------------
parts["Fittings"] = ('"Pipes, junctions, orifices, filters"', [
'''    model Pipe "Pipe: pressure drop from length, diameter, wall roughness and elbows, the medium's own viscosity, and its rise: the static head of a liquid lifted from A up to B (Modelica.Fluid StaticPipe)"
''' + MEDIUM + par("Real", "Diameter", "200", "mm", "Inner diameter") + par("Real", "Length", "1.0", "m", "Length") + par("Real", "Roughness", "0.05", "mm", "Wall roughness") + par("Integer", "Elbows", "0", "", "Number of 90 degree elbows") + par("Real", "BendRatio", "5.0", "", "Ratio of an elbow's bend radius to the diameter") + par("Real", "Rise", "0", "m", "How far B is above A: the static head a liquid flowing up it is lifted by (below 0: B below A, it falls)") + port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True) + '''      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
    protected
      // ponytail: an elbow as its arc's length of straight pipe; its own bend loss not
      Modelica.Fluid.Pipes.StaticPipe pipe(redeclare package Medium = Medium, length = Length + Elbows*Modelica.Constants.pi/2*BendRatio*Diameter/1000, diameter = Diameter/1000, roughness = Roughness/1000, height_ab = Rise);
    equation
      connect(A, pipe.port_a);
      connect(pipe.port_b, B);
      %s;
    end Pipe;
''' % icon(line([(-100, 0), (100, 0)], color=FLUID, thick=FLUID_LINE), line([(-100, 12), (-100, -12)]), line([(100, 12), (100, -12)]), text("{{-100, -15}, {100, -50}}", None, VALUE, 'String(m_flow, format = ".2f") + " kg/s"'), name("{{-150, 50}, {150, 15}}")),
'''    model LongPipe "Long pipe that holds its liquid (not a gas or steam: its mass is taken at TemperatureStart and the medium's default pressure): a change of temperature at its inlet reaches its outlet after the transport time, the liquid's mass over the mass flow, and the liquid loses UAPerMetre*Length*(T - TAmbient) to the surroundings on its way; its pressure loss a Pipe's. Its water in Cells ideally mixed cells in a row, upwind either way: a sharp change at the inlet arrives spread over 2.6/sqrt(Cells) of the transport time (10 to 90 %), its middle on time; the temperatures along it in TP"
''' + MEDIUM + par("Real", "Length", "100", "m", "Length") + par("Real", "Diameter", "100", "mm", "Inner diameter") + par("Real", "Roughness", "0.05", "mm", "Wall roughness")
+ par("Real", "UAPerMetre", "0.36", "W/(m.K)", "Heat loss coefficient per metre to the surroundings, in W/(m.K): an insulation's 2*pi*lambda/ln(Do/D), lambda its conductivity, Do its outer diameter (50 mm of mineral wool, 0.04 W/(m.K), on a pipe of 100 mm: 0.36 W/(m.K)); 0: none")
+ par("Integer", "Cells", "50", "", "Number of cells along it: a change at the inlet arrives spread over 2.6/sqrt(Cells) of the transport time, 10 to 90 % (50: 0.36 of it, 100: 0.26); more cells cost more, steeply from some 100 on")
+ par("Real", "TemperatureStart", "20.0", "degC", "Temperature of its water at the start")
+ par("Real", "TransportTimeMax", "86400", "s", "Largest TransportTime: what it gives without flow (a day)")
+ '      final parameter Real Volume(unit = "m3") = Modelica.Constants.pi/4*(Diameter/1000)^2*Length "Its water content";\n'
+ rin("TAmbient", "{{50, 90}, {70, 110}}", "degC", "Temperature of the surroundings in degC (the soil, the air): a signal, or, open, its value in the properties", start="20", rot=-90)
+ port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True)
+ rout("Loss", "{{-60, -110}, {-40, -90}}", "kW", "Heat lost to the surroundings in kW", rot=-90)
+ rout("TransportTime", "{{-10, -110}, {10, -90}}", "s", "Transport time in s at the present flow, its water's mass over the mass flow: what a change at its inlet would take to reach its outlet while the flow stays as it is (the water already in it arrives on its own schedule); at most TransportTimeMax", rot=-90)
+ rout("T", "{{40, -110}, {60, -90}}", "degC", "Temperature in degC of the water leaving it: at B, the flow reversed at A", rot=-90)
+ '''      Real TP[Cells + 1](each unit = "degC") = {noEvent(if m_flow >= 0 then (if k == 1 then TInA else water.Tn[k]) elseif k <= Cells then water.Tn[k + 1] else TInB) - 273.15 for k in 1:Cells + 1} "Temperatures along it, TP[k] at (k - 1)/Cells of its length from A: at the inlet what flows in (at rest the water in its first cell), then each cell's water where it leaves the cell (either way)";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      Real dP(unit = "bar") = (A.p - B.p)/1e5 "Pressure loss";
    protected
      parameter Real Holdup(unit = "kg") = Volume*Medium.density_pTX(Medium.p_default, TemperatureStart + 273.15, Medium.X_default) "Mass of its water";
      Real TInA(unit = "K") = water.Tn[2] + water.inflow*(water.Tn[1] - water.Tn[2]) "At A what flows in, as the cells weigh it: without flow the first cell's water, not what stands outside";
      Real TInB(unit = "K") = water.Tn[Cells + 1] + water.inflow*(Medium.temperature_phX(B.p, inStream(B.h_outflow), Medium.X_default) - water.Tn[Cells + 1]) "At B, the flow reversed, what flows in; without flow the last cell's water";
      Pipe friction(redeclare package Medium = Medium, Length = Length, Diameter = Diameter, Roughness = Roughness) "Its pressure loss";
      // (the cells' own flow coefficient so large that their pressure loss is nil beside the pipe's)
      Internal.HeatExchangerChannel water(redeclare package Medium = Medium, N = Cells, V = Volume, T_start = TemperatureStart + 273.15, Kv = 1e5, G = UAPerMetre*Length/Cells);
    equation
      connect(A, friction.A);
      connect(friction.B, water.port_a);
      connect(water.port_b, B);
      assert(Holdup > 300*Volume, getInstanceName() + ": a LongPipe holds a liquid; its medium's density at TemperatureStart is " + String(Holdup/Volume) + " kg/m3, a gas's or steam's");
      water.Q_flow = {-water.G*(water.Tm[i] - TAmbient - 273.15) for i in 1:Cells};
      T = noEvent(if m_flow >= 0 then TP[Cells + 1] else TP[1]);
      TransportTime = Holdup/max(abs(m_flow), Holdup/TransportTimeMax);
      Loss = -sum(water.Q_flow)/1000;
      %s;
    end LongPipe;
''' % icon(rect("{{-90, 26}, {90, -26}}", fill=STEEL), *[line([(x, 12), (x + 12, 26)]) for x in range(-90, 79, 12)], *[line([(x, -26), (x + 12, -12)]) for x in range(-90, 79, 12)],
           rect("{{-90, 12}, {90, -12}}"), line([(-100, 0), (100, 0)], color=FLUID, thick=FLUID_LINE),
           text("{{-100, 60}, {30, 32}}", None, VALUE, 'if TransportTime < TransportTimeMax then "τ = " + String(TransportTime, format = ".0f") + " s" else "no flow"'), name("{{-150, 72}, {150, 36}}")),
'''    model Joint "Junction of three branches: ideally mixed, no volume"
''' + MEDIUM + port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}") + port("C", "{{-10, -110}, {10, -90}}") + '''    equation
      connect(A, B);
      connect(A, C);
      %s;
    end Joint;
''' % icon(line([(-100, 0), (100, 0)], color=FLUID, thick=FLUID_LINE), line([(0, 0), (0, -100)], color=FLUID, thick=FLUID_LINE), ell("{{-10, 10}, {10, -10}}", fill=C), name("{{-150, 50}, {150, 15}}")),
'''    model Orifice "Orifice plate: pressure drop of a sharp-edged orifice in a pipe"
''' + MEDIUM + par("Real", "PipeDiameter", "200", "mm", "Diameter of the pipe") + par("Real", "OrificeDiameter", "40", "mm", "Diameter of the orifice") + port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True) + '''    protected
      // (the loss of a thin sharp-edged orifice, contraction 0.61, at the pipe's velocity: zeta;
      // as a flow coefficient, Kv = 36000 A sqrt(2/zeta) with the pipe's area A)
      parameter Real beta2 = (OrificeDiameter/PipeDiameter)^2;
      parameter Real zeta = (1/(0.61*beta2) - 1)^2;
      %s orifice(redeclare package Medium = Medium, Kv = 36000*Modelica.Constants.pi/4*(PipeDiameter/1000)^2*sqrt(2/zeta));
    equation
      connect(A, orifice.port_a);
      connect(orifice.port_b, B);
      %s;
    end Orifice;
''' % (KV, icon(line([(-100, 0), (100, 0)], color=FLUID, thick=FLUID_LINE), line([(-6, 50), (-6, -50)], thick="0.35"), line([(6, 50), (6, -50)], thick="0.35"), name("{{-150, 110}, {150, 70}}"))),
'''    model Nozzle "Nozzle: the pressure drop of a vessel's or apparatus' connection piece, by its Kvs"
''' + MEDIUM + par("Real", "Kvs", "10.0", "m3/h", "Flow coefficient kVS") + port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True) + '''    protected
      %s resistance(redeclare package Medium = Medium, Kv = Kvs);
    equation
      connect(A, resistance.port_a);
      connect(resistance.port_b, B);
      %s;
    end Nozzle;
''' % (KV, icon(poly([(-80, 40), (80, 15), (80, -15), (-80, -40), (-80, 40)]), *stubs, name("{{-150, 90}, {150, 50}}"))),
# (a filter: a pressure loss, not a valve: nothing in it opens or is driven)
'''    model Filter "Filter: a pressure loss that grows with the dirt it collects. Clean, its Kvs; the dirt closes the share Clogging of its free area, and a flow coefficient goes with the free area, Kv = Kv0 + (Kvs - Kv0)*(1 - Clogging): at the same flow its pressure loss is the clean one over (1 - Clogging)^2, and fully clogged it still passes Kv0. Each m3 passed from A to B closes the share CloggingRate of the area still free (dirt lands at random, and only what lands on free area closes some), so after V m3 from clean Clogging = 1 - e^(-CloggingRate*V) and its pressure loss is e^(2*CloggingRate*V) times the clean one: slow at first, steep towards the end. Only flow from A to B brings dirt, its volume at the density of what comes in at A; backwards it does not clog. Backwash knocks its dirt off: the share Backwash of it each second (the cake knocked off by water and compressed air pushed through it backwards, at the rate their flow makes), so that its dirt falls as e^(-Backwash*t) while it lasts. dP for a differential pressure switch; a rising edge of Clean (a new element) makes it clean within a second"
''' + MEDIUM + par("Real", "Kvs", "20.0", "m3/h", "Flow coefficient kVS, clean") + par("Real", "Kv0", "0.000001", "m3/h", "Flow coefficient kV0, fully clogged")
+ par("Real", "CloggingStart", "0.0", "", "Clogging at the start, 0..1: a dirty filter to start with (0.5: four times the clean pressure loss)")
+ rin("CloggingRate", "{{-50, 60}, {-30, 80}}", "1/m3", "Share of the free area each m3 passed from A to B closes, in 1/m3 (0.01: 1 - e^-1 = 63 % clogged after 100 m3): a signal (dirtier water, a trainer's task), or, open, its value in the properties", start="0.01", rot=-90)
+ rin("Backwash", "{{-10, 60}, {10, 80}}", "1/s", "Share of its dirt knocked off each second, in 1/s (0.1: e^-1 = 37 % left after 10 s): a backwash's, from the flow of what is pushed through it backwards (compressed air and water), or, open, its value in the properties", start="0", rot=-90)
+ rin("Clean", "{{30, 60}, {50, 80}}", "", "Rising edge: clean again within a second (Clogging 0), a new element or a backwash done at once", boolean=True, rot=-90)
+ port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True)
+ rout("dP", "{{-10, -80}, {10, -60}}", "bar", "Pressure difference A to B in bar, for a differential pressure switch", rot=-90) + '''      Real Clogging = 1 - exp(-dirt) "Share of its free area closed by dirt, 0..1";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
    protected
      Real dirt(start = -log(1 - min(CloggingStart, 0.999999))) "The dirt it holds, as -ln of the free share it leaves: CloggingRate more for each m3 passed from A to B (a state, free: a snapshot restores it)";
      Medium.ThermodynamicState inflow "What comes in at A";
      Real rho(unit = "kg/m3") = Medium.density(inflow) "Its density: the volume passed from the mass";
      discrete Real cleanedAt(unit = "s", start = -1e10, fixed = true) "When Clean last rose (none yet: long before the start)";
      discrete Real begun(unit = "s", start = 0) "When this run began: a run from a snapshot at the snapshot's time";
      Boolean cleaning = time < cleanedAt + 1 "Being cleaned: within a second of Clean's rise";
      %s resistance(redeclare package Medium = Medium, Kv = Kv0 + (Kvs - Kv0)*exp(-dirt));
    equation
      inflow = Medium.setState_phX(A.p, inStream(A.h_outflow), inStream(A.Xi_outflow));
      // (cleaned within its second, with a time constant of 0.05 s: e^-20 of the dirt is left; rumoca:
      // a reinit of the state beside a tank stops the run at its start, and a discrete value is not
      // restored from a snapshot)
      der(dirt) = if cleaning then -dirt/0.05 else CloggingRate*noEvent(max(m_flow, 0))/rho - max(Backwash, 0)*dirt;
      when initial() then
        begun = time;
      end when;
      // (a Clean of 1 as a run begins is no rise: a run from a snapshot taken after a cleaning,
      // its Clean still 1, would clean it again)
      when Clean then
        cleanedAt = if time > begun then time else pre(cleanedAt);
      end when;
      dP = (A.p - B.p)/1e5;
      connect(A, resistance.port_a);
      connect(resistance.port_b, B);
      %s;
    end Filter;
''' % (KV, icon(rect("{{-70, 50}, {70, -50}}"), line([(-100, 0), (-70, 0)]), line([(70, 0), (100, 0)]),
                "Rectangle(extent = DynamicSelect({{-6, 48}, {0, -48}}, {{-6 - 60*Clogging, 48}, {0, -48}}), lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)" % (NEUTRAL, NEUTRAL),
                "Line(points = %s, color = %s, thickness = 0.5, pattern = LinePattern.Dash)" % (pts([(0, 50), (0, -50)]), C),
                text("{{14, -54}, {100, -84}}", None, VALUE, 'String(dP, format = ".2f") + " bar"'), name("{{-150, 125}, {150, 85}}"))),
])

# Valves -----------------------------------------------------------------------------------------
VALVE_PARS = (par("ValveCharacteristic", "Characteristic", "ValveCharacteristic.Linear", "", "Valve characteristic: opening against position")
              + par("Real", "Kvs", "10.0", "m3/h", "Flow coefficient kVS, fully open")
              + par("Real", "Kv0", "0.000001", "m3/h", "Flow coefficient kV0, closed (its leakage)")
              + par("Real", "CharacteristicPoints[:, 2]", "[0, 0; 100, 100]", "", "Polygon: its points (position in %, Kv in % of Kvs), the positions rising; with Characteristic Polygon"))
def valve(cls, desc, ic, angle=False):
    ports = port("A", "{{-110, -10}, {-90, 10}}") + (port("B", "{{-10, -110}, {10, -90}}", b=True) if angle else port("B", "{{90, -10}, {110, 10}}", b=True))
    return ('''    model %s "%s"
''' % (cls, desc) + MEDIUM + VALVE_PARS + rin("Position", "{{-10, 70}, {10, 90}}", "%", "Valve position 0..100 % (from its drive's Y)", start="0", rot=-90) + ports + '''      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
    protected
      %s resistance(redeclare package Medium = Medium, Kv = Internal.kv(Characteristic, Position, Kvs, Kv0, CharacteristicPoints));
    equation
      connect(A, resistance.port_a);
      connect(resistance.port_b, B);
      %s;
    end %s;
''' % (KV, ic, cls))
pos_text = text("{{-100, -45}, {100, -78}}", None, VALUE, PCT)
parts["Valves"] = ('"Valves; their drives: Automation.Drives"', [
    'type ValveCharacteristic = enumeration(Linear "Linear", Quadratic "Quadratic", EqualPercentage "Equal percentage (rangeability 50)", Polygon "Polygon (CharacteristicPoints)") "Valve characteristic";\n',
    valve("Valve", "Valve, cock, flap or gate valve: flow by its Kvs, characteristic and position; Kv0 when closed", icon(poly(bowL, fill=OPEN), poly(bowR, fill=OPEN), *stubs, line([(0, 0), (0, 70)]), pos_text, name("{{-150, -92}, {150, -130}}"))),
    valve("ControlValve", "Control valve with diaphragm actuator: flow by its Kvs, characteristic and position; Kv0 when closed", icon(poly(bowL, fill=OPEN), poly(bowR, fill=OPEN), *stubs, line([(0, 0), (0, 40)]), poly(dome(0, 40, 30, 25)), pos_text, name("{{-150, -92}, {150, -130}}"))),
    valve("AngleValve", "Angle valve: flow by its Kvs, characteristic and position; Kv0 when closed; B below", icon(poly([(-80, 40), (0, 0), (-80, -40), (-80, 40)], fill=OPEN), poly([(-40, -80), (0, 0), (40, -80), (-40, -80)], fill=OPEN), line([(-100, 0), (-80, 0)]), line([(0, -80), (0, -100)]), line([(0, 0), (0, 70)]), text("{{0, 50}, {100, 15}}", None, VALUE, PCT), name("{{-150, -92}, {150, -130}}")), angle=True),
'''    model StopValve "Check valve: open for flow from A to B, closed against it (Kv0)"
''' + MEDIUM + par("Real", "Kvs", "10.0", "m3/h", "Flow coefficient kVS, open") + par("Real", "Kv0", "0.000001", "m3/h", "Flow coefficient kV0, against the flow") + port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True) + '''      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
    protected
      %s resistance(redeclare package Medium = Medium, Kv = Kv0 + (Kvs - Kv0)*Modelica.Fluid.Utilities.regStep(A.p - B.p, 1, 0, 100));
    equation
      connect(A, resistance.port_a);
      connect(resistance.port_b, B);
      %s;
    end StopValve;
''' % (KV, icon(poly(bowL), poly(bowR, fill=C), *stubs, name("{{-150, -55}, {150, -95}}"))),
'''    model SafetyValve "Safety valve: opens as the pressure difference A to B passes OpeningPressure, within OpeningTime; closes below it by Blowdown"
''' + MEDIUM + VALVE_PARS + par("Real", "OpeningPressure", "10.0", "bar", "Opening pressure difference A to B") + par("Real", "OpeningTime", "0.0", "s", "Time to open fully (0: at once)") + par("Real", "Blowdown", "1.0", "bar", "It closes again this far below the opening pressure") + port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{-10, -110}, {10, -90}}", b=True) + '''      Real Position(unit = "%%", start = 0) "Valve position 0..100 %%";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      discrete Boolean opening(start = false, fixed = true) "Open, or opening";
    protected
      %s resistance(redeclare package Medium = Medium, Kv = Internal.kv(Characteristic, Position, Kvs, Kv0, CharacteristicPoints));
    equation
      // (a latch on its last value: above the opening pressure open, below it less the hysteresis
      // closed; above already at the start: open)
      opening = if A.p - B.p > OpeningPressure*1e5 then true elseif A.p - B.p < (OpeningPressure - Blowdown)*1e5 then false else pre(opening);
      der(Position) = if opening and Position < 100 then 100/max(OpeningTime, 0.01) elseif not opening and Position > 0 then -100/max(OpeningTime, 0.01) else 0;
      connect(A, resistance.port_a);
      connect(resistance.port_b, B);
      %s;
    end SafetyValve;
''' % (KV, icon(poly([(-80, 40), (0, 0), (-80, -40), (-80, 40)], fill=OPEN), poly([(-40, -80), (0, 0), (40, -80), (-40, -80)], fill=OPEN), line([(-100, 0), (-80, 0)]), line([(0, -80), (0, -100)]), line([(0, 0), (0, 20), (-15, 30), (15, 45), (-15, 60), (15, 75), (0, 85)]), name("{{-150, 130}, {150, 90}}"))),
'''    model ThreeWayValve "Three-way valve: AB to A open by Position, AB to B by 100 % less it"
''' + MEDIUM + VALVE_PARS + rin("Position", "{{-10, 70}, {10, 90}}", "%", "Position 0..100 %: the way AB to A (from its drive's Y)", start="0", rot=-90) + port("AB", "{{-110, -10}, {-90, 10}}") + port("A", "{{90, -10}, {110, 10}}", b=True) + port("B", "{{-10, -110}, {10, -90}}", b=True) + '''    protected
      %s toA(redeclare package Medium = Medium, Kv = Internal.kv(Characteristic, Position, Kvs, Kv0, CharacteristicPoints));
      %s toB(redeclare package Medium = Medium, Kv = Internal.kv(Characteristic, 100 - Position, Kvs, Kv0, CharacteristicPoints));
    equation
      connect(AB, toA.port_a);
      connect(toA.port_b, A);
      connect(AB, toB.port_a);
      connect(toB.port_b, B);
      %s;
    end ThreeWayValve;
''' % (KV, KV, icon(poly(bowL, fill=W), poly(bowR, fill=OPEN), poly([(-40, -80), (0, 0), (40, -80), (-40, -80)], fill=state("Position < 99")), *stubs, line([(0, -80), (0, -100)]), line([(0, 0), (0, 70)]), text("{{10, 60}, {100, 25}}", None, VALUE, PCT), name("{{-150, -92}, {150, -130}}"))),
# (the self-acting valves: their opening an algebraic function of the pressure they feel, through
# Internal.ramp's rounded corners; a latch with a hysteresis would switch the very pressure it
# switches on, and its events would follow each other without end)
'''    model CheckValve "Check valve with a spring: lets flow from A to B only, once the pressure difference A to B passes OpeningPressure; above it, it opens in proportion over OpeningBand to its Kvs, and below it and against the flow it is closed (Kv0). Its opening follows the pressure difference smoothly, without events, so it does not chatter. Behind a pump, an OpeningPressure above the static head holds what gravity would push through the pump while it stands. IsOpen: its disc lifted (on above 5 %, off below 1 %)"
''' + MEDIUM + par("Real", "Kvs", "10.0", "m3/h", "Flow coefficient kVS, fully open") + par("Real", "Kv0", "0.000001", "m3/h", "Flow coefficient kV0, closed and against the flow (its leakage)")
+ par("Real", "OpeningPressure", "0.05", "bar", "Opening (cracking) pressure difference A to B: its spring; above a pump, more than the static head it is to hold")
+ par("Real", "OpeningBand", "0.05", "bar", "It opens fully this far above OpeningPressure (its spring's travel; 0.001 bar at least)")
+ port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True)
+ rout("IsOpen", "{{40, 90}, {60, 110}}", "", "Its disc lifted: on as it opens past 5 %, off once it is below 1 % again", boolean=True, rot=90)
+ rout("m_flow", "{{-60, 90}, {-40, 110}}", "kg/s", "Mass flow from A to B in kg/s", rot=90) + '''      Real Opening(unit = "%%") = 100*Fabelica.Internal.ramp((A.p - B.p - OpeningPressure*1e5)/max(OpeningBand*1e5, 100)) "Opening 0..100 %%: shut up to OpeningPressure and against the flow, fully open OpeningBand above it";
    protected
      %s resistance(redeclare package Medium = Medium, Kv = Kv0 + (Kvs - Kv0)*Opening/100);
    equation
      IsOpen = if Opening > 5 then true elseif Opening < 1 then false else pre(IsOpen);
      m_flow = A.m_flow;
      connect(A, resistance.port_a);
      connect(resistance.port_b, B);
      %s;
    end CheckValve;
''' % (KV, icon(poly(bowL, fill=state("IsOpen")), poly(bowR, fill=C), *stubs, line([(0, 0), (0, 22), (-15, 31), (15, 45), (-15, 59), (15, 73), (0, 82)]),
                text("{{-100, -45}, {100, -78}}", None, VALUE, 'String(m_flow, format = ".2f") + " kg/s"'), name("{{-150, -92}, {150, -130}}"))),
'''    model PressureReducer "Pressure reducing valve, self-acting: holds the pressure at its outlet B (absolute) at SetPressure by its own opening, a spring against the outlet's pressure; no drive, no signal needed. Closed at SetPressure and above, fully open at SetPressure - ProportionalBand and below, in proportion between: the more is drawn, the further the outlet falls below SetPressure, within the band; its Kvs limits what it passes. SetPressure: a signal, or, open, its value in the properties; PressureOut: its gauge. Closed, it leaks Kv0: with nothing drawn behind it, the outlet rises towards the inlet's pressure as far as that leak outweighs what is drawn"
''' + MEDIUM + par("Real", "Kvs", "10.0", "m3/h", "Flow coefficient kVS, fully open") + par("Real", "Kv0", "0.00000001", "m3/h", "Flow coefficient kV0, closed (its leakage): less than what its consumers leak, closed, or the outlet creeps up")
+ par("Real", "ProportionalBand", "0.5", "bar", "Fully open this far below SetPressure (0.001 bar at least): the outlet's fall from no flow to its full opening")
+ rin("SetPressure", "{{-10, 70}, {10, 90}}", "bar", "Outlet pressure it holds, absolute, in bar: a signal, or, open, its value in the properties", start="3", rot=-90)
+ port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True)
+ rout("PressureOut", "{{50, 70}, {70, 90}}", "bar", "Outlet pressure in bar, absolute: its gauge", rot=90) + '''      Real Opening(unit = "%%") = 100*Fabelica.Internal.ramp((SetPressure*1e5 - B.p)/max(ProportionalBand*1e5, 100)) "Opening 0..100 %%: closed at SetPressure, fully open ProportionalBand below it";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
    protected
      %s resistance(redeclare package Medium = Medium, Kv = Kv0 + (Kvs - Kv0)*Opening/100);
    equation
      PressureOut = B.p/1e5;
      connect(A, resistance.port_a);
      connect(resistance.port_b, B);
      %s;
    end PressureReducer;
''' % (KV, icon(poly(bowL, fill=state("Opening > 1")), poly(bowR, fill=state("Opening > 1")), *stubs, line([(0, 0), (0, 36)]),
                ell("{{-32, 52}, {32, 36}}"), line([(0, 52), (0, 55), (-9, 58), (9, 62), (-9, 66), (0, 69)]), line([(32, 44), (90, 44), (90, 0)]),
                text("{{-100, -45}, {100, -78}}", None, VALUE, 'String(PressureOut, format = ".2f") + " bar"'), name("{{-150, -92}, {150, -130}}"))),
])

# Pumps ------------------------------------------------------------------------------------------
parts["Pumps"] = ('"Pumps; their drives: Automation.Drives"', [
'''    model Pump "Pump: pressure rise quadratic in the mass flow, through ShutoffPressure and NominalPressure at NominalMassFlow, scaled by the speed squared; against the flow a check valve (Kv0)"
''' + MEDIUM + par("Real", "ShutoffPressure", "5.0", "bar", "Pressure rise at zero flow (the shut-off head), the whole of it: larger than NominalPressure, or the pressure rise would grow with the flow") + par("Real", "NominalPressure", "4.0", "bar", "Pressure rise at NominalMassFlow") + par("Real", "NominalMassFlow", "1.0", "kg/s", "Mass flow at the nominal point") + par("Real", "Kv0", "0.001", "m3/h", "Flow coefficient against the flow (a check valve)") + rin("Speed", "{{-10, 90}, {10, 110}}", "%", "Speed 0..100 % (from its drive's Y, above it)", start="0", rot=-90) + port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True) + '''      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      Real dP(unit = "bar") = (B.p - A.p)/1e5 "Pressure rise";
    protected
      Internal.PumpCurve curve(redeclare package Medium = Medium, n = Fabelica.Internal.lim(Speed/100, 0, 1), dp0 = ShutoffPressure*1e5, k = (ShutoffPressure - NominalPressure)*1e5/NominalMassFlow^2, k0 = 100/1000*(3600/Kv0)^2);
    equation
      assert(ShutoffPressure > NominalPressure, "ShutoffPressure, the pressure rise at zero flow, must be larger than NominalPressure: else the pump's pressure rise grows with its flow, and against a head it has no steady flow");
      connect(A, curve.port_a);
      connect(curve.port_b, B);
      %s;
    end Pump;
''' % icon(ell("{{-80, 80}, {80, -80}}", fill=state("abs(Speed) > 1")), line([(0, 80), (80, 0), (0, -80)]), line([(-100, 0), (-80, 0)]), line([(80, 0), (100, 0)]),
           text("{{-100, -85}, {100, -113}}", None, VALUE, 'String(Speed, format = ".0f") + " %"'), name("{{-150, -127}, {150, -165}}")),
'''    model DisplacementPump "Positive displacement pump (gear, piston, diaphragm, hose): its flow follows its speed, forwards (A to B) and with a negative Speed backwards; the pressure it works against takes its share (its slip), at StallPressure all of full speed's flow. A metering pump, a laboratory rig's gear pump"
''' + MEDIUM + par("Real", "NominalMassFlow", "1.0", "kg/s", "Mass flow at Speed 100 %, against no pressure") + par("Real", "StallPressure", "10.0", "bar", "Pressure rise that takes all of the flow at Speed 100 %: its slip grows with the pressure, linearly; above 0") + rin("Speed", "{{-10, 90}, {10, 110}}", "%", "Speed -100..100 %: forwards above 0, backwards below", start="0", rot=-90) + port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True) + '''      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      Real dP(unit = "bar") = (B.p - A.p)/1e5 "Pressure rise";
    protected
      Internal.DisplacementCurve curve(redeclare package Medium = Medium, n = Fabelica.Internal.lim(Speed/100, -1, 1), m0 = NominalMassFlow, r = StallPressure*1e5/NominalMassFlow);
    equation
      assert(StallPressure > 0 and NominalMassFlow > 0, "DisplacementPump: its NominalMassFlow and its StallPressure must be above 0");
      connect(A, curve.port_a);
      connect(curve.port_b, B);
      %s;
    end DisplacementPump;
''' % icon(ell("{{-80, 80}, {80, -80}}", fill=state("abs(Speed) > 1")), ell("{{-56, 28}, {0, -28}}"), ell("{{0, 28}, {56, -28}}"), line([(-100, 0), (-80, 0)]), line([(80, 0), (100, 0)]),
           text("{{-100, -85}, {100, -113}}", None, VALUE, 'String(Speed, format = ".0f") + " %"'), name("{{-150, -127}, {150, -165}}")),
])

# Tanks ------------------------------------------------------------------------------------------
parts["Vessels"] = ('"Tanks and drums, and what a tank carries: jackets and an agitator"', [
    'type TankPosition = enumeration(Vertically "Standing", Horizontally "Lying") "A tank\'s position";\n',
'''    model StorageTank "Storage tank, standing or lying (Position), open or closed over a gas cushion (Closed): ports N[i] at their heights (above the level a port only takes in, at the gas pressure: two such at one node with a valve's outlet share its flow whatever the height of their lines, so give each line a port of its own), measuring points M[i]; heat Q in kW; empty: no outflow, open and full: it spills"
''' + MEDIUM + par("Real", "Volume", "1.0", "m3", "Volume V") + par("Real", "ShellLength", "1.0", "m", "Height (standing) or length (lying)") + par("TankPosition", "Position", "TankPosition.Vertically", "", "Standing (Vertically) or lying (Horizontally: a horizontal cylinder)")
+ par("Boolean", "Closed", "false", "", "Closed: a gas cushion above the liquid, compressed as it fills") + par("Real", "PressureStart", "1.0", "bar", "Closed: the gas cushion's pressure at the start") + par("Integer", "NumberOfPorts", "1", "", "Number of ports N") + par("Integer", "NumberOfMeasuringPoints", "1", "", "Number of measuring points M")
+ par("Real", "PortHeights[NumberOfPorts]", "{(i - 1)*Height/NumberOfPorts for i in 1:NumberOfPorts}", "m", "Height of each port over the bottom")
+ par("Real", "MeasuringPointHeights[NumberOfMeasuringPoints]", "zeros(NumberOfMeasuringPoints)", "m", "Height of each measuring point over the bottom")
+ par("Real", "AmbientPressure", "1.0", "bar", "Ambient pressure") + par("Real", "LevelStart", "3.0", "%", "Initial level, of its inner height") + par("Real", "XStart[Medium.nX]", "Medium.reference_X", "kg/kg", "Initial mass fractions: a mixture's components (LiquidMixture: A, B, C, D, I)") + par("Real", "TemperatureStart", "20.0", "degC", "Initial temperature")
+ par("Real", "FreeboardPercent", "5", "%", "Part of the volume it does not fill: above, it spills") + par("Real", "HeelPercent", "0.5", "%", "Part of the volume that stays when it runs empty: no outflow below")
+ par("Real", "PortDiameter", "0", "mm", "Inner diameter of its ports, their loss the velocity head; 0: sized for its volume in 3 min at 2.5 m/s (a small tank emptied faster wants wider ones)")
+ '''      final parameter Real Height(unit = "m") = if Position == TankPosition.Horizontally then 2*sqrt(Volume/(3.14159265358979*ShellLength)) else ShellLength "Its inner height: a lying one's diameter";
      Real level(unit = "m") = vessel.level "Level L";
      Real p_gas(unit = "bar") = vessel.p_gas/1e5 "Pressure above the liquid: the gas cushion's (closed), the ambient (open)";
      Real X[Medium.nX](each unit = "kg/kg") = vessel.medium.X "Mass fractions of its liquid (a mixture's components)";
      Real V_liquid(unit = "m3") = vessel.V "Volume of its liquid";
      Real mXi_source[Medium.nXi](each unit = "kg/s") = zeros(Medium.nXi) "Substance sources within (a reactor's reaction)";
      Real Q_inner(unit = "kW") = 0 "Heat from within (a reactor's reaction) in kW";
      Real T(unit = "degC") = vessel.medium.T - 273.15 "Temperature T";
      Real overflow(unit = "kg/s") = spill.m_flow "Mass flow it spills";
      Modelica.Fluid.Interfaces.FluidPort_b N[NumberOfPorts](redeclare each package Medium = Medium) "Ports, at their heights" annotation(Placement(transformation(extent = {{-100, -90}, {-80, 90}})), __fabelica(along = "if Position == TankPosition.Horizontally then 0.5 + (PortHeights/Height - 0.5)*110/180 else PortHeights/Height"));
      Interfaces.MeasureOut M[NumberOfMeasuringPoints] "Measuring points, at their heights" annotation(Placement(transformation(extent = {{80, -90}, {100, 90}})), __fabelica(along = "if Position == TankPosition.Horizontally then 0.5 + (MeasuringPointHeights/Height - 0.5)*110/180 else MeasuringPointHeights/Height"));
''' + rin("Q", "{{-10, -120}, {10, -100}}", "kW", "Heat flow into the liquid in kW", start="0", rot=90) + '''    protected
      parameter Real dPort = if PortDiameter > 0 then PortDiameter/1000 else sqrt(4*Volume/(180*2.5*Modelica.Constants.pi)) "Its ports' diameter: PortDiameter, or its volume in 3 min at 2.5 m/s";
      parameter Real heights[NumberOfPorts + 1] = cat(1, PortHeights, {(1 - FreeboardPercent/100)*Height}) "The ports' and the spill's (rumoca: not in the record's modifier)";
      parameter Real diameters[NumberOfPorts + 1] = cat(1, fill(dPort, NumberOfPorts), {0.5*sqrt(Volume/ShellLength)}) "The ports'; the spill's wide, half the tank's width: what overflows, out";
      parameter Real level_min = max(1e-3, HeelPercent/100*Height);
      Internal.Vessel vessel(redeclare package Medium = Medium, horizontal = Position == TankPosition.Horizontally, closed = Closed, V_total = Volume, len = ShellLength, level_start = LevelStart/100*Height, T_start = TemperatureStart + 273.15, X_start = XStart, mXi_source = mXi_source, p_ambient = AmbientPressure*1e5, p_gas_start = PressureStart*1e5, nPorts = NumberOfPorts + 1, use_portsData = true, portsData(diameter = diameters, height = heights), use_HeatTransfer = true, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial);
      Internal.DryOutlet dry[NumberOfPorts](redeclare each package Medium = Medium) "Let out only while the tank is not empty";
      Modelica.Fluid.Valves.ValveLinear spill(redeclare package Medium = Medium, m_flow_nominal = 100, dp_nominal = 1e3) "Opens as the level passes the top";
      Modelica.Fluid.Sources.Boundary_pT ambient(redeclare package Medium = Medium, p = AmbientPressure*1e5, T = system.T_ambient, nPorts = 1) "Where it spills to";
      Modelica.Thermal.HeatTransfer.Sources.PrescribedHeatFlow heating;
      outer Modelica.Fluid.System system;
    equation
      for i in 1:NumberOfPorts loop
        connect(N[i], dry[i].port_a);
        connect(dry[i].port_b, vessel.ports[i]);
        dry[i].open = max(1e-9, min(1, (level - level_min)/level_min));
      end for;
      for i in 1:NumberOfMeasuringPoints loop
        M[i].L = level;
        M[i].p = p_gas + max(0, level - MeasuringPointHeights[i])*Medium.density(vessel.medium.state)*system.g/1e5;
        M[i].T = T;
        M[i].F = 0;
        M[i].D = Medium.density(vessel.medium.state);
        M[i].H = Height;
      end for;
      heating.Q_flow = (Q + Q_inner)*1000;
      connect(heating.port, vessel.heatPort);
      connect(vessel.ports[NumberOfPorts + 1], spill.port_a);
      connect(spill.port_b, ambient.ports[1]);
      // (a crack open below the top, 1e-6: closed, its port above the level leaves the block over
      // its pressure and flow singular, no Jacobian there for a steady state's search or a
      // linearization; it lets nothing through, the port above the level only takes in. A closed
      // tank's crack 1e-9: the same for its gas cushion, and below the ambient it draws in some
      // mg/s at most)
      spill.opening = if Closed then 1e-9 else max(1e-6, min(1, (level - heights[NumberOfPorts + 1])/(0.01*Height)));
      %s;
    end StorageTank;
''' % icon(vis(rect("DynamicSelect({{-80, -90}, {80, -30}}, {{-80, -90}, {80, -90 + 180*min(1, max(0, level/Height))}})", fill=CONTENT, line=CONTENT), STAND),
           vis(line([(-80, 100), (-80, -90), (80, -90), (80, 100)], thick="0.3"), STAND), vis(line([(-80, 100), (80, 100)], thick="0.3"), 'visible = DynamicSelect(false, Closed and Position == TankPosition.Vertically)'),
           vis(rect("DynamicSelect({{-75, -55}, {75, 0}}, {{-75, -55}, {75, -55 + 110*min(1, max(0, level/Height))}})", fill=CONTENT, line=CONTENT), LIE),
           vis(line([(-75, 55), (75, 55)], thick="0.3"), LIE), vis(line([(-75, -55), (75, -55)], thick="0.3"), LIE),
           vis(line(half_ellipse(-75, 0, 20, 55, left=True), thick="0.3"), LIE), vis(line(half_ellipse(75, 0, 20, 55, left=False), thick="0.3"), LIE),
           text("{{-80, 20}, {80, -20}}", None, VALUE, 'String(100*level/Height, format = ".0f") + " %"'),
           vis(text("{{-80, 92}, {80, 62}}", None, VALUE, 'String(p_gas, format = ".2f") + " bar"'), 'visible = DynamicSelect(false, Closed)'), name("{{-150, 150}, {150, 110}}")),
'''    model SteamDrum "Boiler drum for water and steam: closed, water and steam in equilibrium, level and pressure from mass and energy; N[1] the feed water at its bottom, N[2] the steam at its top; heat Q in kW (Modelica.Fluid DrumBoiler's evaporator)"
      replaceable package Medium = Modelica.Media.Water.StandardWater constrainedby Modelica.Media.Interfaces.PartialTwoPhaseMedium "Two-phase medium (set by the net's NetMedium)";
''' + par("Real", "Volume", "1.0", "m3", "Volume V") + par("Real", "ShellLength", "1.0", "m", "Height") + par("Real", "LevelStart", "50", "%", "Initial level, of the volume") + par("Real", "PressureStart", "1.0", "bar", "Initial pressure")
+ par("Real", "PortHeights[2]", "{0, ShellLength}", "m", "Height of its ports: the feed water at the bottom, the steam at the top")
+ '''      parameter Real m_D = 300*Volume "Mass of the drum metal in kg";
      parameter Real cp_D = 500 "Specific heat capacity of the drum metal in J/(kg.K)";
      Real p(unit = "bar") = evaporator.p/1e5 "Pressure";
      Real T(unit = "degC") = evaporator.T - 273.15 "Temperature (boiling)";
      Real level(unit = "m") = evaporator.V_l/Volume*ShellLength "Level";
      Modelica.Fluid.Interfaces.FluidPort_b N[2](redeclare each package Medium = Medium) "Feed water, steam" annotation(Placement(transformation(extent = {{-100, -90}, {-80, 90}})), __fabelica(along = "PortHeights/ShellLength"));
      Interfaces.MeasureOut M "Measuring point" annotation(Placement(transformation(extent = {{80, -10}, {100, 10}})));
''' + rin("Q", "{{-10, -120}, {10, -100}}", "kW", "Heat flow in kW", start="0", rot=90) + '''    protected
      Modelica.Fluid.Examples.DrumBoiler.BaseClasses.EquilibriumDrumBoiler evaporator(redeclare package Medium = Medium, m_D = m_D, cp_D = cp_D, V_t = Volume, V_l_start = LevelStart/100*Volume, p_start = PressureStart*1e5, energyDynamics = Modelica.Fluid.Types.Dynamics.FixedInitial, massDynamics = Modelica.Fluid.Types.Dynamics.FixedInitial) "(fixed initial values, as in Modelica.Fluid's DrumBoiler: free ones start from no water)";
      Modelica.Thermal.HeatTransfer.Sources.PrescribedHeatFlow heating;
    equation
      connect(N[1], evaporator.port_a);
      connect(evaporator.port_b, N[2]);
      heating.Q_flow = Q*1000;
      connect(heating.port, evaporator.heatPort);
      M.L = level;
      M.p = p;
      M.T = T;
      M.F = 0;
      M.D = evaporator.rho_l;
      M.H = ShellLength;
      %s;
    end SteamDrum;
''' % icon(rect("DynamicSelect({{-80, -80}, {80, -10}}, {{-80, -80}, {80, -80 + 140*min(1, max(0, level/ShellLength))}})", fill=CONTENT, line=CONTENT),
           rect("{{-80, 60}, {80, -80}}", pat="None"), poly(dome(0, 60, 25, 20)), line([(0, 80), (0, 95)]),
           text("{{-80, 45}, {80, 15}}", None, VALUE, 'String(p, format = ".1f") + " bar"'), name()),
])

# Measurements -----------------------------------------------------------------------------------
# (Unit: the units an indicator's PV and switching values can be in; (literal, its text,
# its value from the measuring point's m, bar, degC or kg/s))
def g(f): return "%.9g" % f
UNITS = {
    "Pressure": [("bar", "bar", "@"), ("mbar", "mbar", "@*1000"), ("Pa", "Pa", "@*1e5"), ("kPa", "kPa", "@*100"), ("MPa", "MPa", "@/10"), ("psi", "psi", "@*14.5037738"),
                 ("atm", "atm", "@/1.01325"), ("Torr", "Torr", "@*750.061683"), ("mmHg", "mmHg", "@*750.061683"), ("inHg", "inHg", "@*29.5299831"), ("inWC", "inWC", "@*401.865"), ("mWS", "mWS", "@*10.1971621")],
    "Temperature": [("degC", "°C", "@"), ("degF", "°F", "@*1.8 + 32"), ("K", "K", "@ + 273.15")],
    "Level": [("m", "m", "@"), ("mm", "mm", "@*1000"), ("ft", "ft", "@/0.3048"), ("inch", "in", "@/0.0254"), ("percent", "%", "100*@/max(Measure.H, 1e-9)")],
    "Flow": [("%s_%s" % (m, t), "%s/%s" % (mt, t), "@*%s%s" % (f, "" if t == "s" else "*" + g(k)))
             for m, mt, f in [("kg", "kg", "1"), ("g", "g", "1000"), ("t", "t", "0.001"), ("lb", "lb", "2.20462262"), ("m3", "m³", "1/max(Measure.D, 1e-9)"), ("l", "l", "1000/max(Measure.D, 1e-9)"), ("ml", "ml", "1e6/max(Measure.D, 1e-9)")]
             for t, k in [("s", 1), ("min", 60), ("h", 3600), ("d", 86400)]],
}
def unit_type(kind, what):
    return 'type %sUnit = enumeration(%s) "Unit of a %s indicator";\n' % (kind, ", ".join('%s "%s"' % (l, t) for l, t, _ in UNITS[kind]), what)
def chain(kind, f, last):
    """An if-expression over the indicator's Unit: f(literal, text, expr) for each, `last` else."""
    return "".join("if Unit == %sUnit.%s then %s else" % (kind, l, f(l, t, e)) + (" " if k < len(UNITS[kind]) - 1 else "") for k, (l, t, e) in enumerate(UNITS[kind])) + " " + last
def bubble(letters, shown, *more):
    """An instrument's bubble (ISA-5.1, DIN EN 62424): its letters above the line, its value below it."""
    return icon(ell("{{-55, 55}, {55, -55}}"), line([(-55, 0), (55, 0)]), text("{{-45, 42}, {45, 10}}", letters), text("{{-50, -8}, {50, -30}}", None, VALUE, shown), *more, name())
def indicator(cls, ica, what, kind, field):
    unit = UNITS[kind][0][0]
    value = chain(kind, lambda l, t, e: "(%s)" % e.replace("@", "Measure.%s" % field), "Measure.%s" % field)
    shown = 'String(PV, significantDigits = 4) + " " + (%s)' % chain(kind, lambda l, t, e: '"%s"' % t, '""')
    return ('''    model %s "%s indicator: the %s of its measuring point (Measure) as PV in its unit Unit, switches above and below"
''' % (cls, what.capitalize(), what) + par("String", "FunctionCode", '"%s"' % ica, "", "Its PCE task (DIN EN 62424)") + par("%sUnit" % kind, "Unit", "%sUnit.%s" % (kind, unit), "", "Unit of PV and the switching values")
+ par("Boolean", "UseUpperLimit", "false", "", "Switch above UpperLimit") + par("Real", "UpperLimit", "0.0", "", "Upper switching value, in Unit") + par("Boolean", "UseLowerLimit", "false", "", "Switch below LowerLimit") + par("Real", "LowerLimit", "0.0", "", "Lower switching value, in Unit")
+ par(PRIO, "Priority", PRIO + ".None", "", PRIORITY % ("Above or Below is on", "a box beside its bubble"))
+ '''      Interfaces.MeasureIn Measure "Its measuring point" annotation(Placement(transformation(origin = {0, -100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
''' + rout("PV", "{{100, 30}, {120, 50}}", "", "%s in Unit" % what.capitalize()) + rout("Above", "{{100, -10}, {120, 10}}", "", "Above UpperLimit", boolean=True) + rout("Below", "{{100, -50}, {120, -30}}", "", "Below LowerLimit", boolean=True) + '''    equation
      PV = %s;
      // (a side switched off without its relation: an indicator that only shows makes no events)
      Above = if UseUpperLimit then PV > UpperLimit else false;
      Below = if UseLowerLimit then PV < LowerLimit else false;
      %s;
    end %s;
''' % (value, bubble(ica, shown, alarm("{{42, 66}, {68, 42}}", by_priority("(Above or Below)", False), "(Above or Below) and Priority <> %s.None" % PRIO)), cls))
parts["Measurements"] = ('"Measuring points and indicators"', [
'''    model MeasuringPoint "Measuring point in a pipe: its Measure the mass flow (absolute, kg/s), the pressure at A (bar) and the temperature (degC)"
''' + MEDIUM + port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True) + '''      Interfaces.MeasureOut Measure "The flow, pressure and temperature" annotation(Placement(transformation(origin = {0, 40}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
    protected
      // ponytail: a mixture's composition its medium's reference one here
      Real h = noEvent(if A.m_flow >= 0 then inStream(A.h_outflow) else inStream(B.h_outflow)) "Specific enthalpy of what passes";
    equation
      A.m_flow + B.m_flow = 0;
      A.p = B.p;
      A.h_outflow = inStream(B.h_outflow);
      B.h_outflow = inStream(A.h_outflow);
      A.Xi_outflow = inStream(B.Xi_outflow);
      B.Xi_outflow = inStream(A.Xi_outflow);
      A.C_outflow = inStream(B.C_outflow);
      B.C_outflow = inStream(A.C_outflow);
      Measure.F = abs(A.m_flow);
      Measure.p = A.p/1e5;
      Measure.T = Medium.temperature(Medium.setState_phX(A.p, h, Medium.reference_X)) - 273.15;
      Measure.L = 0;
      Measure.D = Medium.density(Medium.setState_phX(A.p, h, Medium.reference_X));
      Measure.H = 0;
      %s;
    end MeasuringPoint;
''' % icon(line([(-100, 0), (100, 0)], color=FLUID, thick=FLUID_LINE), line([(0, 12), (0, 30)]), ell("{{-12, 12}, {12, -12}}"), name("{{-150, -20}, {150, -55}}")),
    unit_type("Level", "level"), unit_type("Pressure", "pressure"), unit_type("Temperature", "temperature"), unit_type("Flow", "flow"),
    indicator("LevelIndicator", "LI", "level", "Level", "L"),
    indicator("PressureIndicator", "PI", "pressure", "Pressure", "p"),
    indicator("TemperatureIndicator", "TI", "temperature", "Temperature", "T"),
    indicator("FlowIndicator", "FI", "flow", "Flow", "F"),
])

# HeatExchangers ----------------------------------------------------------------------------------
def heated_line(cls, desc, medium, kvs, heat_in, heat, ic):
    """A line's ideally mixed volume heated by a signal in kW (`heat`, declared by `heat_in`): the
    electric heater, the combustion chamber."""
    return ('    model %s "%s"\n' % (cls, desc) + medium + par("Real", "Volume", "0.1", "m3", "Volume")
            + par("Real", "Kvs", kvs, "m3/h", "Flow coefficient: from a pressure loss dp (Pa) at a mass flow m_flow (kg/s) and a density rho (kg/m3), 3600*m_flow/sqrt(rho*dp/100)")
            + par("Real", "TemperatureStart", "20.0", "degC", "Initial temperature") + par("Real", "PressureStart", "1.01325", "bar", "Initial pressure: in a gas line its line's (a liquid's follows at once)")
            + heat_in + port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True) + '''      Real T(unit = "degC") = volume.medium.T - 273.15 "Temperature in it and at its outlet";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      Real dP(unit = "bar") = (A.p - B.p)/1e5 "Pressure loss";
    protected
      Internal.KvResistance inlet(redeclare package Medium = Medium, Kv = Kvs);
      Modelica.Fluid.Vessels.ClosedVolume volume(redeclare package Medium = Medium, V = Volume, T_start = TemperatureStart + 273.15, p_start = PressureStart*1e5, nPorts = 2, use_portsData = false, use_HeatTransfer = true, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial);
      Modelica.Thermal.HeatTransfer.Sources.PrescribedHeatFlow heating;
    equation
      connect(A, inlet.port_a);
      connect(inlet.port_b, volume.ports[1]);
      connect(volume.ports[2], B);
      heating.Q_flow = %s*1000;
      connect(heating.port, volume.heatPort);
      %s;
    end %s;
''' % (heat, ic, cls))
parts["HeatExchangers"] = ('"Heat exchangers and heaters"', [
    'type FlowArrangement = enumeration(CounterFlow "Counter flow", ParallelFlow "Parallel flow") "How a heat exchanger\'s two sides run along each other";\n',
'''    model PlateHeatExchanger "Plate heat exchanger, discretized (HeatExchanger along its plate): product side P1 to P2, service side S1 to S2, each N ideally mixed cells; product cell i and the service cell beside it pass K times Area/N times the difference of their mean temperatures (of what flows in and out); counter or parallel flow; the temperature profile along the plate in TP and TS"
      replaceable package Medium_1 = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium of the product side (set by its net)";
      replaceable package Medium_2 = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium of the service side (set by its net)";
''' + par("Real", "Area", "10", "m2", "Exchange area") + par("Real", "K", "500", "W/(m2.K)", "Heat transfer coefficient") + par("FlowArrangement", "Arrangement", "FlowArrangement.CounterFlow", "", "Counter flow: S1, the service side's inlet, beside P2, the product side's outlet; parallel flow: beside P1") + par("Integer", "N", "20", "", "Number of cells per side along the plate (enough: K*Area/N well below a side's m_flow*cp)") + par("Real", "ProductKvs", "100", "m3/h", "Flow coefficient of the product side") + par("Real", "ServiceKvs", "100", "m3/h", "Flow coefficient of the service side") + par("Real", "ProductVolume", "0.01", "m3", "Holdup of the product side") + par("Real", "ServiceVolume", "0.01", "m3", "Holdup of the service side") + par("Real", "TemperatureStart", "20.0", "degC", "Initial temperature of both sides") + '''      Real TP[N + 1](each unit = "degC") = {sideP.Tn[k] - 273.15 for k in 1:N + 1} "Temperatures of the product side along the plate, TP[k] at (k - 1)/N of it: TP[1] at P1, TP[N + 1] at P2";
      Real TS[N + 1](each unit = "degC") = {(if Arrangement == FlowArrangement.CounterFlow then sideS.Tn[N + 2 - k] else sideS.Tn[k]) - 273.15 for k in 1:N + 1} "Temperatures of the service side along the plate, each beside TP's";
      Real Q(unit = "kW") = sum(sideP.Q_flow)/1000 "Heat flow from the service side to the product side";
      Modelica.Fluid.Interfaces.FluidPort_a P1(redeclare package Medium = Medium_1) "Product in" annotation(Placement(transformation(extent = {{-110, 30}, {-90, 50}})));
      Modelica.Fluid.Interfaces.FluidPort_b P2(redeclare package Medium = Medium_1) "Product out" annotation(Placement(transformation(extent = {{90, 30}, {110, 50}})));
      Modelica.Fluid.Interfaces.FluidPort_a S1(redeclare package Medium = Medium_2) "Service in" annotation(Placement(transformation(extent = {{90, -50}, {110, -30}})));
      Modelica.Fluid.Interfaces.FluidPort_b S2(redeclare package Medium = Medium_2) "Service out" annotation(Placement(transformation(extent = {{-110, -50}, {-90, -30}})));
    protected
      Internal.HeatExchangerChannel sideP(redeclare package Medium = Medium_1, N = N, V = ProductVolume, T_start = TemperatureStart + 273.15, Kv = ProductKvs, G = K*Area/N);
      Internal.HeatExchangerChannel sideS(redeclare package Medium = Medium_2, N = N, V = ServiceVolume, T_start = TemperatureStart + 273.15, Kv = ServiceKvs, G = K*Area/N);
    equation
      connect(P1, sideP.port_a);
      connect(sideP.port_b, P2);
      connect(S1, sideS.port_a);
      connect(sideS.port_b, S2);
      sideP.Q_flow = {K*Area/N*((if Arrangement == FlowArrangement.CounterFlow then sideS.Tm[N + 1 - i] else sideS.Tm[i]) - sideP.Tm[i]) for i in 1:N};
      sideS.Q_flow = {-(if Arrangement == FlowArrangement.CounterFlow then sideP.Q_flow[N + 1 - i] else sideP.Q_flow[i]) for i in 1:N};
      %s;
    end PlateHeatExchanger;
''' % icon(rect("{{-80, 60}, {80, -60}}"), *[line([(x, 52), (x, -52)]) for x in (-48, -24, 0, 24, 48)],
           line([(-100, 40), (-80, 40)]), line([(80, 40), (100, 40)]), line([(-100, -40), (-80, -40)]), line([(80, -40), (100, -40)]),
           line([(-80, 40), (80, 40)]), poly([(58, 48), (74, 40), (58, 32), (58, 48)], fill=C),
           line([(-80, -40), (80, -40)]),
           vis(poly([(-58, -32), (-74, -40), (-58, -48), (-58, -32)], fill=C), 'visible = DynamicSelect(true, Arrangement == FlowArrangement.CounterFlow)'),
           vis(poly([(58, -32), (74, -40), (58, -48), (58, -32)], fill=C), 'visible = DynamicSelect(false, Arrangement == FlowArrangement.ParallelFlow)'),
           text("{{-100, -70}, {100, -105}}", None, VALUE, 'String(Q, format = ".1f") + " kW"'), name("{{-150, 115}, {150, 75}}")),
'''    model HeatExchanger "Heat exchanger: product side P1 to P2, service side S1 to S2, heat flow K times Area times their temperature difference; two ideally mixed volumes"
      replaceable package Medium_1 = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium of the product side (set by its net)";
      replaceable package Medium_2 = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium of the service side (set by its net)";
''' + par("Real", "Area", "10", "m2", "Exchange area") + par("Real", "K", "500", "W/(m2.K)", "Heat transfer coefficient") + par("Real", "ProductKvs", "100", "m3/h", "Flow coefficient of the product side") + par("Real", "ServiceKvs", "100", "m3/h", "Flow coefficient of the service side") + par("Real", "TemperatureStart", "20.0", "degC", "Initial temperature of both sides") + '''      Real TP(unit = "degC") = sideP.medium.T - 273.15 "Temperature of the product side";
      Real TS(unit = "degC") = sideS.medium.T - 273.15 "Temperature of the service side";
      Real Q(unit = "kW") = wall.Q_flow/1000 "Heat flow from the service side to the product side";
      Modelica.Fluid.Interfaces.FluidPort_a P1(redeclare package Medium = Medium_1) "Product in" annotation(Placement(transformation(extent = {{-110, 30}, {-90, 50}})));
      Modelica.Fluid.Interfaces.FluidPort_b P2(redeclare package Medium = Medium_1) "Product out" annotation(Placement(transformation(extent = {{90, 30}, {110, 50}})));
      Modelica.Fluid.Interfaces.FluidPort_a S1(redeclare package Medium = Medium_2) "Service in" annotation(Placement(transformation(extent = {{90, -50}, {110, -30}})));
      Modelica.Fluid.Interfaces.FluidPort_b S2(redeclare package Medium = Medium_2) "Service out" annotation(Placement(transformation(extent = {{-110, -50}, {-90, -30}})));
    protected
      Internal.KvResistance inP(redeclare package Medium = Medium_1, Kv = ProductKvs);
      Internal.KvResistance inS(redeclare package Medium = Medium_2, Kv = ServiceKvs);
      Modelica.Fluid.Vessels.ClosedVolume sideP(redeclare package Medium = Medium_1, V = 0.01, T_start = TemperatureStart + 273.15, nPorts = 2, use_portsData = false, use_HeatTransfer = true, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial);
      Modelica.Fluid.Vessels.ClosedVolume sideS(redeclare package Medium = Medium_2, V = 0.01, T_start = TemperatureStart + 273.15, nPorts = 2, use_portsData = false, use_HeatTransfer = true, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial);
      Modelica.Thermal.HeatTransfer.Components.ThermalConductor wall(G = K*Area);
    equation
      connect(P1, inP.port_a);
      connect(inP.port_b, sideP.ports[1]);
      connect(sideP.ports[2], P2);
      connect(S1, inS.port_a);
      connect(inS.port_b, sideS.ports[1]);
      connect(sideS.ports[2], S2);
      connect(sideS.heatPort, wall.port_a);
      connect(wall.port_b, sideP.heatPort);
      %s;
    end HeatExchanger;
''' % icon(ell("{{-75, 75}, {75, -75}}"), line([(-100, 40), (-55, 40), (-35, -35), (-10, 40), (15, -35), (40, 40), (55, 40), (100, 40)]), line([(-100, -40), (-66, -40)]), line([(66, -40), (100, -40)]),
           text("{{-100, -80}, {100, -115}}", None, VALUE, 'String(Q, format = ".1f") + " kW"'), name("{{-150, 125}, {150, 85}}")),
heated_line("ElectricHeater", "Electric heater in a line: its power Power in kW all into the medium (negative: cooling); an ideally mixed volume", MEDIUM, "360",
            rin("Power", "{{-10, 90}, {10, 110}}", "kW", "Electric power in kW", start="0", rot=-90), "Power",
            icon(rect("{{-90, 50}, {90, -50}}"), line([(-70, 0), (-50, 35), (-20, -35), (10, 35), (40, -35), (70, 0)], color="DynamicSelect(%s, if Power > 0.001 then %s else %s)" % (C, C, OFF)), line([(-100, 0), (-90, 0)]), line([(90, 0), (100, 0)]),
                 text("{{-100, -60}, {100, -95}}", None, VALUE, 'String(Power, format = ".1f") + " kW"'), name("{{-150, 140}, {150, 100}}"))),
])

# Thermal ----------------------------------------------------------------------------------------
# Heat as signals, in plant units: a heat flow in kW to a part's Q (a tank's, a room's, a wall's
# Q_In, a heater's Power), a temperature from a measuring point or an input in degC. Each state
# starts at a parameter's value, not at a plant's temperature (rumoca: an initial equation that ties
# a state to a plant's temperature takes the plant's start value away, a reinit at the start does
# not run; and a value taken at initial() is taken again when a run goes on from a snapshot, which
# restores only the states)
HOT = "{252, 165, 165}"
def up_arrow(x, y0, y1, color=C):
    return [line([(x, y0), (x, y1 - 12)], color=color, thick="0.5"), poly([(x, y1), (x - 7, y1 - 14), (x + 7, y1 - 14), (x, y1)], fill=color, line=color)]
def down_arrow(x, y0, y1, color=C):
    return [line([(x, y0), (x, y1 + 12)], color=color, thick="0.5"), poly([(x, y1), (x - 7, y1 + 14), (x + 7, y1 + 14), (x, y1)], fill=color, line=color)]
M_TOP = '''      Interfaces.MeasureIn M "%s" annotation(Placement(transformation(origin = {-40, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
'''
HOUSE = [(-70, -80), (-70, 30), (0, 85), (70, 30), (70, -80), (-70, -80)]
FLAME_R = [(-55, 0), (-50, 14), (-36, 24), (-16, 22), (0, 13), (16, 17), (55, 0), (16, -17), (0, -13), (-16, -22), (-36, -24), (-50, -14), (-55, 0)]
parts["Thermal"] = ('"Heat losses, a vessel\'s wall, radiators, rooms, buffer tanks, a heat pump, a combined heat and power unit, a water-heated stove and a combustion chamber: heat flows in kW as signals, to a part\'s Q; temperatures from a measuring point or an input"', [
'''    model HeatLoss "Heat loss to the surroundings of a vessel, its wall or a line: Q = Q_In - UA*(T - TAmbient) in kW, T from its measuring point M; the loss takes Q below Q_In while T is above TAmbient. Q to a tank's Q, a WallCapacity's Q_In or an ElectricHeater's Power (a line's: a LongPipe loses its own); Q_In passes a jacket's or a heater's heat on, so that both reach one Q. TAmbient from a signal, or, open, its value in the properties"
''' + par("Real", "UA", "5.0", "W/K", "Heat transfer coefficient times area to the surroundings, in W/K: an insulation's conductivity times its area over its thickness (50 mm of mineral wool, 0.04 W/(m.K), on 4 m2: 3.2 W/K)")
+ M_TOP % "Measuring point of what loses the heat: a tank's, a wall's (MW), a line's"
+ rout("Q", "{{30, 90}, {50, 110}}", "kW", "Heat flow in kW, Q_In less the loss (to a tank's Q, a wall's Q_In)", rot=90)
+ rin("Q_In", "{{-120, -10}, {-100, 10}}", "kW", "Heat passed on to Q in kW: a jacket's, a heater's", start="0")
+ rin("TAmbient", "{{100, -10}, {120, 10}}", "degC", "Temperature of the surroundings in degC: a signal, or, open, its value in the properties", start="20", rot=180)
+ '''      Real Loss(unit = "kW") = UA/1000*(M.T - TAmbient) "The loss in kW, positive while warmer than the surroundings";
    equation
      Q = Q_In - Loss;
      %s;
    end HeatLoss;
''' % icon(rect("{{-80, 48}, {80, 40}}", fill=C), rect("{{-80, 40}, {80, 12}}", fill=STEEL), line([(-80 + 10 * k, 40 if k % 2 else 12) for k in range(17)]),
           *[g for x in (-50, 0, 50) for g in down_arrow(x, 6, -40)],
           text("{{-100, -45}, {100, -75}}", None, VALUE, 'String(Loss, format = ".2f") + " kW"'), name("{{-150, -80}, {150, -115}}")),
'''    model WallCapacity "Heat capacity of a vessel's wall between a jacket and the contents: the wall takes Q_In (a jacket's heat, a HeatLoss's) and gives UA_inner*(T - T contents) to the contents (Q, to the tank's Q), so the heat reaches them later: Mass*cp*dT/dt = Q_In - Q. It starts at TemperatureStart: set it as the tank's. MW is the contents' measuring point (M) with the wall's temperature, for a jacket's or a HeatLoss's M"
''' + par("Real", "Mass", "200", "kg", "Mass of the wall (with a jacket: of the wall between it and the contents)") + par("Real", "cp", "0.5", "kJ/(kg.K)", "Specific heat capacity of the wall (steel 0.5, glass 0.8)")
+ par("Real", "UA_inner", "1000", "W/K", "Heat transfer coefficient times area from the wall to the contents, in W/K")
+ par("Real", "TemperatureStart", "20.0", "degC", "Temperature at the start: as the tank's (its TemperatureStart)")
+ M_TOP % "The contents' measuring point (the tank's)"
+ '''      Interfaces.MeasureOut MW "The contents' measuring point with the wall's temperature: for a jacket's or a HeatLoss's M" annotation(Placement(transformation(origin = {-40, -100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
''' + rout("Q", "{{30, 90}, {50, 110}}", "kW", "Heat flow to the contents in kW (to the tank's Q)", rot=90)
+ rin("Q_In", "{{30, -110}, {50, -90}}", "kW", "Heat into the wall in kW: a jacket's Q, a HeatLoss's (negative: a loss)", start="0", rot=90)
+ '''      Real T(unit = "degC", start = TemperatureStart) "The wall's temperature";
    equation
      // (its state T started from its start value, not fixed: a snapshot's value restores it)
      Mass*cp*der(T) = Q_In - Q;
      Q = UA_inner/1000*(T - M.T);
      MW.T = T;
      MW.L = M.L;
      MW.p = M.p;
      MW.F = M.F;
      MW.D = M.D;
      MW.H = M.H;
      %s;
    end WallCapacity;
''' % icon(rect("{{-80, 22}, {80, -22}}", fill=STEEL), *[line([(x, -22), (x + 20, 22)]) for x in range(-80, 61, 20)],
           *up_arrow(0, -80, -24), *up_arrow(0, 26, 72), text("{{8, 62}, {100, 32}}", None, VALUE, 'String(T, format = ".1f") + " °C"'), name("{{-100, 62}, {-8, 32}}")),
'''    model Radiator "Radiator in a water line, A to B (Kvs): its water in Cells ideally mixed cells in a row, upwind either way; each gives the room Qn/Cells*(dT/dTr)^n, EN 442's law on its own excess dT over the room (TRoom; below it, it takes heat from the room). dTr such that it gives Qn at 75/65/20 degC at its nominal flow, Qn over 10 K (as Cells grows, 49.8 K, EN 442's logarithmic mean); Q in kW to a room's Q. Its heat follows its water, with the flow either way or none"
''' + MEDIUM + par("Real", "Qn", "2.0", "kW", "Nominal heat output, at 75/65/20 degC (supply, return, room: EN 442)") + par("Real", "n", "1.3", "", "Radiator exponent (EN 442): panel radiators 1.25 to 1.35, convectors up to 1.5")
+ par("Integer", "Cells", "4", "", "Number of cells along it (3 to 5)") + par("Real", "Volume", "0.01", "m3", "Its water content") + par("Real", "Kvs", "2.0", "m3/h", "Flow coefficient") + par("Real", "TemperatureStart", "20.0", "degC", "Temperature of its water at the start")
+ rin("TRoom", "{{30, 90}, {50, 110}}", "degC", "Temperature of the room in degC (a Room's T)", start="20", rot=-90) + port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True)
+ rout("Q", "{{-50, 90}, {-30, 110}}", "kW", "Heat flow to the room in kW (to its Q)", rot=90)
+ '''      Real TCells[Cells](each unit = "degC") = {water.Tn[i + 1] - 273.15 for i in 1:Cells} "Temperatures of its cells, from A to B";
      Real T(unit = "degC") = noEvent(if m_flow >= 0 then TCells[Cells] else TCells[1]) "Temperature of the water leaving it: the return's";
      Real TSupply(unit = "degC") = water.Tn[1] - 273.15 "Temperature of what flows in at A";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
    protected
      parameter Real dTr(unit = "K") = Internal.radiatorExcess(Cells, n) "A cell's reference excess: Cells cells give Qn at 75/65/20 degC";
      Real Qc[Cells](each unit = "kW") "Each cell's heat to the room (its slope 0 at the room's temperature: n above 1)";
      Internal.HeatExchangerChannel water(redeclare package Medium = Medium, N = Cells, V = Volume, T_start = TemperatureStart + 273.15, Kv = Kvs, G = 0, Q_flow = -1000*Qc);
    equation
      connect(A, water.port_a);
      connect(water.port_b, B);
      // (the number of cells is Cells, not N: rumoca applies a modifier of n, the exponent, to an N
      // as well)
      for i in 1:Cells loop
        Qc[i] = Qn/Cells*noEvent(if TCells[i] >= TRoom then ((TCells[i] - TRoom)/dTr)^n else -((TRoom - TCells[i])/dTr)^n);
      end for;
      Q = sum(Qc);
      %s;
    end Radiator;
''' % icon(*['Rectangle(extent = {{%s, 45}, {%s, -45}}, radius = 6, lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)' % (x - 8, x + 8, C, state("Q > 0.01")) for x in range(-66, 67, 22)],
           line([(-100, 0), (-74, 0)]), line([(74, 0), (100, 0)]), line([(-66, 38), (66, 38)]), line([(-66, -38), (66, -38)]),
           text("{{-100, -52}, {100, -85}}", None, VALUE, 'String(Q, format = ".2f") + " kW"'), name("{{-150, -90}, {150, -125}}")),
'''    model Room "Room or building zone, lumped: one temperature T, C*dT/dt = Q + QGains - UA*(T - TOutside); T in degC out, and as a measuring point M (for a TemperatureIndicator). At rest T = TOutside + (Q + QGains)/UA; it gets there with the time constant C/UA"
''' + par("Real", "C", "2000", "kJ/K", "Heat capacity: the air's, the furniture's, the walls' inner layers (some 50 to 100 kJ/K a m2 of floor)") + par("Real", "UA", "150", "W/K", "Loss coefficient to the outside, transmission and ventilation, in W/K")
+ par("Real", "TemperatureStart", "20.0", "degC", "Temperature at the start")
+ rin("Q", "{{-120, 30}, {-100, 50}}", "kW", "Heating in kW: a radiator's Q", start="0") + rin("QGains", "{{-120, -50}, {-100, -30}}", "kW", "Internal gains in kW: people, devices, the sun", start="0")
+ rin("TOutside", "{{-10, 100}, {10, 120}}", "degC", "Outside temperature in degC", start="0", rot=-90)
+ rout("T", "{{100, 30}, {120, 50}}", "degC", "Its temperature in degC").replace('(unit = "degC")', '(unit = "degC", start = TemperatureStart)')
+ '''      Interfaces.MeasureOut M "Its measuring point: its temperature" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));
    equation
      // (its state T started from its start value, not fixed: a snapshot's value restores it)
      C*der(T) = Q + QGains - UA/1000*(T - TOutside);
      M.T = T;
      M.L = 0;
      M.p = 1.01325;
      M.F = 0;
      M.D = 1.2;
      M.H = 0;
      %s;
    end Room;
''' % icon(poly(HOUSE), rect("{{-15, -80}, {15, -35}}"), text("{{-60, 18}, {60, -22}}", None, VALUE, 'String(T, format = ".1f") + " °C"'), name("{{-150, -85}, {150, -120}}")),
'''    model BufferTank "Buffer tank, stratified: its water in Cells ideally mixed layers from A (bottom) to B (top), upwind either way: what is charged at B pushes the coldest water out at A, what is drawn at B leaves from the top (plug flow); a layer warmer than the one above it passes heat to it through MixingConductance (buoyancy); each layer loses UA/Cells to TAmbient; Heater (an electric heating rod, kW) heats the layer at HeaterHeight. TTop and TBottom out, every layer's temperature in T"
''' + MEDIUM + par("Real", "Volume", "0.5", "m3", "Its water content") + par("Integer", "Cells", "10", "", "Number of layers (10 to 20)")
+ par("Real", "UA", "2.5", "W/K", "Loss coefficient to the surroundings, all of it, in W/K (500 l under 100 mm of insulation: some 2 to 3 W/K)")
+ par("Real", "MixingConductance", "500", "W/K", "Buoyancy: heat conductance from a layer to the one above it while it is the warmer, in W/K")
+ par("Real", "HeaterHeight", "50", "%", "Height of the heating rod, in % of the tank's from the bottom: its layer")
+ par("Real", "Kvs", "50", "m3/h", "Flow coefficient of its connections (large: hardly a pressure loss)")
+ par("Real", "TemperatureStart", "40.0", "degC", "Temperature of its water at the start")
+ port("A", "{{-10, -110}, {10, -90}}", desc="Bottom") + port("B", "{{-10, 90}, {10, 110}}", b=True, desc="Top")
+ rin("Heater", "{{-120, -10}, {-100, 10}}", "kW", "Electric heating rod in kW", start="0")
+ rin("TAmbient", "{{100, -10}, {120, 10}}", "degC", "Temperature of the surroundings in degC", start="20", rot=180)
+ rout("TTop", "{{100, 50}, {120, 70}}", "degC", "Temperature of the top layer in degC") + rout("TBottom", "{{100, -70}, {120, -50}}", "degC", "Temperature of the bottom layer in degC")
+ '''      Real T[Cells](each unit = "degC") = {water.Tn[i + 1] - 273.15 for i in 1:Cells} "Temperatures of its layers, from the bottom (A) to the top (B)";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A (bottom) to B (top)";
      Real Energy(unit = "kWh") = sum(T)/Cells*Volume*4.18*1000/3600 "Heat held above 0 degC, in kWh (water's 4.18 kJ/(kg.K))";
    protected
      Real Qw[Cells](each unit = "W") "Heat into each layer";
      Internal.HeatExchangerChannel water(redeclare package Medium = Medium, N = Cells, V = Volume, T_start = TemperatureStart + 273.15, Kv = Kvs, G = 0, Q_flow = Qw);
    equation
      connect(A, water.port_a);
      connect(water.port_b, B);
      for i in 1:Cells loop
        Qw[i] = -UA/Cells*(T[i] - TAmbient) + (if max(0, min(HeaterHeight, 99.9))/100*Cells >= i - 1 and max(0, min(HeaterHeight, 99.9))/100*Cells < i then 1000*Heater else 0)
          + (if i > 1 then MixingConductance*noEvent(max(T[i - 1] - T[i], 0)) else 0) - (if i < Cells then MixingConductance*noEvent(max(T[i] - T[i + 1], 0)) else 0);
      end for;
      TTop = T[Cells];
      TBottom = T[1];
      %s;
    end BufferTank;
''' % icon('Rectangle(extent = {{-45, 85}, {45, -85}}, radius = 25, lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)' % (C, W),
           'Rectangle(extent = {{-43, 83}, {43, 0}}, radius = 23, lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)' % (CONTENT, CONTENT),
           'Rectangle(extent = {{-43, 0}, {43, -83}}, radius = 23, lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)' % (CONTENT, CONTENT),
           'Rectangle(extent = {{-43, 20}, {43, -20}}, lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)' % (CONTENT, CONTENT),
           text("{{-42, 62}, {42, 34}}", None, VALUE, 'String(TTop, format = ".0f") + " °C"'), text("{{-42, -34}, {42, -62}}", None, VALUE, 'String(TBottom, format = ".0f") + " °C"'),
           name("{{50, 100}, {200, 70}}")),
'''    model CombinedHeatPower "Combined heat and power unit (an engine and its generator), phenomenological: while Run it burns fuel at Load (MinLoad to 100 %) of FuelPower, rising slowly from a start (RampTime: the cold engine spared) and falling at once; ElectricPower and ThermalPower at full load, in proportion to the fuel below it, the rest the exhaust's and the casing's. The heat warms the engine (EngineCapacity); its cooling thermostat (ThermostatTemperature, open over 10 K above it) passes it through the plate heat exchanger (UA) to the heating water in its line, A (return) to B (supply), Volume of it. It stops (Running 0) while its return is above MaxReturnTemperature or the engine above MaxEngineTemperature, until both are 5 K below; stopped, the hot engine still warms the water flowing through"
''' + MEDIUM + par("Real", "ElectricPower", "5.0", "kW", "Electric power at full load") + par("Real", "ThermalPower", "9.5", "kW", "Heat to the heating water at full load")
+ par("Real", "FuelPower", "17.0", "kW", "The fuel's heat (lower heating value) at full load")
+ par("Real", "FuelHeatingValue", "10.0", "kWh/l", "Lower heating value of the fuel, for FuelFlow (heating oil some 10 kWh/l)")
+ par("Real", "MinLoad", "50", "%", "Lowest load it modulates down to") + par("Real", "RampTime", "600", "s", "Time from a start to full load (95 %)")
+ par("Real", "EngineCapacity", "100", "kJ/K", "Heat capacity of the engine and its cooling water (an engine of 150 kg with 10 l of coolant: some 100 kJ/K)")
+ par("Real", "ThermostatTemperature", "80", "degC", "Cooling thermostat: starts to open, fully open 10 K above")
+ par("Real", "UA", "1.0", "kW/K", "Plate heat exchanger from the engine's cooling water to the heating water, in kW/K")
+ par("Real", "LossUA", "10", "W/K", "The engine's loss to its room (TAmbient 20 degC) while it is hot")
+ par("Real", "MaxReturnTemperature", "60", "degC", "Highest return: above it the unit stops") + par("Real", "MaxEngineTemperature", "98", "degC", "Highest engine temperature: above it the unit stops")
+ par("Real", "Volume", "0.005", "m3", "Its heating water") + par("Real", "Kvs", "4.0", "m3/h", "Flow coefficient of its heating water line")
+ par("Real", "TemperatureStart", "20.0", "degC", "Temperature of the engine and its water at the start")
+ port("A", "{{-110, -10}, {-90, 10}}", desc="Return") + port("B", "{{90, -10}, {110, 10}}", b=True, desc="Supply")
+ rin("Run", "{{-70, 100}, {-50, 120}}", "", "Run: start and keep running (while not stopped by its own protection)", boolean=True, rot=-90)
+ rin("Load", "{{-10, 100}, {10, 120}}", "%", "Load in % (held between MinLoad and 100 %)", start="100", rot=-90)
+ rout("Running", "{{100, 50}, {120, 70}}", "", "Running: Run and not stopped by its protection", boolean=True)
+ rout("P", "{{-70, -110}, {-50, -90}}", "kW", "Electric power in kW", rot=-90) + rout("Q", "{{-10, -110}, {10, -90}}", "kW", "Heat to the heating water in kW", rot=-90)
+ rout("Fuel", "{{50, -110}, {70, -90}}", "kW", "The fuel's heat in kW", rot=-90)
+ '''      Real TEngine(unit = "degC", start = TemperatureStart) "Temperature of the engine and its cooling water";
      Real Rate(start = 0) "Its load as it runs, 0..1 of full load";
      Real FuelFlow(unit = "l/h") = Fuel/FuelHeatingValue "Fuel in l/h";
      Real TReturn(unit = "degC") = water.Tn[1] - 273.15 "Temperature of what flows in at A";
      Real T(unit = "degC") = water.Tn[3] - 273.15 "Temperature at its outlet B: the supply's";
      Real Opening = Fabelica.Internal.lim((TEngine - ThermostatTemperature)/10, 0, 1) "The thermostat's opening, 0..1";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
    protected
      Real target "Load it goes to, 0..1";
      Modelica.Blocks.Logical.Hysteresis protection(uLow = -5, uHigh = 0, pre_y_start = false) "Its protection: on above a limit, off 5 K below both";
      Internal.HeatExchangerChannel water(redeclare package Medium = Medium, N = 2, V = Volume, T_start = TemperatureStart + 273.15, Kv = Kvs, G = 0, Q_flow = {500*Q, 500*Q});
    equation
      connect(A, water.port_a);
      connect(water.port_b, B);
      protection.u = max(TReturn - MaxReturnTemperature, TEngine - MaxEngineTemperature);
      Running = Run and not protection.y;
      target = if Running then Fabelica.Internal.lim(Load, MinLoad, 100)/100 else 0;
      // (up as a first order lag reaching 95 %% in RampTime; down within seconds: the fuel is cut)
      der(Rate) = (target - Rate)/noEvent(if target > Rate then max(RampTime/3, 0.01) else 2);
      Fuel = FuelPower*Rate;
      P = ElectricPower*Rate;
      // (its loss at a running temperature, 5 K above the thermostat, made good: ThermalPower reaches the water)
      EngineCapacity*der(TEngine) = (ThermalPower + LossUA/1000*(ThermostatTemperature - 15))*Rate - Q - LossUA/1000*(TEngine - 20);
      Q = UA*Opening*(TEngine - (water.Tn[2] + water.Tn[3])/2 + 273.15);
      %s;
    end CombinedHeatPower;
''' % icon(rect("{{-90, 70}, {90, -70}}"), rect("{{-75, 45}, {10, -45}}", fill=state("Running")),
           *[line([(x, 45), (x, 55)]) for x in (-60, -40, -20, -5)], 'Ellipse(extent = {{20, 35}, {80, -35}}, lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)' % (C, W),
           text("{{25, 25}, {75, -25}}", "G"), line([(10, 0), (20, 0)]),
           text("{{-88, -48}, {88, -68}}", None, VALUE, 'String(P, format = ".1f") + " kWel  " + String(Q, format = ".1f") + " kWth"'), name("{{-150, -75}, {150, -105}}")),
'''    model WoodStove "Water-heated log stove, phenomenological: while Fire burns it gives NominalPower times Power (%: its air) to its body, the fire rising within TIgnition and dying down within TBurnout once Fire goes off (the embers); the body (BodyCapacity, its steel and fire bricks) gives the room UARoom*(TBody - TRoom) and the water jacket UAWater*(TBody - its water), which flows from A (return) to B (supply), Volume of it. Both coefficients such that at nominal power the body is at BodyTemperature and the water at 60 degC gets WaterPower: without flow the jacket's water heats up (above 100 degC the safety valve's business: not modelled)"
''' + MEDIUM + par("Real", "NominalPower", "10.0", "kW", "Its nominal heat output, room and water together")
+ par("Real", "WaterPower", "6.0", "kW", "Its water jacket's share at nominal power, the water at 60 degC")
+ par("Real", "BodyTemperature", "250", "degC", "Temperature of its body at nominal power")
+ par("Real", "BodyCapacity", "130", "kJ/K", "Heat capacity of its body: steel and fire bricks (120 kg of steel, 80 kg of bricks: some 130 kJ/K)")
+ par("Real", "TIgnition", "600", "s", "Time for the fire to get going (63 %)") + par("Real", "TBurnout", "1800", "s", "Time for it to die down once Fire is off (63 %): the embers")
+ par("Real", "Volume", "0.01", "m3", "Water in its jacket") + par("Real", "Kvs", "3.0", "m3/h", "Flow coefficient of its water jacket")
+ par("Real", "TemperatureStart", "20.0", "degC", "Temperature of its body and water at the start")
+ port("A", "{{-110, -50}, {-90, -30}}", desc="Return") + port("B", "{{90, -50}, {110, -30}}", b=True, desc="Supply")
+ rin("Fire", "{{-70, 100}, {-50, 120}}", "", "Fire: lit and fed with wood", boolean=True, rot=-90)
+ rin("Power", "{{-10, 100}, {10, 120}}", "%", "Burning rate in % of nominal (its air)", start="100", rot=-90)
+ rin("TRoom", "{{50, 100}, {70, 120}}", "degC", "Temperature of the room in degC (a Room's T)", start="20", rot=-90)
+ rout("QRoom", "{{-50, -110}, {-30, -90}}", "kW", "Heat to the room in kW (to a Room's QGains)", rot=-90) + rout("QWater", "{{30, -110}, {50, -90}}", "kW", "Heat to the water in kW", rot=-90)
+ rout("TWater", "{{100, 30}, {120, 50}}", "degC", "Temperature of the water in its jacket, at its outlet, in degC: for its pump's thermostat (it reads the stove's water also while nothing flows)")
+ '''      Real TBody(unit = "degC", start = TemperatureStart) "Temperature of its body";
      Real Firepower(unit = "kW", start = 0) "Heat of the fire into its body";
      Real T(unit = "degC") = water.Tn[3] - 273.15 "Temperature at its outlet B: the supply's";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
    protected
      parameter Real UAWater(unit = "kW/K") = WaterPower/max(BodyTemperature - 60, 1) "Body to water";
      parameter Real UARoom(unit = "kW/K") = (NominalPower - WaterPower)/max(BodyTemperature - 20, 1) "Body to room";
      Internal.HeatExchangerChannel water(redeclare package Medium = Medium, N = 2, V = Volume, T_start = TemperatureStart + 273.15, Kv = Kvs, G = 0, Q_flow = {500*QWater, 500*QWater});
    equation
      connect(A, water.port_a);
      connect(water.port_b, B);
      der(Firepower) = (if Fire then NominalPower*Fabelica.Internal.lim(Power, 0, 100)/100 - Firepower else -Firepower)/max(if Fire then TIgnition else TBurnout, 0.01);
      BodyCapacity*der(TBody) = Firepower - QRoom - QWater;
      TWater = T;
      QRoom = UARoom*(TBody - TRoom);
      QWater = UAWater*(TBody - (water.Tn[2] + water.Tn[3])/2 + 273.15);
      %s;
    end WoodStove;
''' % icon(rect("{{-70, 90}, {70, -80}}"), rect("{{-50, 70}, {50, -10}}", fill=state("Firepower > 0.5")),
           poly([(-20, -5), (-25, 15), (-10, 35), (-5, 20), (5, 45), (15, 25), (25, 10), (20, -5), (-20, -5)], fill=state("Firepower > 0.5")),
           rect("{{-70, -30}, {70, -50}}", fill=CONTENT), line([(-100, -40), (-70, -40)]), line([(70, -40), (100, -40)]),
           text("{{-70, -55}, {70, -78}}", None, VALUE, 'String(T, format = ".0f") + " °C"'), name("{{-150, -110}, {150, -140}}")),
'''    model HeatPump "Air-to-water heat pump, phenomenological: while Run its heat to the water and its electric power follow its map, the datasheet's points over the air's temperature (rows, TAirPoints) and the supply's (columns, TSupplyPoints: its outlet's), bilinear between them and on along the edge cells beyond; the heat rises within TStart after a start (the refrigerant cycle) and stops at once. It stops (Running 0) while its supply is above MaxSupplyTemperature or the air below MinAirTemperature, until 5 K inside. The water flows from A (return) to B (supply), Volume of it in its condenser; defrosting as the datasheet's points hold it (EN 14511 includes it)"
''' + MEDIUM + par("Real", "TAirPoints[:]", "{-7, 2, 10}", "degC", "The map's air temperatures, rising")
+ par("Real", "TSupplyPoints[:]", "{35, 50}", "degC", "The map's supply temperatures, rising")
+ par("Real", "HeatMap[size(TAirPoints, 1), size(TSupplyPoints, 1)]", "[8.87, 7.79; 11.2, 9.84; 15.41, 13.54]", "kW", "Heat to the water at each air (row) and supply (column) temperature")
+ par("Real", "PowerMap[size(TAirPoints, 1), size(TSupplyPoints, 1)]", "[2.96, 3.79; 3.05, 3.91; 3.06, 3.92]", "kW", "Electric power at each air (row) and supply (column) temperature")
+ par("Real", "TStart", "60", "s", "Time constant of the heat after a start (the refrigerant cycle getting going)")
+ par("Real", "MaxSupplyTemperature", "60", "degC", "Highest supply: above it it stops") + par("Real", "MinAirTemperature", "-15", "degC", "Lowest air temperature: below it it stops")
+ par("Real", "Volume", "0.002", "m3", "Its heating water (in its condenser)") + par("Real", "Kvs", "6.0", "m3/h", "Flow coefficient of its heating water side")
+ par("Real", "TemperatureStart", "30.0", "degC", "Temperature of its water at the start")
+ port("A", "{{-110, -50}, {-90, -30}}", desc="Return") + port("B", "{{90, -50}, {110, -30}}", b=True, desc="Supply")
+ rin("Run", "{{-70, 100}, {-50, 120}}", "", "Run: its compressor on (while not stopped by its own protection)", boolean=True, rot=-90)
+ rin("TAir", "{{-120, 30}, {-100, 50}}", "degC", "Temperature of the air it takes its heat from, in degC", start="2")
+ rout("Running", "{{100, 50}, {120, 70}}", "", "Running: Run and not stopped by its protection", boolean=True)
+ rout("Q", "{{-30, -110}, {-10, -90}}", "kW", "Heat to the water in kW", rot=-90) + rout("P", "{{30, -110}, {50, -90}}", "kW", "Electric power in kW", rot=-90)
+ '''      Real Rate(start = 0) "Its output as it runs, 0..1";
      Real T(unit = "degC") = water.Tn[3] - 273.15 "Temperature at its outlet B: the supply's";
      Real TReturn(unit = "degC") = water.Tn[1] - 273.15 "Temperature of what flows in at A";
      Real COP = Q/max(P, 0.01) "Coefficient of performance: its heat over its electric power";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
    protected
      Modelica.Blocks.Logical.Hysteresis protection(uLow = -5, uHigh = 0, pre_y_start = false) "Its protection: on beyond a limit, off 5 K inside both";
      Internal.HeatExchangerChannel water(redeclare package Medium = Medium, N = 2, V = Volume, T_start = TemperatureStart + 273.15, Kv = Kvs, G = 0, Q_flow = {500*Q, 500*Q});
    equation
      connect(A, water.port_a);
      connect(water.port_b, B);
      protection.u = max(T - MaxSupplyTemperature, MinAirTemperature - TAir);
      Running = Run and not protection.y;
      der(Rate) = ((if Running then 1 else 0) - Rate)/noEvent(if Running then max(TStart, 0.01) else 2);
      Q = Rate*Fabelica.Internal.interpolate2(TAirPoints, TSupplyPoints, HeatMap, TAir, T, Fabelica.Automation.Control.TableExtrapolation.Linear);
      P = Rate*Fabelica.Internal.interpolate2(TAirPoints, TSupplyPoints, PowerMap, TAir, T, Fabelica.Automation.Control.TableExtrapolation.Linear);
      %s;
    end HeatPump;
''' % icon(rect("{{-80, 80}, {80, -80}}"), 'Ellipse(extent = {{-65, 65}, {5, -5}}, lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)' % (C, state("Running")),
           poly([(-30, 30), (-50, 52), (-38, 56), (-30, 30)], fill=C), poly([(-30, 30), (-8, 8), (-4, 20), (-30, 30)], fill=C), poly([(-30, 30), (-52, 8), (-40, 4), (-30, 30)], fill=C), poly([(-30, 30), (-8, 52), (-20, 56), (-30, 30)], fill=C),
           rect("{{-80, -30}, {80, -50}}", fill=CONTENT), line([(-100, -40), (-80, -40)]), line([(80, -40), (100, -40)]),
           text("{{10, 60}, {78, 30}}", None, VALUE, 'String(Q, format = ".1f") + " kW"'), text("{{10, 25}, {78, -5}}", None, VALUE, '"COP " + String(COP, format = ".2f")'),
           name("{{-150, -110}, {150, -140}}")),
heated_line("CombustionChamber", "Combustion chamber in a gas line, A to B (Kvs): the gas (the net's medium: air, a flue gas) takes the fuel's heat Q in kW, a Burner's; an ideally mixed volume, its temperature the outlet's. The fuel's own mass is left out (a few % of the air's); PressureStart the line's", GAS, "100",
            rin("Q", "{{-10, -110}, {10, -90}}", "kW", "Heat of the fuel in kW: a Burner's Q", start="0", rot=90), "Q",
            icon(line([(-100, 0), (-80, 0)]), line([(80, 0), (100, 0)]), poly([(-80, 40), (40, 40), (80, 18), (80, -18), (40, -40), (-80, -40), (-80, 40)]),
                 poly(FLAME_R, fill=state("Q > 0.1"), line=C), line([(0, -40), (0, -90)]),
                 text("{{-100, 82}, {100, 50}}", None, VALUE, 'String(T, format = ".0f") + " °C"'), name("{{-150, 125}, {150, 88}}"))),
])

# Drives -----------------------------------------------------------------------------------------
def arrow_up(x, y):
    return poly([(x, y), (x - 5, y - 11), (x + 5, y - 11), (x, y)], fill=C)
def drive_ic(pump=False):
    """A drive's symbol: the position (a valve's) or the speed (a pump's, through its low speed)
    over time, with arrows from the times that ramp it; its value right of it (the curve tells a
    valve's from a pump's; which of them it is, its class's name says)."""
    curve = [(-75, -10), (-65, 13), (-52, 13), (-42, 38), (-15, 38), (5, -10)] if pump else [(-75, -10), (-55, 38), (-15, 38), (5, -10)]
    up_x = -70 if pump else -65
    t_up, t_down = (-30, -45) if pump else (-22, -45)
    return icon(rect("{{-100, 60}, {100, -60}}"),
                line([(-80, -10), (-80, 46)]), poly([(-80, 54), (-84, 44), (-76, 44), (-80, 54)], fill=C), line([(-80, -10), (28, -10)]), poly([(36, -10), (26, -6), (26, -14), (36, -10)], fill=C),
                line(curve, thick="0.5"),
                line([(-100, t_up), (up_x, t_up), (up_x, -24)]), arrow_up(up_x, -13), line([(-100, t_down), (-5, t_down), (-5, -24)]), arrow_up(-5, -13),
                text("{{40, 30}, {98, 4}}", None, VALUE, 'String(Y, format = ".0f") + " %"'), name("{{-150, 105}, {150, 70}}"))
V_OUTS = (rout("Y", "{{-10, -80}, {10, -60}}", "%", "Position 0..100 % (to the valve's Position, below it)", rot=-90).replace('(unit = "%")', '(unit = "%", start = if InitialPosition == InitialValue.Open then 100 else 0)')
          + rout("IsOpen", "{{100, 35}, {120, 55}}", "", "Limit switch: fully open", boolean=True)
          + rout("Hi", "{{100, 12}, {120, 32}}", "", "Pre-limit switch: open, at HighLimit", boolean=True)
          + rout("Lo", "{{100, -32}, {120, -12}}", "", "Pre-limit switch: closed, at LowLimit", boolean=True)
          + rout("IsClosed", "{{100, -55}, {120, -35}}", "", "Limit switch: fully closed", boolean=True))
V_TIMES = (rin("TOpen", "{{-120, -32}, {-100, -12}}", "s", "Time to open fully", start="10") + rin("TClose", "{{-120, -55}, {-100, -35}}", "s", "Time to close fully", start="10"))
V_PARS = (par("Real", "HighLimit", "95", "%", "Pre-limit switch Hi") + par("Real", "LowLimit", "5", "%", "Pre-limit switch Lo") + par("InitialValue", "InitialPosition", "InitialValue.Closed", "", "Position at the start"))
V_LIMITS = '''      IsOpen = Y >= 99.999;
      IsClosed = Y <= 0.001;
      Hi = Y >= HighLimit;
      Lo = Y <= LowLimit;
'''
# (its output Y is the state: a RealOutput, the state equations drive it; started from its start
# value, not fixed: a snapshot's value restores it, rumoca's start_overrides)
def vdrive2(cls, desc, ins, rate, extra="", extra_eq=""):
    return ('''    model %s "%s"
''' % (cls, desc) + V_PARS + ins + V_TIMES + V_OUTS + extra + '''    equation
''' + extra_eq + '''      der(Y) = %s;
''' % rate + V_LIMITS + '''      %s;
    end %s;
''' % (drive_ic(), cls))
UP = "100/max(TOpen, 0.01)"; DOWN = "100/max(TClose, 0.01)"
def pin7(y): return "{{-117, %s}, {-103, %s}}" % (fmt(y - 7), fmt(y + 7))
def pdrive(cls, desc, cmds, on, extra="", extra_eq=""):
    """cmds: its commands' inputs (name, desc), from the top; then Dir, Speed, LowSpeed, TUp, TDown."""
    ins = "".join(rin(n, pin7(45 - 15 * k), "", d, boolean=True) for k, (n, d) in enumerate(cmds))
    k = len(cmds)
    ins += (rin("Dir", pin7(45 - 15 * k), "", "Direction: 0 forwards, 1 backwards (switched only while it stands)", boolean=True)
            + rin("Speed", pin7(45 - 15 * (k + 1)), "", "1: full speed, 0: low speed LowSpeed", start="true", boolean=True)
            + rin("LowSpeed", pin7(45 - 15 * (k + 2)), "%", "Low speed 0..100 %", start="50")
            + rin("TUp", pin7(-30), "s", "Run-up time, standstill to full speed", start="1") + rin("TDown", pin7(-45), "s", "Run-down time, full speed to standstill", start="1"))
    outs = (rout("Y", "{{-10, -80}, {10, -60}}", "%", "Speed -100..100 %, negative backwards (to the pump's Speed, below it)", rot=-90).replace('(unit = "%")', '(unit = "%", start = 0)')
            + rout("IsRunning", "{{100, 35}, {120, 55}}", "", "Running feedback: at the speed chosen", boolean=True)
            + rout("IsReverse", "{{100, 12}, {120, 32}}", "", "Direction feedback: 1 backwards", boolean=True)
            + rout("AtFullSpeed", "{{100, -32}, {120, -12}}", "", "Speed feedback: at full speed", boolean=True))
    return ('''    model %s "%s"
''' % (cls, desc) + ins + outs + extra + '''      Boolean back(start = false) "Turning backwards: Dir as it was when it last stood";
    protected
      Real target(unit = "%%") = (if back then -1 else 1)*(if %s then (if Speed then 100 else Fabelica.Internal.lim(LowSpeed, 0, 100)) else 0) "Where it runs to";
      parameter Real still = 0.1 "Standing: its speed below this, in %%";
    equation
''' % on + extra_eq + '''      back = if abs(Y) < still then Dir else pre(back) "(a latch: its direction changes while it stands)";
      // (away from standstill within TUp, towards it within TDown; still at its target)
      der(Y) = if Y < target - 1e-3 then (if Y >= 0 then 100/max(TUp, 0.01) else 100/max(TDown, 0.01)) elseif Y > target + 1e-3 then (if Y > 0 then -100/max(TDown, 0.01) else -100/max(TUp, 0.01)) else 0;
      IsRunning = %s and abs(Y - target) < 0.01;
      AtFullSpeed = abs(Y) >= 99.99;
      IsReverse = back;
      %s;
    end %s;
''' % (on, drive_ic(pump=True), cls))
parts["Drives"] = ('"Drives of valves and pumps (ValveDrive, ValveDriveOpenClose, ValveDrivePulse, ValvePositioner; PumpDrive, PumpDrivePulse): what the PLC sees; their Y to a valve\'s Position, a pump\'s Speed"', [
    'type InitialValue = enumeration(Closed "Closed", Open "Open") "A valve drive\'s position at the start";\n',
    vdrive2("ValveDrive", "Valve drive with one command: Open 1 opens it within TOpen, 0 closes it within TClose", rin("Open", "{{-120, 35}, {-100, 55}}", "", "1: open, 0: close", boolean=True),
            "if Open and Y < 100 then %s elseif not Open and Y > 0 then -%s else 0" % (UP, DOWN)),
    vdrive2("ValveDriveOpenClose", "Valve drive with open and close commands: Open opens, Close closes; both or neither: it stays", rin("Open", "{{-120, 35}, {-100, 55}}", "", "Open", boolean=True) + rin("Close", "{{-120, 12}, {-100, 32}}", "", "Close", boolean=True),
            "if Open and not Close and Y < 100 then %s elseif Close and not Open and Y > 0 then -%s else 0" % (UP, DOWN)),
    vdrive2("ValveDrivePulse", "Valve drive with open, close and stop pulses: a rising edge of Open opens, of Close closes, of Stop stops it where it is", rin("Open", "{{-120, 35}, {-100, 55}}", "", "Open (rising edge)", boolean=True) + rin("Close", "{{-120, 12}, {-100, 32}}", "", "Close (rising edge)", boolean=True) + rin("Stop", "{{-120, -10}, {-100, 10}}", "", "Stop (rising edge)", boolean=True),
            "if dir > 0 and Y < 100 then %s elseif dir < 0 and Y > 0 then -%s else 0" % (UP, DOWN),
            extra="      Integer dir(start = 0, fixed = true) \"Moving: 1 opening, -1 closing, 0 still\";\n",
            extra_eq="      when edge(Open) then\n        dir = 1;\n      elsewhen edge(Close) then\n        dir = -1;\n      elsewhen edge(Stop) then\n        dir = 0;\n      end when;\n"),
    vdrive2("ValvePositioner", "Valve positioner: its position follows Value (0..100 %), at most as fast as TOpen and TClose allow", rin("Value", "{{-120, 35}, {-100, 55}}", "%", "Position set point 0..100 %", start="0"),
            "max(-%s, min(%s, (Fabelica.Internal.lim(Value, 0, 100) - Y)/0.1))" % (DOWN, UP)),
    pdrive("PumpDrive", "Pump drive: Run 1 runs it up within TUp, 0 down within TDown; Dir backwards, Speed 0 at the low speed LowSpeed; IsRunning at the speed chosen", [("Run", "1: run, 0: stop")], "Run"),
    pdrive("PumpDrivePulse", "Pump drive with start and stop pulses: a rising edge of Start runs it, of Stop stops it; Dir backwards, Speed 0 at the low speed LowSpeed; IsRunning at the speed chosen", [("Start", "Start (rising edge)"), ("Stop", "Stop (rising edge)")], "on",
           extra="      Boolean on(start = false, fixed = true) \"Running, or running up\";\n",
           extra_eq="      when edge(Start) then\n        on = true;\n      elsewhen edge(Stop) then\n        on = false;\n      end when;\n"),
])

# Control ----------------------------------------------------------------------------------------
# Controllers and the blocks of a control loop, on the MSL's blocks where one fits. A controller's
# output in % (a valve's position, a pump's speed), its SP and PV in the measured unit.
def pin_l(y): return "{{-120, %s}, {-100, %s}}" % (fmt(y - 10), fmt(y + 10))
def pin_r(y): return "{{100, %s}, {120, %s}}" % (fmt(y - 10), fmt(y + 10))
def pin_b(x): return "{{%s, -80}, {%s, -60}}" % (fmt(x - 10), fmt(x + 10))
def block_ic(*gs): return icon(rect("{{-100, 60}, {100, -60}}"), *gs, name("{{-150, 105}, {150, 70}}"))
def axes(x0, y0, x1, y1):
    return [line([(x0, y0), (x0, y1 - 8)]), poly([(x0, y1), (x0 - 4, y1 - 10), (x0 + 4, y1 - 10), (x0, y1)], fill=C), line([(x0, y0), (x1 - 8, y0)]), poly([(x1, y0), (x1 - 10, y0 + 4), (x1 - 10, y0 - 4), (x1, y0)], fill=C)]
def live(ext, expr): return text(ext, None, VALUE, expr)
def block(cls, desc, decls, eqs, ic, protected=""):
    # (a Handling part whose look its Show3D shows, look: that parameter, where it has none yet)
    if "visible = Show3D" in ic and "Show3D" not in decls:
        decls += SHOW3D
    return '    model %s "%s"\n' % (cls, desc) + decls + ("    protected\n" + protected if protected else "") + "    equation\n" + eqs + "      %s;\n    end %s;\n" % (ic, cls)
ACTS = "(if DirectActing then -1 else 1)"
REVERSE = "false, reverse acting: the output falls as PV rises above SP (heating, a tank's inlet valve); true, direct acting: it rises (cooling, a tank's outlet valve)"
U_IN = rin("U", pin_l(0), "", "Input")
# (a graphic its part's parameters shape: fabelica works a symbol's DynamicSelects out in the design
# too where one of them is its `visible`)
BY_PARAMETERS = 'visible = DynamicSelect(true, true)'
def by_parameters(graphic): return with_attr(graphic, BY_PARAMETERS)  # (worked out in the design too: fabelica does that for an icon with a visible = DynamicSelect)
# (the tables' icons: the curve itself from the parameters, the map's as its first, middle and last
# column over U1; the point they are at, live. In an icon's frame of -70..70 by -40..40)
def scaled(v, lo, hi, a, b): return "%s + %s*(min(max(%s, %s), %s) - %s)/max(%s - %s, 1e-9)" % (a, b - a, v, lo, hi, lo, hi, lo)
PX1 = scaled("U", "X[1]", "X[size(X, 1)]", -70, 70); PX2 = scaled("U1", "X1[1]", "X1[size(X1, 1)]", -70, 70); PY = scaled("Y", "min(Table)", "max(Table)", -40, 40)
MAP_LINE = 'Line(points = DynamicSelect(%%s, {{-70 + 140*(X1[i] - X1[1])/max(X1[size(X1, 1)] - X1[1], 1e-9), -40 + 80*(Table[i, %%s] - min(Table))/max(max(Table) - min(Table), 1e-9)} for i in 1:size(X1, 1)}), color = %s, thickness = 0.5)' % C
parts["Control"] = ('"Controllers and the blocks a control loop is built of: PID and two-point controller, split range, selector, ratio station, lead-lag, dead time, set point ramp, characteristic curve and map; a controller\'s output in %, its SP and PV in the measured unit"', [
    'type Selection = enumeration(Min "The smaller input", Max "The larger input") "What a Selector lets through";\n',
    'type TableInterpolation = enumeration(Linear "Linear between two points", Previous "The point before: steps", Nearest "The nearer point") "A table\'s value between its points";\n',
    'type TableExtrapolation = enumeration(Hold "The end\'s value", Linear "The end segment\'s line on") "A table\'s value beyond its ends";\n',
    block("PIDController", "PID controller: Y = Kp*(e + integral of e/Tn + Tv*de/dt) + FF in %, e = SP - PV, held between YMin and YMax (the integral part does not wind up there: Y leaves a limit as soon as the deviation turns). Y falls as PV rises above SP (heating, a tank's inlet valve); with DirectActing it rises (cooling, a tank's outlet valve). Manual: Y follows YManual, and back in automatic it goes on from there. Hold (a measurement's fault): Y holds what it was as Hold came (YStart, on from the start), the integral part stands, and released Y goes on from the held value with PV as it is then. Manual beats Hold, Hold beats automatic",
          par("Real", "Kp", "1.0", "", "Gain: % of output per unit of PV") + par("Real", "Tn", "10.0", "s", "Integral time (0: no integral part, a P or PD controller)")
          + par("Real", "Tv", "0.0", "s", "Derivative time (0: no derivative part); it acts on PV, so a step of SP does not kick") + par("Real", "FilterRatio", "10.0", "", "Derivative filter: a lag of Tv/FilterRatio on the derivative part")
          + par("Boolean", "DirectActing", "false", "", REVERSE) + par("Real", "YMin", "0.0", "%", "Lower limit of Y") + par("Real", "YMax", "100.0", "%", "Upper limit of Y")
          + par("Real", "YStart", "0.0", "%", "The integral part at the start; without one (Tn = 0) the output's bias")
          + rin("SP", pin_l(40), "", "Set point, in the unit of PV") + rin("PV", pin_l(0), "", "Process value") + rin("FF", pin_l(-40), "%", "Feedforward, added to the output, in % of it", start="0")
          + rin("Manual", pin_b(-60), "", "1: manual, Y follows YManual; 0: automatic", boolean=True, rot=90) + rin("YManual", pin_b(-20), "%", "Output in manual", start="0", rot=90)
          + rin("Hold", pin_b(20), "", "1: Y holds what it was as Hold came (from the start: YStart), the integral part stands; released, Y goes on from there, bumpless (a measurement's Fault). Manual beats Hold", start="false", rot=90, boolean=True)
          + rout("Y", pin_r(0), "%", "Output YMin..YMax (to a positioner's Value, a valve's Position, a pump's Speed)")
          + '''      Real e = %s*(SP - PV) "Deviation, as it acts on the output";
      Real P(unit = "%%") = Kp*e "Proportional part";
      Real I(unit = "%%") = integral + offset "Integral part; in manual it follows, while held it stands, so that the change back is bumpless";
      Real D(unit = "%%") "Derivative part";
''' % ACTS,
          '''      // (the derivative part: of PV as it acts, through a lag of Tv/FilterRatio; of PV less what
      // it is at the start, so that it starts at 0 (rumoca: an initial equation x = PV fails beside a plant;
      // OpenModelica: an equation pv0 = PV in a when-equation fails where PV hangs on Y algebraically))
      der(x) = (-%s*(PV - pv0) - x)/TFilter;
      D = Kp*Tv*(-%s*(PV - pv0) - x)/TFilter;
      // (the integral part: in manual it follows what makes the automatic output YManual. Past a
      // limit it is led back within its own time Tn (back-calculation, smooth: stopping it there by
      // a switch chatters where the proportional part falls while it rises): it then rests where
      // the output less the proportional part is the limit, so Y stays at the limit while the
      // deviation keeps its sign, however it shrinks, and leaves it as it turns. Without an integral
      // time it is a bias, and stays what it is)
      der(integral) = if Manual then (hand - v)/TTrack elseif holding then 0 else Ki*e + Kaw*(limited - v);
      // (held: the output as the hold came, its value before that instant; from the start YStart. At
      // the release the integral part is set, by its offset, so that the output goes on from the
      // held value with PV as it is then, whatever PV did meanwhile (rumoca: a reinit of the
      // integral beside a plant fails its initialization, even one that never comes))
      when {initial() and holding, edge(holding)} then
        held = if initial() then max(YMin, min(YMax, YStart)) else pre(Y);
      end when;
      when pre(holding) and not holding then
        offset = held - pre(P) - pre(D) - pre(FF) - pre(integral);
      end when;
      Y = if Manual then hand elseif holding then held else limited;
    initial equation
      pv0 = PV;
''' % (ACTS, ACTS),
          block_ic(*axes(-80, -40, 0, 48), line([(-80, -40), (-68, -40), (-68, -12), (-14, 34)], thick="0.5"),
                   'Text(extent = {{8, 56}, {96, 26}}, textString = DynamicSelect("PID", if Tn > 0 and Tv > 0 then "PID" elseif Tn > 0 then "PI" elseif Tv > 0 then "PD" else "P"), %s)' % BY_PARAMETERS,
                   text("{{8, 22}, {96, 0}}", None, SETPOINT, '"SP " + String(SP, significantDigits = 3)'),
                   live("{{8, -4}, {96, -28}}", 'String(Y, format = ".0f") + " %"'), live("{{8, -32}, {96, -56}}", 'if Manual then "manual" elseif Hold then "hold" else ""')),
          protected='''      parameter Real TTrack(unit = "s") = 0.1 "In manual the integral part follows the manual output within this time";
      parameter Real Kaw(unit = "1/s") = if Tn > 0 then 1/Tn else 0 "At a limit the integral part is led back at this rate";
      parameter Real Ki(unit = "1/s") = if Tn > 0 then Kp/Tn else 0 "Gain of the integral part";
      parameter Real TFilter(unit = "s") = if Tv > 0 then max(Tv/max(FilterRatio, 1e-6), 1e-3) else 1 "Lag of the derivative part (without one: any, not a stiff one)";
      parameter Real pv0(fixed = false) "PV at the start";
      Real x(start = 0) "PV's change since, as the derivative part's lag has it";
      Real v(unit = "%") = P + I + D + FF "The output before its limits";
      Real limited(unit = "%") = max(YMin, min(YMax, v)) "The output within its limits";
      Real hand(unit = "%") = max(YMin, min(YMax, YManual)) "The manual output within the limits";
      Boolean holding = Hold and not Manual "Held: Hold, and not in manual";
      Real integral(unit = "%", start = YStart) "The integral part, less its offset";
      discrete Real offset(unit = "%", start = 0) "What a release of the hold set the integral part by";
      discrete Real held(unit = "%", start = 0) "The output held";
'''),
    block("TwoPointController", "Two-point controller: On as PV falls below SP - Hysteresis/2, off as it rises above SP + Hysteresis/2, between them as it was (heating); with DirectActing on above, off below (cooling)",
          par("Real", "Hysteresis", "1.0", "", "Width of the band around SP in which it stays as it is, in the unit of PV") + par("Boolean", "DirectActing", "false", "", "false: on while PV is low (heating); true: on while PV is high (cooling)")
          + rin("SP", pin_l(40), "", "Set point, in the unit of PV") + rin("PV", pin_l(-40), "", "Process value")
          + rout("On", pin_r(40), "", "On", boolean=True) + rout("Y", pin_r(-40), "%", "100 % while On, else 0"),
          '''      onOff.reference = %s*SP;
      onOff.u = %s*PV;
      On = onOff.y;
      Y = if On then 100 else 0;
''' % (ACTS, ACTS),
          icon(rect("{{-100, 60}, {100, -60}}", fill=state("On")), line([(-75, 28), (20, 28), (20, -28), (75, -28)], thick="0.5"), line([(-20, 28), (-20, -28), (20, -28)], thick="0.5"),
               poly([(20, 5), (15, 15), (25, 15), (20, 5)], fill=C), poly([(-20, -5), (-25, -15), (-15, -15), (-20, -5)], fill=C), name("{{-150, 105}, {150, 70}}")),
          protected="      Modelica.Blocks.Logical.OnOffController onOff(bandwidth = Hysteresis, pre_y_start = false);\n"),
    block("SplitRange", "Split range: one controller output on two actuators. Y1 falls from 100 to 0 % as U rises from 0 to Split - DeadBand/2, Y2 rises from 0 to 100 % as U rises from Split + DeadBand/2 to 100 (cooling below the split, heating above)",
          par("Real", "Split", "50.0", "%", "Where the one range ends and the other begins") + par("Real", "DeadBand", "0.0", "%", "Around Split neither output moves; negative: the ranges overlap by it")
          + rin("U", pin_l(0), "%", "Input 0..100 % (a controller's Y)") + rout("Y1", pin_r(40), "%", "Output of the lower range: 100 % at U = 0, 0 from Split - DeadBand/2") + rout("Y2", pin_r(-40), "%", "Output of the upper range: 0 up to Split + DeadBand/2, 100 % at U = 100"),
          '''      Y1 = Fabelica.Internal.lim(100*(1 - U/max(Split - DeadBand/2, 1e-6)), 0, 100);
      Y2 = Fabelica.Internal.lim(100*(U - Split - DeadBand/2)/max(100 - Split - DeadBand/2, 1e-6), 0, 100);
''',
          block_ic(line([(-75, -35), (75, -35)]), line([(-75, 35), (-5, -35)], thick="0.5"), line([(5, -35), (75, 35)], thick="0.5"), live("{{-45, 55}, {45, 30}}", 'String(Y1, format = ".0f") + " | " + String(Y2, format = ".0f") + " %"'))),
    block("Selector", "Selector: the smaller (Select Min) or the larger (Max) of its two inputs goes through, for an override control; U2Selected tells which",
          par("Selection", "Select", "Selection.Min", "", "Min: the smaller input goes through; Max: the larger")
          + rin("U1", pin_l(40), "", "First input") + rin("U2", pin_l(-40), "", "Second input")
          + rout("Y", pin_r(0), "", "The input selected") + rout("U2Selected", pin_b(0), "", "1: U2 is through, 0: U1", boolean=True, rot=-90),
          '''      Y = U1 - (if Select == Selection.Min then 1 else -1)*max(ahead, 0);
      // (a latch: equal inputs, or within a rounding of each other, leave it as it was)
      U2Selected = if ahead > 1e-6 then true elseif ahead < -1e-6 then false else pre(U2Selected);
''',
          block_ic(line([(-100, 40), (-45, 40)]), line([(-100, -40), (-45, -40)]), ell("{{-49, 44}, {-41, 36}}", fill=C), ell("{{-49, -36}, {-41, -44}}", fill=C), ell("{{6, 4}, {14, -4}}", fill=C), line([(10, 0), (100, 0)]),
                   'Line(points = DynamicSelect({{-45, 40}, {10, 0}}, if U2Selected then {{-45, -40}, {10, 0}} else {{-45, 40}, {10, 0}}), color = %s, thickness = 0.5)' % C,
                   'Text(extent = {{20, 52}, {96, 18}}, textString = DynamicSelect("MIN", if Select == Selection.Min then "MIN" else "MAX"), %s)' % BY_PARAMETERS),
          protected='      Real ahead = if Select == Selection.Min then U1 - U2 else U2 - U1 "U2 before U1, by this much";\n'),
    block("RatioStation", "Ratio station: Y = Ratio*U + Bias, a flow's set point from another flow; its Ratio set here or connected",
          par("Real", "Bias", "0.0", "", "Added to the output") + rin("U", pin_l(0), "", "Input (the flow that leads)") + rin("Ratio", pin_b(0), "", "Ratio of Y to U", start="1", rot=90) + rout("Y", pin_r(0), "", "Ratio*U + Bias (the set point of the flow that follows)"),
          "      Y = Ratio*U + Bias;\n",
          block_ic(*axes(-80, -40, 0, 48), line([(-80, -40), (-14, 34)], thick="0.5"), line([(-80, -40), (-14, -8)]), by_parameters(text("{{8, 50}, {96, 12}}", None, SETPOINT, '"× " + String(Ratio, significantDigits = 3)')), live("{{8, 6}, {96, -22}}", 'String(Y, significantDigits = 4)'))),
    block("LeadLag", "Lead-lag: K*(1 + TLead*s)/(1 + TLag*s), for a dynamic feedforward; a step of U jumps to K*TLead/TLag of it and settles at K. At rest at the start",
          par("Real", "K", "1.0", "", "Gain") + par("Real", "TLead", "10.0", "s", "Lead time (0: a lag alone)") + par("Real", "TLag", "5.0", "s", "Lag time, above 0") + U_IN + rout("Y", pin_r(0), "", "Output"),
          "      // (the lag carries U's change since the start, from 0: rumoca: a lag started at rest by\n      // der(y) = 0 behind a plant's state takes that state's start value away)\n      when initial() then\n        u0 = U;\n      end when;\n      lag.u = U - u0;\n      Y = K*(u0 + lag.y + TLead*(U - u0 - lag.y)/max(TLag, 1e-6));\n",
          block_ic(*axes(-80, -40, 30, 48), line([(-80, -40), (-65, -40), (-65, 36), (-58, 20), (-48, 8), (-34, 0), (-14, -4), (16, -5)], thick="0.5"), line([(-65, -5), (16, -5)], color=NEUTRAL),
                   text("{{34, 30}, {96, 4}}", "1+T s"), line([(38, 0), (92, 0)]), text("{{34, -4}, {96, -30}}", "1+T s")),
          protected="      discrete Real u0(start = 0) \"U at the start\";\n      Modelica.Blocks.Continuous.FirstOrder lag(k = 1, T = max(TLag, 1e-6), initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0);\n"),
    block("DeadTime", "Dead time: Y(t) = U(t - T), a transport's delay (what a pipe's end sees of its inlet); until T has passed, U as it was at the start",
          par("Real", "T", "1.0", "s", "Dead time") + U_IN + rout("Y", pin_r(0), "", "The input, T earlier")
          + '      Real lin__w "What leaves it (as it runs: its delayed input; a linearization cuts the dead time open here and gives it)";\n      Real lin__z = U "What enters it (a linearization reads it)";\n',
          "      delayed.u = U;\n      // (a dead time passes no small change on at once: a linearization has it cut open,\n      // Internal.CutDeadTimes set for its compile, gives lin__w and reads lin__z, and closes it again\n      // in its analysis)\n      if Fabelica.Internal.CutDeadTimes then\n        Y = lin__w;\n      else\n        lin__w = delayed.y;\n        Y = delayed.y;\n      end if;\n",
          block_ic(*axes(-80, -40, 80, 48), line([(-80, -40), (-55, -40), (-55, 25), (60, 25)], color=NEUTRAL), line([(-80, -40), (5, -40), (5, 25), (60, 25)], thick="0.5"),
                   line([(-50, -10), (0, -10)]), poly([(0, -10), (-9, -6), (-9, -14), (0, -10)], fill=C), by_parameters(live("{{10, 15}, {96, -15}}", 'String(T, significantDigits = 3) + " s"'))),
          protected="      Modelica.Blocks.Nonlinear.FixedDelay delayed(delayTime = max(T, 1e-6)) \"(none, T = 0: a microsecond, the delay asks for one above 0)\";\n"),
    block("SetpointRamp", "Set point ramp: Y follows U, rising at most by RateUp and falling at most by RateDown a second; at the start at U, or at YStart and from there to U",
          par("Real", "RateUp", "1.0", "1/s", "Fastest rise of Y, in units of U a second") + par("Real", "RateDown", "1.0", "1/s", "Fastest fall of Y, in units of U a second")
          + par("Boolean", "StartAtInput", "true", "", "true: Y starts at U; false: at YStart, and runs to U from there") + par("Real", "YStart", "0.0", "", "Y at the start, with StartAtInput false") + U_IN + rout("Y", pin_r(0), "", "The input, its rate of change limited"),
          "      // (the limiter carries U's change since the start, from 0 (with StartAtInput false: U, from\n      // YStart): rumoca: a limiter started at rest by der(y) = 0 behind a plant's state takes that\n      // state's start value away)\n      when initial() then\n        u0 = if StartAtInput then U else 0;\n      end when;\n      limiter.u = U - u0;\n      Y = u0 + limiter.y;\n",
          block_ic(line([(-80, -35), (-60, -35), (-60, 35), (30, 35), (30, -35), (80, -35)], color=NEUTRAL), line([(-80, -35), (-60, -35), (-15, 35), (30, 35), (75, -35), (80, -35)], thick="0.5"),
                   live("{{-40, 20}, {40, -8}}", 'String(Y, significantDigits = 4)')),
          protected="      discrete Real u0(start = 0) \"U at the start (with StartAtInput false: 0)\";\n      Modelica.Blocks.Nonlinear.SlewRateLimiter limiter(Rising = max(RateUp, 1e-9), Falling = -max(RateDown, 1e-9), Td = 0.01, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = if StartAtInput then 0 else YStart);\n"),
    block("LookupTable1D", "Characteristic curve: Y from U by a table, the values Table over the rising points X; between two points linear, in steps or the nearer point's (Interpolation), beyond the ends the end's value or the end segment's line on (Extrapolation)",
          par("Real", "X[:]", "{0, 50, 100}", "", "Points of U, rising") + par("Real", "Table[size(X, 1)]", "{0, 50, 100}", "", "Y at each point")
          + par("TableInterpolation", "Interpolation", "TableInterpolation.Linear", "", "Between two points: linear, the point before (steps) or the nearer point")
          + par("TableExtrapolation", "Extrapolation", "TableExtrapolation.Hold", "", "Beyond the ends: the end's value, or the end segment's line on")
          + U_IN + rout("Y", pin_r(0), "", "The table's value at U"),
          "      assert(Fabelica.Internal.rising(X), \"LookupTable1D: its points X must rise (a point twice is a step)\");\n      Y = Fabelica.Internal.interpolate(X, Table, U, Interpolation, Extrapolation);\n",
          block_ic(*axes(-80, -45, 80, 52),
                   vis('Line(points = DynamicSelect({{-70, -40}, {0, 15}, {70, 40}}, {{-70 + 140*(X[i] - X[1])/max(X[size(X, 1)] - X[1], 1e-9), -40 + 80*(Table[i] - min(Table))/max(max(Table) - min(Table), 1e-9)} for i in 1:size(X, 1)}), color = %s, thickness = 0.5)' % C, BY_PARAMETERS),
                   'Ellipse(extent = DynamicSelect({{-5, 20}, {5, 10}}, {{%s - 5, %s + 5}, {%s + 5, %s - 5}}), lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)' % (PX1, PY, PX1, PY, VALUE, VALUE))),
    block("LookupTable2D", "Characteristic map: Y from U1 and U2 by a table, the values Table over the rising points X1 (its rows) and X2 (its columns), bilinear in between; beyond the edges the edge's value or the edge cell's surface on (Extrapolation)",
          par("Real", "X1[:]", "{0, 100}", "", "Points of U1, rising: the table's rows") + par("Real", "X2[:]", "{0, 100}", "", "Points of U2, rising: the table's columns")
          + par("Real", "Table[size(X1, 1), size(X2, 1)]", "[0, 50; 50, 100]", "", "Y at each pair of points")
          + par("TableExtrapolation", "Extrapolation", "TableExtrapolation.Hold", "", "Beyond the edges: the edge's value, or the edge cell's surface on")
          + rin("U1", pin_l(40), "", "First input: along the table's rows") + rin("U2", pin_l(-40), "", "Second input: along the table's columns") + rout("Y", pin_r(0), "", "The table's value at U1 and U2"),
          "      assert(Fabelica.Internal.rising(X1) and Fabelica.Internal.rising(X2), \"LookupTable2D: its points X1 and X2 must rise\");\n      Y = Fabelica.Internal.interpolate2(X1, X2, Table, U1, U2, Extrapolation);\n",
          block_ic(*axes(-80, -45, 80, 52),
                   vis(MAP_LINE % ("{{-70, -40}, {70, 0}}", "1"), BY_PARAMETERS), MAP_LINE % ("{{-70, -20}, {70, 20}}", "integer((size(X2, 1) + 1)/2)"), MAP_LINE % ("{{-70, 0}, {70, 40}}", "size(X2, 1)"),
                   'Ellipse(extent = DynamicSelect({{-5, 15}, {5, 5}}, {{%s - 5, %s + 5}, {%s + 5, %s - 5}}), lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)' % (PX2, PY, PX2, PY, VALUE, VALUE))),
])

# Logic ------------------------------------------------------------------------------------------
# Interlocks and sequences: Boolean signals in and out. Each state a latch on its last value by
# pre() (rumoca: the MSL's RSFlipFlop beside a plant fails at initialization, a StateGraph
# transition that holds at the start too); times by when-equations and relations of time.
VIOLET = "{124, 58, 237}"; LAMP = "{196, 181, 253}"; GREY = NEUTRAL
def abnormal(cond, _white=W):
    """A fill that shows something abnormal (a discrepancy, a fault): the palette's alarm colour, else off."""
    return "DynamicSelect(%s, if %s then %s else %s)" % (_white, cond, ABNORMAL, OFF)
def lamp(ext, on, bad=False): return rect(ext, fill=abnormal(on) if bad else state(on), line=C)
def wave(ps): return line(ps, color=C, thick="0.5")
def limit_line(y, use): return vis("Line(points = %s, color = %s, pattern = LinePattern.Dash)" % (pts([(-90, y), (50, y)]), C), "visible = DynamicSelect(true, %s)" % use)
def delay(cls, desc, on, eqs, protected):
    """OnDelay, OffDelay: U above, Y below it over time, Y's edge T after U's; T, Y's lamp right."""
    u_down, y_up, y_down = (10, -40, 10) if on else (-10, -70, 20)
    return block(cls, desc,
        par("Real", "T", "5.0", "s", "Delay time") + rin("U", pin_l(0), "", "Input", boolean=True) + rout("Y", pin_r(0), "", "The input, delayed", boolean=True)
        + rout("Remaining", pin_b(0), "s", "Time left until Y follows U, in s (0 while it does)", rot=-90),
        eqs, block_ic(line([(-85, 10), (-70, 10), (-70, 40), (u_down, 40), (u_down, 10), (40, 10)], color=GREY, thick="0.5"),
                      wave([(-85, -45), (y_up, -45), (y_up, -15), (y_down, -15), (y_down, -45), (40, -45)]),
                      by_parameters(live("{{42, 48}, {98, 18}}", 'String(T, significantDigits = 3) + " s"')), lamp("{{62, 10}, {88, -10}}", "Y")),
        protected=protected)
# (the step chain's icon: its steps as boxes in a column, one a slot of 120/N, the active one lit;
# at most STEPS of them drawn, as many as N has)
STEPS = 10
def step_slot(k, n): return 60 - 120 * k / n
def step_box(k):
    c, h = "60 - 120*(%d - 0.5)/N" % k, "42/N"
    static = "{{-40, %s}, {40, %s}}" % (fmt(step_slot(k - 0.5, 5) + 8.4), fmt(step_slot(k - 0.5, 5) - 8.4))
    return ("Rectangle(extent = DynamicSelect(%s, {{-40, %s + %s}, {40, %s - %s}}), lineColor = %s, fillColor = DynamicSelect(%s, if Step == %d then %s else %s), fillPattern = FillPattern.Solid, visible = DynamicSelect(%s, N >= %d))"
            % (static, c, h, c, h, C, W, k, ON, OFF, "true" if k <= 5 else "false", k))
def step_bar(k):
    y = "60 - 120*%d/N" % k
    return ("Line(points = DynamicSelect({{-15, %s}, {15, %s}}, {{-15, %s}, {15, %s}}), color = %s, thickness = 0.5, visible = DynamicSelect(%s, N > %d))"
            % (fmt(step_slot(k, 5)), fmt(step_slot(k, 5)), y, y, C, "true" if k < 5 else "false", k))
SINE = [(-85 + 130 * k / 24, 42 * math.sin(2 * math.pi * k / 24)) for k in range(25)]
# (IEC 61131-3's AND and OR as a function block diagram draws them: & and ≥1, two to four inputs, each and
# the output negated by a circle; an input left out its neutral value, true for &, false for ≥1)
def gate(cls, sym, neutral, desc):
    ins = [("U1", 60, None), ("U2", 20, None), ("U3", -20, "N >= 3"), ("U4", -60, "N >= 4")]
    ev = " annotation(Evaluate = true);\n"
    decls = par("Integer", "N", "2", "", "Its inputs, 2 to 4: U1 to UN")[:-2].replace("Integer N", "Integer N(min = 2, max = 4)") + ev
    for n, _, _ in ins:
        decls += par("Boolean", "Not" + n, "false", "", "%s negated: a circle at it" % n)[:-2] + ev
    decls += par("Boolean", "NotY", "false", "", "Y negated: a circle at it")[:-2] + ev
    for n, y, cond in ins:
        decl = rin(n, pin_l(y), "", "Input %s" % n[1:], start=neutral, boolean=True)
        if cond:
            decl = decl.replace(" %s(start = %s) " % (n, neutral), " %s(start = %s) if %s " % (n, neutral, cond))
        decls += decl
    decls += rout("Y", pin_r(60), "", "Output", boolean=True)
    op = " and " if sym == "&" else " or "
    # (an input the gate does not have, N below it: its neutral value as it is, a negation set for it no matter)
    terms = op.join("(if Not%s%s then not %s else %s)" % (n, c, v, v) for n, v, c in [("U1", "U1", ""), ("U2", "U2", ""), ("U3", "u3", " and N >= 3"), ("U4", "u4", " and N >= 4")])
    eqs = ("      connect(U3, u3);\n      connect(U4, u4);\n"
           "      if N < 3 then\n        u3 = %s;\n      end if;\n      if N < 4 then\n        u4 = %s;\n      end if;\n" % (neutral, neutral)
           + "      Y = if NotY then not (%s) else %s;\n" % (terms, terms))
    box = 'Rectangle(extent = DynamicSelect({{-100, 80}, {100, 0}}, if N >= 4 then {{-100, 80}, {100, -80}} elseif N >= 3 then {{-100, 80}, {100, -40}} else {{-100, 80}, {100, 0}}), lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid, %s)' % (C, W, BY_PARAMETERS)
    circ = lambda ext, cond: 'Ellipse(extent = %s, lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid, visible = DynamicSelect(false, %s))' % (ext, C, W, cond)
    marks = [circ("{{-100, %s}, {-84, %s}}" % (fmt(y + 8), fmt(y - 8)), "Not%s" % n + (" and %s" % c if c else "")) for n, y, c in ins] + [circ("{{84, 68}, {100, 52}}", "NotY")]
    ic = icon(box, text("{{-70, 74}, {70, 34}}", sym), *marks, name("{{-150, 125}, {150, 90}}"))
    prot = '      Interfaces.BooleanInput u3 "U3 where it is there, else %s";\n      Interfaces.BooleanInput u4 "U4 where it is there, else %s";\n' % (neutral, neutral)
    return block(cls, desc, decls, eqs, ic, protected=prot)
parts["Logic"] = ('"Interlocks and sequences: limit switch, latch, on and off delay, two-out-of-three voter, duty and standby, edge detector, up-down counter, step chain; Boolean signals in and out; an alarm\'s priority"', [
    'type AlarmPriority = enumeration(None "None: no alarm, a state in greys", Urgent "1 Urgent: a protective function, a trip", High "2 High", Medium "3 Medium", Low "4 Low") "An alarm\'s priority (ISA-18.2): its color and number on the symbol, from the palette (ISA-101)";\n',
    block("LimitSwitch", "Limit switch: Above as U rises above UpperLimit, Below as it falls below LowerLimit; each switches back only once U is Hysteresis inside its limit again. The alarm or trip switch on any signal: a high temperature, a low level; with a Priority its lamps light in that alarm's color, with its number. UseUpperLimit and UseLowerLimit decide its equations (a side switched off has none): set them before a run",
          par("Real", "UpperLimit", "90.0", "", "Above switches on above it, in the unit of U") + par("Real", "LowerLimit", "10.0", "", "Below switches on below it, in the unit of U")
          + par("Real", "Hysteresis", "1.0", "", "An output switches back once U is this far inside its limit, in the unit of U; above 0 (a switch without one chatters)")
          + par("Boolean", "UseUpperLimit", "true", "", "Switch Above at UpperLimit (false: Above stays 0); set before a run") + par("Boolean", "UseLowerLimit", "true", "", "Switch Below at LowerLimit (false: Below stays 0); set before a run")
          + par("AlarmPriority", "Priority", "AlarmPriority.None", "", PRIORITY % ("Above or Below is on", "its lamp"))
          + rin("U", pin_l(0), "", "The signal watched") + rout("Above", pin_r(40), "", "1 above UpperLimit, until U is below UpperLimit - Hysteresis", boolean=True)
          + rout("Below", pin_r(-40), "", "1 below LowerLimit, until U is above LowerLimit + Hysteresis", boolean=True),
          '''      assert(Hysteresis > 0, "LimitSwitch: its Hysteresis must be above 0 (a switch without one chatters)");
      // (latches on their last values: within the hysteresis as they were; a side switched off
      // without its relations, so it makes no events)
      Above = if UseUpperLimit then (if U > UpperLimit then true elseif U < UpperLimit - Hysteresis then false else pre(Above)) else false;
      Below = if UseLowerLimit then (if U < LowerLimit then true elseif U > LowerLimit + Hysteresis then false else pre(Below)) else false;
''',
          block_ic(line(SINE, thick="0.5"), limit_line(25, "UseUpperLimit"), limit_line(-25, "UseLowerLimit"), alarm("{{62, 50}, {88, 30}}", by_priority("Above")), alarm("{{62, -30}, {88, -50}}", by_priority("Below")))),
    block("Latch", "Latch: Set sets Q, Reset resets it, neither leaves it as it is. Both at once: with ResetPriority Reset wins (a run latch: stop before start), else Set (a trip latch whose Set is the trip). Q starts at InitialState",
          par("Boolean", "ResetPriority", "true", "", "Set and Reset at once: true, Reset wins (Q 0); false, Set wins (Q 1)") + par("Boolean", "InitialState", "false", "", "Q at the start, until Set or Reset")
          + rin("Set", pin_l(40), "", "1: Q becomes 1", boolean=True) + rin("Reset", pin_l(-40), "", "1: Q becomes 0", boolean=True)
          + rout("Q", pin_r(0), "", "The state held", boolean=True).replace("BooleanOutput Q ", "BooleanOutput Q(start = InitialState, fixed = true) "),
          "      Q = if ResetPriority then (if Reset then false elseif Set then true else pre(Q)) else (if Set then true elseif Reset then false else pre(Q));\n",
          block_ic('Text(extent = {{-92, 56}, {-30, 24}}, textString = DynamicSelect("S", if ResetPriority then "S" else "S1"), %s)' % BY_PARAMETERS,
                   'Text(extent = {{-92, -24}, {-30, -56}}, textString = DynamicSelect("R1", if ResetPriority then "R1" else "R"), %s)' % BY_PARAMETERS,
                   text("{{40, 16}, {92, -16}}", "Q"), lamp("{{-18, 18}, {18, -18}}", "Q"))),
    gate("And", "&", "true", "AND (&) of IEC 61131-3 as a function block diagram draws it: Y while every input is; two to four inputs (N), each and Y negated where its Not says, a circle at it. Its inputs bound to a variable show it at their pins: a network as a PLC programmer writes it"),
    gate("Or", "≥1", "false", "OR (≥1) of IEC 61131-3 as a function block diagram draws it: Y while an input is; two to four inputs (N), each and Y negated where its Not says, a circle at it. Its inputs bound to a variable show it at their pins: a network as a PLC programmer writes it"),
    delay("OnDelay", "On delay: Y follows U's rise once U has stayed 1 for T, its fall at once; a pulse shorter than T passes nothing. Remaining: the time left until Y follows",
          True, '''      when U then
        rose = time;
      end when;
      // (pre(U): not at U's rise itself, where the rise before may still stand for rose: a pulse
      // shorter than T would pass)
      Y = U and pre(U) and time >= rose + T;
      Remaining = if U and not Y then max(0, rose + T - time) else 0;
''', '      discrete Real rose(unit = "s", start = 0, fixed = true) "When U last rose (1 from the start: the start)";\n'),
    delay("OffDelay", "Off delay: Y follows U's rise at once, its fall once U has stayed 0 for T (a fan or a stirrer running on); a gap shorter than T passes nothing. Remaining: the time left until Y follows",
          False, '''      when not U then
        fell = time;
      end when;
      // (pre(U): still 1 at U's fall itself, where the fall before may still stand for fell)
      Y = U or pre(U) or time < fell + T;
      Remaining = if Y and not U then max(0, fell + T - time) else 0;
''', '      discrete Real fell(unit = "s", start = -1e10, fixed = true) "When U last fell (0 from the start: long before it)";\n'),
    block("Voter2oo3", "Two-out-of-three voter: Y while at least two of the channels U1, U2, U3 are 1 (one channel alone, failed or spurious, neither trips nor stops a trip); Discrepancy while they do not all agree",
          rin("U1", pin_l(40), "", "First channel", boolean=True) + rin("U2", pin_l(0), "", "Second channel", boolean=True) + rin("U3", pin_l(-40), "", "Third channel", boolean=True)
          + rout("Y", pin_r(40), "", "1 while two or three of the channels are 1", boolean=True) + rout("Discrepancy", pin_r(-40), "", "1 while the channels do not all agree", boolean=True),
          '''      Y = U1 and U2 or U1 and U3 or U2 and U3;
      Discrepancy = (U1 or U2 or U3) and not (U1 and U2 and U3);
''',
          block_ic(lamp("{{-90, 50}, {-70, 30}}", "U1"), lamp("{{-90, 10}, {-70, -10}}", "U2"), lamp("{{-90, -30}, {-70, -50}}", "U3"),
                   line([(-70, 40), (-28, 12)]), line([(-70, 0), (-28, 0)]), line([(-70, -40), (-28, -12)]), text("{{-28, 20}, {54, -20}}", "2oo3"),
                   lamp("{{62, 50}, {88, 30}}", "Y"), lamp("{{62, -30}, {88, -50}}", "Discrepancy", bad=True), text("{{62, -30}, {88, -50}}", "≠"))),
    '''    model DutyStandby "Duty and standby: of N units (pumps, fans, compressors), the Demand ones that are Ok and have the fewest run Hours run; where fewer are Ok, all of those. Equal Hours: the lower number first. A unit that is no longer Ok is out at once, the next one in. Hours as the PLC counts them: counted on while the units run, they take turns as their counts pass each other; given only at a changeover (a weekly rotation), they turn then"
''' + par("Integer", "N", "3", "", "Number of units")
    + '''      Modelica.Blocks.Interfaces.IntegerInput Demand "How many units are to run" annotation(Placement(transformation(extent = %s)));
      Interfaces.BooleanInput Ok[N](each start = true) "Ok[i]: unit i may run (no fault, in automatic)" annotation(Placement(transformation(extent = {{-120, 50}, {-100, -10}})));
      Modelica.Blocks.Interfaces.IntegerInput Hours[N](each start = 0) "Hours[i]: unit i's run hours" annotation(Placement(transformation(extent = {{-120, -30}, {-100, -90}})));
      Interfaces.BooleanOutput Run[N] "Run[i]: unit i's run command" annotation(Placement(transformation(extent = {{100, 60}, {120, -60}})));
      Integer Rank[N] "Rank[i]: how many of the units that are Ok come before unit i (fewer Hours, or as many and a lower number)";
    equation
      for i in 1:N loop
        Rank[i] = sum(if Ok[j] and (Hours[j] < Hours[i] or Hours[j] == Hours[i] and j < i) then 1 else 0 for j in 1:N);
        Run[i] = Ok[i] and Rank[i] < Demand;
      end for;
      %s;
    end DutyStandby;
''' % (pin_l(80), icon(rect("{{-100, 100}, {100, -100}}"), text("{{-90, 90}, {90, 60}}", "DUTY / STANDBY", C),
                        live("{{-90, 20}, {90, -20}}", 'String(sum(if Run[i] then 1 else 0 for i in 1:N)) + " of " + String(N) + " run"'),
                        live("{{-90, -40}, {90, -70}}", '"demand " + String(Demand)'), name("{{-150, 145}, {150, 110}}"))),
    block("EdgeDetector", "Edge detector: a pulse of Width at Rising as U rises, at Falling as it falls (a pulse drive's start and stop from a step's or a switch's level); a U of 1 at the start is a rise there (as in a PLC's first cycle), a U of 0 no fall",
          par("Real", "Width", "1.0", "s", "Length of a pulse: long enough for a pulse drive to see it and for a solver step")
          + rin("U", pin_l(0), "", "Input", boolean=True) + rout("Rising", pin_r(40), "", "1 for Width from each rise of U", boolean=True) + rout("Falling", pin_r(-40), "", "1 for Width from each fall of U", boolean=True),
          '''      // (a U of 1 at the start: a rise, whatever its value before it)
      when {initial() and U, U} then
        rose = time;
      end when;
      when not U then
        fell = time;
      end when;
      Rising = time < rose + Width;
      Falling = time < fell + Width;
''',
          block_ic(line([(-85, -30), (-45, -30), (-45, 30), (25, 30), (25, -30), (50, -30)], thick="0.5"),
                   poly([(-45, 14), (-52, -4), (-38, -4), (-45, 14)], fill=C, line=C), poly([(25, -14), (18, 4), (32, 4), (25, -14)], fill=C, line=C),
                   lamp("{{62, 50}, {88, 30}}", "Rising"), lamp("{{62, -30}, {88, -50}}", "Falling")),
          protected='''      discrete Real rose(unit = "s", start = -1e10, fixed = true) "When U last rose (none yet: long before the start)";
      discrete Real fell(unit = "s", start = -1e10, fixed = true) "When U last fell (none yet: long before the start)";
'''),
    block("UpDownCounter", "Up-down counter, as a PLC's CTUD: Count goes up by 1 at each rise of Up and down by 1 at each rise of Down; both rising at the same time leave it as it is (one in, one out at once). Reset sets it to 0 and holds it there while it is 1. Count starts at Start; an Up or a Down of 1 at the start is a rise there (as in a PLC's first cycle); Down rising more often than Up takes it below 0",
          "      parameter Integer Start = 0 \"Count at the start\";\n"
          + rin("Up", pin_l(40), "", "Each rise counts up (a vehicle in, a part made)", boolean=True) + rin("Down", pin_l(0), "", "Each rise counts down (a vehicle out)", boolean=True)
          + rin("Reset", pin_l(-40), "", "1: Count 0, and held there", boolean=True)
          + '      Interfaces.IntegerOutput Count(start = Start, fixed = true) "The count" annotation(Placement(transformation(extent = %s)));\n' % pin_r(0),
          "      Count = if Reset then 0 else pre(Count) + (if Up and not pre(Up) then 1 else 0) - (if Down and not pre(Down) then 1 else 0);\n",
          block_ic(text("{{-92, 56}, {-40, 24}}", "CU"), text("{{-92, 16}, {-40, -16}}", "CD"), text("{{-92, -24}, {-40, -56}}", "R"),
                   live("{{-30, 22}, {92, -22}}", "String(Count)"))),
    '''    model StepChain "Step chain: a sequence of N steps. Start's rising edge enters step 1 from idle (or done); step i + 1 is entered when step i is active and Transition[i] holds, and from the last step, its transition holding, the chain is done; Reset goes back to idle (step 0) and holds it there. A Start of 1 at the start starts it there. Active and Done follow the chain one event iteration later, so a transition may read its own step (a step's time: an OnDelay on its Active). A step whose transition already holds as it is entered is passed in the same instant: its Active is 1 for that instant's event iteration alone, never in a recorded value, but what reacts to its edges (an EdgeDetector, a Latch) sees a rise and a fall"
''' + par("Integer", "N", "5", "", "Number of steps") + rin("Start", pin_l(80), "", "Rising edge (or 1 at the start): from idle or done to step 1", boolean=True) + rin("Reset", pin_l(-80), "", "1: back to idle (step 0), and held there", boolean=True)
    + '''      Interfaces.BooleanInput Transition[N] "Transition[i]: on from step i to step i + 1 (from the last: done)" annotation(Placement(transformation(extent = {{-120, 60}, {-100, -60}})));
      Interfaces.IntegerOutput Step(start = 0) "The active step 1..N; 0: idle" annotation(Placement(transformation(extent = %s)));
      Interfaces.BooleanOutput Active[N](each start = false) "Active[i]: step i is active" annotation(Placement(transformation(extent = {{100, 60}, {120, -60}})));
''' % pin_r(80) + rout("Done", pin_r(-80), "", "1 once the last step's transition has held, until the next start or Reset", boolean=True).replace("BooleanOutput Done ", "BooleanOutput Done(start = false) ") + '''    protected
      Boolean go = initial() and Start or edge(Start) "A start: Start's rise, or Start 1 at the start";
      Boolean next[N](each start = false, each fixed = true) "Each step's state as this event iteration leaves it: Active one iteration later, so that a transition may read its own step";
      Boolean nextDone(start = false, fixed = true) "Done, as this event iteration leaves it";
      Boolean idle = sum(if pre(next[i]) then 1 else 0 for i in 1:N) == 0 "No step active";
    equation
      // (each step a latch on its last value: entered when the step before it is active and its
      // transition holds, left when its own holds; in one instant through as many as hold)
      next[1] = not Reset and (idle and go or pre(next[1]) and not Transition[1]);
      for i in 2:N loop
        next[i] = not Reset and (pre(next[i - 1]) and Transition[i - 1] or pre(next[i]) and not Transition[i]);
      end for;
      nextDone = not Reset and (pre(next[N]) and Transition[N] or pre(nextDone) and not go);
      Active = pre(next);
      Done = pre(nextDone);
      Step = sum(if Active[i] then i else 0 for i in 1:N);
      %s;
    end StepChain;
''' % icon(rect("{{-100, 100}, {100, -100}}"), line([(0, 58), (0, -58)]), *[step_bar(k) for k in range(1, STEPS)], *[step_box(k) for k in range(1, STEPS + 1)],
           live("{{-90, -66}, {90, -94}}", 'if Done then "done" elseif Step > 0 then "step " + String(Step) else "idle"'), name("{{-150, 145}, {150, 110}}")),
])


# Sampled -----------------------------------------------------------------------------------------
# The control and logic blocks as a PLC's cyclic task runs them: every Ts its inputs read, its state
# one cycle on (integrals and lags by Euler, times by counting cycles), its outputs held until the
# next cycle. Their parameters, connectors and icons are their continuous twins'. What fabelica
# exports as C and as IEC 61131-3 Structured Text (rumoca's GALEC, eFMI's algorithm code): state
# only in `when sample`, pre() only of what it sets, arrays only in functions.
TWIN_TYPES = {"Selection": "Control", "TableInterpolation": "Control", "TableExtrapolation": "Control", "AlarmPriority": "Logic"}
def twin(pkg, cls, eqs, protected="", public=""):
    src = next(c for c in parts[pkg][1] if c.lstrip().startswith("model %s " % cls))
    desc = re.match(r'\s*model \w+ "([^"]*)"', src).group(1)
    head = re.split(r"\n    (?:protected|equation)\n", src)[0]
    keep = []
    for l in head.splitlines()[1:]:
        if not re.match(r"\s*(parameter |Interfaces\.)", l):
            continue
        code, q, rest = l.partition('"')
        for t, pkg_of in TWIN_TYPES.items():
            code = re.sub(r"(?<![.\w])%s\b" % t, pkg_of + "." + t, code)
        keep.append(code + q + rest)
    ic = re.search(r"\n(      annotation\(Icon\(.*\);)\n", src).group(1)
    return ('    model %s "%s. Sampled every Ts, as a PLC task runs it"\n' % (cls, desc) + "\n".join(keep) + "\n"
            + par("Real", "Ts", "0.1", "s", "Cycle time: the period of the PLC task it runs in")[:-2] + " annotation(Evaluate = true);\n" + public
            + ("    protected\n" + protected if protected else "")
            + "    equation\n      when sample(0, Ts) then\n" + "".join("        " + l + "\n" for l in eqs.strip().splitlines()) + "      end when;\n"
            + ic + "\n    end %s;\n" % cls)
FIRST = '      discrete Boolean first(start = true) "Its first cycle";\n'
SGN = '      parameter Real sgn = if DirectActing then -1.0 else 1.0 "-1: direct acting";\n'
def cycles(n, t, at_least, desc): return '      parameter Integer %s = max(%d, integer(ceil(%s/Ts - 1e-6))) "%s, in cycles";\n' % (n, at_least, t, desc)
PID_EQS = """
first = false;
e = sgn*(SP - PV);
P = Kp*e;
// (the derivative part: of PV as it acts, through a lag of TFilter, implicit so that any Ts is stable;
// from the first cycle on, so that it starts at 0)
x = if pre(first) then -sgn*PV else pre(x) + Ts/(TFilter + Ts)*(-sgn*PV - pre(x));
D = if pre(first) then 0.0 else Kp*Tv*(x - pre(x))/Ts;
hand = max(YMin, min(YMax, YManual));
holding = Hold and not Manual;
held = if pre(first) then max(YMin, min(YMax, YStart)) elseif holding and not pre(holding) then pre(Y) else pre(held);
// (the integral part: YStart at first; in manual what makes the output YManual; held, it stands, and
// released, it goes on from the held output; past a limit led back within Tn (back-calculation))
I = if pre(first) then YStart elseif Manual then hand - P - D - FF elseif holding then pre(I) elseif pre(holding) then held - P - D - FF
    else pre(I) + Ts*(Ki*e + Kaw*(pre(limited) - pre(v)));
v = P + I + D + FF;
limited = max(YMin, min(YMax, v));
Y = if Manual then hand elseif holding then held else limited;
"""
PID_PUBLIC = """      discrete Real e(start = 0) "Deviation, as it acts on the output";
      discrete Real P(unit = "%", start = 0) "Proportional part";
      discrete Real I(unit = "%", start = 0) "Integral part; in manual it follows, while held it stands, so that the change back is bumpless";
      discrete Real D(unit = "%", start = 0) "Derivative part";
"""
PID_PROTECTED = """      parameter Real Kaw(unit = "1/s") = if Tn > 0 then 1/Tn else 0.0 "At a limit the integral part is led back at this rate";
      parameter Real Ki(unit = "1/s") = if Tn > 0 then Kp/Tn else 0.0 "Gain of the integral part";
      parameter Real TFilter(unit = "s") = if Tv > 0 then max(Tv/max(FilterRatio, 1e-6), 1e-3) else 1.0 "Lag of the derivative part";
""" + SGN + FIRST + """      discrete Boolean holding(start = false) "Held: Hold, and not in manual";
      discrete Real x(start = 0) "PV as it acts, through the derivative part's lag";
      discrete Real v(unit = "%", start = 0) "The output before its limits";
      discrete Real limited(unit = "%", start = 0) "The output within its limits";
      discrete Real hand(unit = "%", start = 0) "The manual output within the limits";
      discrete Real held(unit = "%", start = 0) "The output held";
"""
parts["Sampled"] = ('"The controllers and logic blocks sampled every Ts, as a PLC\'s cyclic task runs them: each cycle its inputs read, its state one cycle on (integrals and lags by Euler, times by counted cycles), its outputs held until the next. Their continuous twins\' parameters and connectors, and a cycle time Ts. What fabelica exports as C and as IEC 61131-3 Structured Text; a diagram\'s continuous blocks are exported as these"', [
    twin("Control", "PIDController", PID_EQS, public=PID_PUBLIC, protected=PID_PROTECTED),
    twin("Control", "TwoPointController", """
On = sgn*PV < sgn*SP - Hysteresis/2 or pre(On) and sgn*PV < sgn*SP + Hysteresis/2;
Y = if On then 100.0 else 0.0;
""", protected=SGN),
    twin("Control", "SplitRange", """
Y1 = Fabelica.Internal.lim(100*(1 - U/max(Split - DeadBand/2, 1e-6)), 0, 100);
Y2 = Fabelica.Internal.lim(100*(U - Split - DeadBand/2)/max(100 - Split - DeadBand/2, 1e-6), 0, 100);
"""),
    twin("Control", "Selector", """
ahead = if Select == Control.Selection.Min then U1 - U2 else U2 - U1;
Y = U1 - (if Select == Control.Selection.Min then 1.0 else -1.0)*max(ahead, 0.0);
// (equal inputs, or within a rounding of each other, leave it as it was)
U2Selected = if ahead > 1e-6 then true elseif ahead < -1e-6 then false else pre(U2Selected);
""", protected='      discrete Real ahead(start = 0) "U2 before U1, by this much";\n'),
    twin("Control", "RatioStation", "Y = Ratio*U + Bias;\n"),
    twin("Control", "LeadLag", """
first = false;
// (U through the lag, implicit: stable at any Ts; at rest at the start)
L = if pre(first) then U else pre(L) + Ts/(max(TLag, 1e-6) + Ts)*(U - pre(L));
Y = K*(L + TLead*(U - L)/max(TLag, 1e-6));
""", protected=FIRST + '      discrete Real L(start = 0) "U through the lag";\n'),
    twin("Control", "DeadTime", """
first = false;
buffer = Fabelica.Internal.shifted(pre(buffer), U, pre(first));
Y = if T < Ts/2 then U elseif pre(first) then U else Fabelica.Internal.last(pre(buffer));
""", protected='      parameter Integer N = max(1, integer(T/Ts + 0.5)) "Its buffer: T in cycles (set before a run)";\n' + FIRST
     + '      discrete Real buffer[N](each start = 0) "U of the last N cycles, newest first";\n'),
    twin("Control", "SetpointRamp", """
first = false;
Y = if pre(first) then (if StartAtInput then U else YStart) else pre(Y) + max(-RateDown*Ts, min(RateUp*Ts, U - pre(Y)));
""", protected=FIRST),
    twin("Control", "LookupTable1D", "Y = Fabelica.Internal.interpolate(X, Table, U, Interpolation, Extrapolation);\n"),
    twin("Control", "LookupTable2D", "Y = Fabelica.Internal.interpolate2(X1, X2, Table, U1, U2, Extrapolation);\n"),
    twin("Logic", "LimitSwitch", """
Above = if UseUpperLimit then (if U > UpperLimit then true elseif U < UpperLimit - Hysteresis then false else pre(Above)) else false;
Below = if UseLowerLimit then (if U < LowerLimit then true elseif U > LowerLimit + Hysteresis then false else pre(Below)) else false;
"""),
    twin("Logic", "Latch", "Q = if ResetPriority then (if Reset then false elseif Set then true else pre(Q)) else (if Set then true elseif Reset then false else pre(Q));\n"),
    twin("Logic", "OnDelay", """
n = if not U then 0 elseif pre(n) > NT then NT + 1 else pre(n) + 1;
Y = U and n > NT;
Remaining = if U and not Y then (NT - n + 1)*Ts else 0.0;
""", protected=cycles("NT", "T", 0, "Its delay") + '      discrete Integer n(start = 0) "Cycles U has been 1, this one the first";\n'),
    twin("Logic", "OffDelay", """
m = if U then 0 elseif pre(m) > NT then NT + 1 else pre(m) + 1;
Y = U or m <= NT;
Remaining = if Y and not U then (NT - m + 1)*Ts else 0.0;
""", protected=cycles("NT", "T", 0, "Its delay") + '      discrete Integer m(start = NT + 1) "Cycles U has been 0, this one the first (from the start: long since)";\n'),
    twin("Logic", "Voter2oo3", """
Y = U1 and U2 or U1 and U3 or U2 and U3;
Discrepancy = (U1 or U2 or U3) and not (U1 and U2 and U3);
"""),
    twin("Logic", "EdgeDetector", """
first = false;
u = U;
// (a U of 1 in the first cycle: a rise, as in a PLC's first cycle)
r = if U and (pre(first) or not pre(u)) then NW elseif pre(r) > 0 then pre(r) - 1 else 0;
f = if not U and not pre(first) and pre(u) then NW elseif pre(f) > 0 then pre(f) - 1 else 0;
Rising = r > 0;
Falling = f > 0;
""", protected=cycles("NW", "Width", 1, "A pulse") + FIRST + """      discrete Boolean u(start = false) "U as this cycle saw it";
      discrete Integer r(start = 0) "Cycles left of the rising pulse";
      discrete Integer f(start = 0) "Cycles left of the falling pulse";
"""),
    # (the step chain: a cycle a step on at most; its outputs the state the last cycle left, so that a
    # transition may read its own step)
    twin("Logic", "StepChain", """
first = false;
started = Start;
k = Fabelica.Internal.stepAfter(pre(k), Transition, Start and (pre(first) or not pre(started)), Reset);
done = not Reset and (pre(k) == N and k == 0 or pre(done) and not (Start and not pre(started)));
Step = pre(k);
Done = pre(done);
Active = Fabelica.Internal.oneHot(pre(k), N);
""", protected=FIRST + """      discrete Boolean started(start = false) "Start as this cycle saw it";
      discrete Boolean done(start = false) "Done, as this cycle leaves it";
      discrete Integer k(start = 0) "The step this cycle leaves active (0: idle)";
"""),
])

# Sequence ---------------------------------------------------------------------------------------
# Sequences drawn as steps and transitions (a StateGraph's way of drawing, an SFC's branches), run as a
# PLC's cycle runs them, simulated and exported alike: each block in `when sample(0, Ts)`. A step's
# Active is the step at the cycle's start, so a condition may read any step (its own too) without a
# loop; a step is active from the cycle after its transition fires. In one cycle all flows one way:
# a step's Active (pre: what the cycle before left) -> its transitions' Want -> the step's Grant (the
# first of its out ports that wants: their order its priority) -> the transitions' Fire (each of its
# steps granted it: a join fires only where no step's other transition of more priority does) ->
# the steps it leaves and enters. (rumoca: a block's when-clause read by another's in the same tick
# while it reads that one's comes a tick late, so a transition times its steps itself, by cycles,
# and reads only their Active; a port array of size 0, an end step's or a first step's, only in a
# branch of a structural if, as rumoca flattens no field of an empty array and keeps no empty one in
# a when.)
SEQ = "{63, 63, 70}"
SEQ_CONNECTORS = '''    connector StepOut "A step's port to a transition that leaves it: its Active and Grant to it, the transition's Want and Fire from it"
      output Boolean Active "The step is active, as the cycle starts";
      output Boolean Grant "The step lets this transition fire: of its transitions that want to, the first by port";
      input Boolean Want "The transition wants to fire: its steps active, its wait over, its condition holding";
      input Boolean Fire "The transition fires: the step is left";
      annotation(Icon(graphics = {Polygon(points = {{-80, 80}, {80, 0}, {-80, -80}, {-80, 80}}, lineColor = %(c)s, fillColor = %(c)s, fillPattern = FillPattern.Solid)}));
    end StepOut;
    connector StepIn "A step's port from a transition that enters it"
      input Boolean Fire "The transition fires: the step is entered";
      annotation(Icon(graphics = {Polygon(points = {{-80, 80}, {80, 0}, {-80, -80}, {-80, 80}}, lineColor = %(c)s, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
    end StepIn;
    connector TransitionIn "A transition's port from a step it leaves: to the step's outPort[i]"
      input Boolean Active;
      input Boolean Grant;
      output Boolean Want;
      output Boolean Fire;
      annotation(Icon(graphics = {Polygon(points = {{-80, 80}, {80, 0}, {-80, -80}, {-80, 80}}, lineColor = %(c)s, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
    end TransitionIn;
    connector TransitionOut "A transition's port to a step it enters: to the step's inPort[i]"
      output Boolean Fire;
      annotation(Icon(graphics = {Polygon(points = {{-80, 80}, {80, 0}, {-80, -80}, {-80, 80}}, lineColor = %(c)s, fillColor = %(c)s, fillPattern = FillPattern.Solid)}));
    end TransitionOut;
''' % {"c": SEQ}
SEQ_INTERNAL = '''    package Internal "What the steps and transitions are made of"
      function anyTrue "Whether any of u is true"
        input Boolean u[:];
        output Boolean y;
      algorithm
        y := false;
        for i in 1:size(u, 1) loop
          y := y or u[i];
        end for;
      end anyTrue;

      function allTrue "Whether all of u are true"
        input Boolean u[:];
        output Boolean y;
      algorithm
        y := true;
        for i in 1:size(u, 1) loop
          y := y and u[i];
        end for;
      end allTrue;

      function firstTrue "u's first true element alone: the transition of most priority that wants to fire"
        input Boolean u[:];
        output Boolean y[size(u, 1)];
      protected
        Boolean seen;
      algorithm
        seen := false;
        for i in 1:size(u, 1) loop
          y[i] := u[i] and not seen;
          seen := seen or u[i];
        end for;
      end firstTrue;
    end Internal;
'''
SEQ_TS = par("Real", "Ts", "0.1", "s", "Cycle time: the period of the PLC task it runs in")[:-2] + " annotation(Evaluate = true);\n"
# (a step in a superstate (SuperStep) is left when it is aborted: its Reset = Abort there. Its
# transitions are then not let fire, so that the abort goes before all of them; a transition into
# it in that cycle enters it all the same, as a superstate aborted into itself does)
SEQ_RESET = '      input Boolean Reset = false "Left at once, none of its transitions let fire: in a SuperStep, Reset = Abort, its abort; the InitialStep\'s Reset signal: the whole sequence back to its initial position" annotation(Dialog(group = "Reset"));\n'
# (an InitialStep's Reset: the sequence's initial position, entered and held; every step's Reset bound to
# the same signal resets the whole sequence from outside, as a PLC's SFC init does)
SEQ_HOME = '      input Boolean Reset = false "Initial position: while it holds, this step is entered and held, none of its transitions let fire; every step of the sequence with Reset bound to the same signal resets the whole sequence" annotation(Dialog(group = "Reset"));\n'
def seq_bar(x, n): return "Line(points = %s, color = %s, visible = DynamicSelect(false, %s > 1))" % (pts([(x, 40), (x, -40)]), SEQ, n)
def seq_bars(x, n): return [seq_bar(x, n), seq_bar(x + (6 if x < 0 else -6), n)]
def seq_step(cls, initial, service=False):
    desc = ("The first step of a sequence: active at the start, and its initial position: Reset enters it and holds it there" if initial else "A recipe's step: while active, it calls the procedure of a PEA its Service is connected to (a Procedure's Call[i]) in the POL's place, its Values (TargetLevel = 1.2) the procedure's parameters' by their names, written and applied as it is entered; Done once the service has completed (the service is reset once it is left). Further a step of a sequence" if service else "A step of a sequence") + (
        ": entered when one of its transitions in (inPort[1..nIn]) fires, left when one of its transitions out (outPort[1..nOut]) does, the first port the one of most priority. "
        "Active is the step as each cycle starts: from the cycle after the transition that enters it. nIn = 0: a step that none enters (a sequence's first); nOut = 0: an end step, left by none")
    svc = ('      parameter String Values = "" "Its procedure\'s parameters\' values, by their names: TargetLevel = 1.2, Slow = 0.8" annotation(Dialog(group = "Recipe"));\n'
           '      Fabelica.Automation.MTP.CallPort Service "To the procedure it calls: a Procedure\'s Call[i]" annotation(Placement(transformation(extent = {{-10, 100}, {10, 120}})));\n'
           '      output Boolean Done(start = false, fixed = true) "Its service has completed the procedure (while it is active)";\n') if service else ""
    return block(cls, desc, svc +
        '      parameter Integer nIn = 1 "Transitions that enter it: inPort[1..nIn]; 0, none (set before a run)" annotation(Evaluate = true);\n'
        '      parameter Integer nOut = 1 "Transitions that leave it: outPort[1..nOut], outPort[1] the one of most priority; 0, none: an end step (set before a run)" annotation(Evaluate = true);\n'
        + SEQ_TS + (SEQ_HOME if initial else SEQ_RESET)
        + '      StepIn inPort[nIn] "From the transitions that enter it" annotation(Placement(transformation(extent = {{-120, 40}, {-100, -40}})));\n'
        + '      StepOut outPort[nOut] "To the transitions that leave it, outPort[1] the one of most priority" annotation(Placement(transformation(extent = {{100, 40}, {120, -40}})));\n'
        + rout("Active", pin_b(0), "", "The step is active, as the cycle starts", boolean=True, rot=-90).replace("BooleanOutput Active ", "BooleanOutput Active(start = %s, fixed = true) " % ("true" if initial else "false")),
        '''      when sample(0, Ts) then
        Active = pre(x);
        if nOut == 1 then
          g = {outPort[1].Want and not Reset};
          left = outPort[1].Fire;
        elseif nOut > 1 then
          g = Internal.firstTrue(outPort.Want and fill(not Reset, nOut));
          left = Internal.anyTrue(outPort.Fire);
        else
          g = {false};
          left = false;
        end if;
        if nIn == 1 then
          entered = inPort[1].Fire;
        elseif nIn > 1 then
          entered = Internal.anyTrue(inPort.Fire);
        else
          entered = false;
        end if;
        x = %s;%s
      end when;
      for i in 1:nOut loop
        outPort[i].Active = Active;
        outPort[i].Grant = g[i];
      end for;
%s''' % (("Active and not left or entered or Reset" if initial else "Active and not left and not Reset or entered",) + (("\n        Done = Active and Service.State == Fabelica.Automation.MTP.Types.Completed;", "      Service.Present = true;\n      Service.Request = Active;\n      Service.Abort = Active and Reset;\n") if service else ("", ""))),
        icon(rect("{{-60, 60}, {60, -60}}", fill=state("Active")),
             *([rect("{{-50, 50}, {50, -50}}", pat="None")] if initial else []),
             *(["Line(points = %s, color = {91, 33, 182})" % pts([(0, 60), (0, 100)]), text("{{-56, 40}, {56, -40}}", "S", "{91, 33, 182}"), vis(text("{{-150, -95}, {150, -125}}", "%Values"), 'visible = DynamicSelect(true, Values <> "")')] if service else []),
             "Line(points = %s, color = %s, visible = DynamicSelect(true, nIn > 0))" % (pts([(-100, 0), (-60, 0)]), SEQ),
             "Line(points = %s, color = %s, visible = DynamicSelect(true, nOut > 0))" % (pts([(60, 0), (100, 0)]), SEQ),
             seq_bar(-100, "nIn"), seq_bar(100, "nOut"), name("{{-150, 115}, {150, 85}}")),
        protected='''      discrete Boolean x(start = %s, fixed = true) "Active, as this cycle leaves it";
      discrete Boolean entered(start = false, fixed = true) "A transition into it fires this cycle";
      discrete Boolean left(start = false, fixed = true) "A transition out of it fires this cycle";
      discrete Boolean g[max(nOut, 1)](each start = false, each fixed = true) "Which of its transitions it lets fire this cycle";
''' % ("true" if initial else "false"))
# A superstate (#22): a part of a sequence one level deeper, a class that extends SuperStep. Outside
# a step (inPort, outPort, Active) and abortPort, whose transition may fire from any step inside and
# goes before every other: it resets them all (each one's Reset = Abort) in the cycle it fires.
# Inside, enter leads to its first step and its end step to leave, whose transitions are outPort's.
def seq_super():
    desc = ("A superstate: a part of a sequence one level deeper, a class that extends this one (Create superstate on its steps and transitions). "
        "Outside it is a step: entered when one of its transitions in (inPort[1..nIn]) fires, left when one of its transitions out (outPort[1..nOut], from its end step) does, "
        "or aborted by a transition at abortPort[1..nAbort] (abortPort[1] of most priority), which may fire whichever of its steps is active and goes before all other transitions of them (nAbort = 0: none, aborted only with the superstate it is in). "
        "Inside, enter leads to its first step and its end step to leave; each of its steps, and a superstate inside it, has Reset = Abort, which leaves them all in the cycle it is aborted. "
        "Active: one of its steps is active, as the cycle starts. Aborted into itself, it enters its first step anew the cycle after: Active in that cycle, with none of its steps yet, and its aborts' waits (WaitTime) start anew. Left and entered again in one cycle, it stays active and their waits run on, as a step's transitions' do: a timeout for each pass needs a step between its way out and its way back in. Inside another superstate it has Reset = Abort too: aborted with that one")
    return block("SuperStep", desc,
        '      parameter Integer nIn = 1 "Transitions that enter it: inPort[1..nIn] (set before a run)" annotation(Evaluate = true);\n'
        '      parameter Integer nOut = 1 "Transitions that leave it from its end step: outPort[1..nOut], outPort[1] the one of most priority; 0, none: left only by its abort, set in its class (extends SuperStep(nOut = 0)), whose end step then leads to no leave (set before a run)" annotation(Evaluate = true);\n'
        + '      parameter Integer nAbort = 1 "Transitions that abort it: abortPort[1..nAbort], abortPort[1] the one of most priority; 0, none: aborted only with the superstate it is in (set before a run)" annotation(Evaluate = true);\n'
        + SEQ_TS
        + '      input Boolean Reset = false "Aborted with the superstate it is in: there, Reset = Abort; the InitialStep\'s Reset signal: the whole sequence back to its initial position" annotation(Dialog(group = "Reset"));\n'
        + '      StepIn inPort[nIn] "From the transitions that enter it" annotation(Placement(transformation(extent = {{-120, 40}, {-100, -40}})));\n'
        + '      StepOut outPort[nOut] "To the transitions that leave it from its end step, outPort[1] the one of most priority" annotation(Placement(transformation(extent = {{100, 40}, {120, -40}})));\n'
        + '      StepOut abortPort[nAbort] "To the transition that aborts it: it may fire whichever of its steps is active, and goes before every other" annotation(Placement(transformation(extent = {{100, -80}, {120, -60}})));\n'
        + rout("Active", pin_b(0), "", "One of its steps is active, as the cycle starts (or, aborted into itself, the first is entered anew)", boolean=True, rot=-90).replace("BooleanOutput Active ", "BooleanOutput Active(start = false, fixed = true) ")
        + '      discrete Boolean Abort(start = false, fixed = true) "Aborted this cycle, by its abortPort or with the superstate it is in: each step inside is left (its Reset = Abort)";\n',
        """      when sample(0, Ts) then
        Active = pre(x);
        if nAbort == 1 then
          ga = {abortPort[1].Want and not Reset};
          Abort = abortPort[1].Fire or Reset;
        elseif nAbort > 1 then
          ga = Internal.firstTrue(abortPort.Want and fill(not Reset, nAbort));
          Abort = Internal.anyTrue(abortPort.Fire) or Reset;
        else
          ga = {false};
          Abort = Reset;
        end if;
        if nIn == 1 then
          entered = inPort[1].Fire;
        elseif nIn > 1 then
          entered = Internal.anyTrue(inPort.Fire);
        else
          entered = false;
        end if;
        x = Active and not (leave.Fire or Abort) or entered;
        again = entered and Abort;
        anew = pre(again);
        // (its transitions out: the first that wants, as a step's)
        if nOut > 1 then
          gOut = Internal.firstTrue(outPort.Want);
        else
          gOut = {nOut == 1};
        end if;
      end when;
      // (entered in the cycle it is aborted, aborted into itself: its first step the cycle after, entered
      // anew, its transitions' waits from 0)
      if nIn == 1 then
        enter.Fire = (inPort[1].Fire or anew) and not Abort;
      elseif nIn > 1 then
        enter.Fire = (Internal.anyTrue(inPort.Fire) or anew) and not Abort;
      else
        enter.Fire = false;
      end if;
      if nOut == 1 then
        outPort[1].Active = leave.Active;
        outPort[1].Grant = leave.Grant;
        leave.Want = outPort[1].Want;
        leave.Fire = outPort[1].Fire;
      elseif nOut > 1 then
        for i in 1:nOut loop
          outPort[i].Active = leave.Active;
          outPort[i].Grant = leave.Grant and gOut[i];
        end for;
        leave.Want = Internal.anyTrue(outPort.Want);
        leave.Fire = Internal.anyTrue(outPort.Fire);
      else
        // (none leaves it: its end step's port none, what it would give false)
        leave.Want = false;
        leave.Fire = false;
        leave.Active = false;
        leave.Grant = false;
      end if;
      // (aborted into itself: its aborts' steps not active in the cycle it is entered anew, before its
      // first step is, their waits from 0; left and entered in one cycle, its first step active at once,
      // they run on as a step's transitions' do)
      for i in 1:nAbort loop
        abortPort[i].Active = Active and not anew;
        abortPort[i].Grant = ga[i];
      end for;
""",
        icon(rect("{{-60, 60}, {60, -60}}", fill=state("Active")),
             rect("{{-36, 46}, {36, 16}}", pat="None"), "Line(points = %s, color = %s)" % (pts([(0, 16), (0, -16)]), SEQ), rect("{{-36, -16}, {36, -46}}", pat="None"),
             "Line(points = %s, color = %s, visible = DynamicSelect(true, nIn > 0))" % (pts([(-100, 0), (-60, 0)]), SEQ),
             "Line(points = %s, color = %s, visible = DynamicSelect(true, nOut > 0))" % (pts([(60, 0), (100, 0)]), SEQ),
             "Line(points = %s, color = %s, pattern = LinePattern.Dash, visible = DynamicSelect(true, nAbort > 0))" % (pts([(60, -50), (80, -70), (100, -70)]), SEQ),
             seq_bar(-100, "nIn"), seq_bar(100, "nOut"), name("{{-150, 115}, {150, 85}}")),
        protected="""      TransitionOut enter "To its first step's inPort: fires as it is entered";
      TransitionIn leave "From its end step's outPort: its transitions out (outPort) as that step's";
      discrete Boolean x(start = false, fixed = true) "Active, as this cycle leaves it";
      discrete Boolean entered(start = false, fixed = true) "A transition into it fires this cycle";
      discrete Boolean ga[max(nAbort, 1)](each start = false, each fixed = true) "Which of its aborts may fire: before every other transition, unless the superstate it is in is aborted";
      discrete Boolean again(start = false, fixed = true) "Entered in the cycle it is aborted: its first step entered the cycle after";
      discrete Boolean anew(start = false, fixed = true) "Aborted into itself the cycle before: its first step entered anew this cycle, its aborts' waits from 0";
      discrete Boolean gOut[max(nOut, 1)](each start = false, each fixed = true) "Which of its transitions out its end step lets fire";
""").replace("    model SuperStep", "    partial model SuperStep", 1)
def seq_transition(cls, signal):
    desc = ("A transition of a sequence, its condition a signal" if signal else "A transition of a sequence, its condition an expression") + (
        ": it fires once all its steps (inPort[1..nIn], more than one: a join) are active, have been for WaitTime, its Condition holds and each of its steps lets it "
        "(of a step's transitions that want to, the one at its first port); it then leaves them and enters its steps out (outPort[1..nOut], more than one: parallel branches). One cycle each")
    cond = (rin("Condition", "{{-10, -70}, {10, -50}}", "", "It may fire while this is 1", boolean=True, rot=90)
            if signal else '      input Boolean Condition = true "It may fire while this holds: an expression of the diagram\'s signals" annotation(Dialog(group = "Fire condition"));\n')
    return block(cls, desc,
        '      parameter Integer nIn = 1 "Steps it leaves: inPort[1..nIn]; more than one, they join (set before a run)" annotation(Evaluate = true);\n'
        '      parameter Integer nOut = 1 "Steps it enters: outPort[1..nOut]; more than one, parallel branches start (set before a run)" annotation(Evaluate = true);\n'
        + par("Real", "WaitTime", "0", "s", "How long its steps must have been active before it may fire")
        + SEQ_TS + cond
        + '      TransitionIn inPort[nIn] "From the steps it leaves, each to a step\'s outPort[i]" annotation(Placement(transformation(extent = {{-120, 40}, {-100, -40}})));\n'
        + '      TransitionOut outPort[nOut] "To the steps it enters, each to a step\'s inPort[i]" annotation(Placement(transformation(extent = {{100, 40}, {120, -40}})));\n'
        + '      output Boolean Fire(start = false, fixed = true) "1 for the cycle it fires";\n',
        '''      when sample(0, Ts) then
        if nIn == 1 then
          n = if inPort[1].Active then pre(n) + 1 else 0;
          Fire = Want and inPort[1].Grant;
        else
          n = if Internal.allTrue(inPort.Active) then pre(n) + 1 else 0;
          Fire = Want and Internal.allTrue(inPort.Grant);
        end if;
        Want = Condition and n > NW;
      end when;
      for i in 1:nIn loop
        inPort[i].Want = Want;
        inPort[i].Fire = Fire;
      end for;
      for i in 1:nOut loop
        outPort[i].Fire = Fire;
      end for;
''',
        icon(line([(-100, 0), (100, 0)], color=SEQ), rect("{{-7, 50}, {7, -50}}", fill=SEQ, line=SEQ),
             *seq_bars(-100, "nIn"), *seq_bars(100, "nOut"),
             # (its condition where one is written, else its wait where it has one: upright, beside the bar)
             *([] if signal else [vis(text("{{-150, -105}, {150, -135}}", "%Condition"), "visible = DynamicSelect(true, not Condition)")]),
             vis(text("{{-150, -105}, {150, -135}}" if not signal else "{{0, -80}, {120, -110}}", "%WaitTime s"), "visible = DynamicSelect(false, WaitTime > 0%s)" % ("" if signal else " and Condition")),
             name("{{-150, 110}, {150, 80}}")),
        protected='''      parameter Integer NW = integer(ceil(WaitTime/Ts - 1e-6)) "WaitTime, in cycles";
      discrete Integer n(start = 0, fixed = true) "Cycles its steps have all been active, this one the first";
      discrete Boolean Want(start = false, fixed = true) "Its steps are active, its wait is over and its condition holds";
''')
parts["Sequence"] = ('"Sequences drawn as steps and transitions: alternative branches (a step with transitions out at several ports, the first of most priority), parallel branches (a transition into several steps) and their joins (a transition out of several). Run as a PLC\'s cycle runs them, each block every Ts, a transition a cycle at most per step; simulated and exported as C and Structured Text alike. A step\'s Active is the step as the cycle starts, so a condition may read any step. A recipe\'s ServiceStep calls a procedure of a PEA (MTP) in the POL\'s place, its chain exported as BatchML. A SuperStep is a part of a sequence one level deeper, which a transition may abort as a whole"', [
    SEQ_CONNECTORS, SEQ_INTERNAL,
    seq_step("InitialStep", True), seq_step("Step", False), seq_step("ServiceStep", False, service=True), seq_super(),
    seq_transition("Transition", False), seq_transition("TransitionWithSignal", True),
])

# Predictive ---------------------------------------------------------------------------------------
# Model predictive control: a block that each cycle predicts, by a model the user gives as a function
# (dx/dt = f(x, u, d, p), y = g(x, p)), how its controlled variable goes over a horizon for a plan of
# moves of its manipulated variable, and sends the first move of the plan of least cost. The model a
# function argument of the block's own functions (rumoca resolves a replaceable function a nested
# function calls by its default, not as redeclared; as an argument it is the redeclared one), its loops
# over array sizes (Steps, Moves): as GALEC exports them, C and Structured Text.
PRED_FUNCTIONS = '''    partial function Derivative "A predictive controller's model: dx[i]/dt, the derivative of the state's i-th element, from the state x, the manipulated variable u, the disturbance d (as the controller estimates it) and the parameters p (a number, not an array: as OpenModelica calls a function argument)"
      input Real x[:] "State";
      input Real u "Manipulated variable";
      input Real d "Disturbance, as estimated";
      input Real p[:] "Parameters";
      input Integer i "The state's element whose derivative";
      output Real dxi "dx[i]/dt";
    end Derivative;

    partial function Output "A predictive controller's model: the controlled variable from the state x and the parameters p"
      input Real x[:] "State";
      input Real p[:] "Parameters";
      output Real y "Controlled variable";
    end Output;

    function TankLevel "Model of a tank's level x[1] in m: feed p[2] m3/h at u = 100 %, outflow p[3] m3/h at a level of 1 m (with the root of the level), cross section p[1] m2; the disturbance d a flow in m3/s besides"
      extends Derivative;
    algorithm
      dxi := (p[2]/3600.0*u/100.0 - p[3]/3600.0*sqrt(max(x[1], 0.0)) + d)/p[1];
    end TankLevel;

    function FirstOrderLag "Model of a first-order lag: x[1] towards p[1]*u in p[2] s, the disturbance d added to its input"
      extends Derivative;
    algorithm
      dxi := (p[1]*(u + d) - x[1])/max(p[2], 1e-6);
    end FirstOrderLag;

    function FirstState "The controlled variable: the first state"
      extends Output;
    algorithm
      y := x[1];
    end FirstState;

    function rk4 "The state after dt: a Runge-Kutta step of the model f"
      input Real x[:];
      input Real u;
      input Real d;
      input Real p[:];
      input Real dt;
      input Derivative f;
      output Real next[size(x, 1)];
    protected
      Real k1[size(x, 1)];
      Real k2[size(x, 1)];
      Real k3[size(x, 1)];
      Real k4[size(x, 1)];
      Real xs[size(x, 1)] "Where a slope is taken";
    algorithm
      for i in 1:size(x, 1) loop
        k1[i] := f(x, u, d, p, i);
      end for;
      xs := x + dt/2.0*k1;
      for i in 1:size(x, 1) loop
        k2[i] := f(xs, u, d, p, i);
      end for;
      xs := x + dt/2.0*k2;
      for i in 1:size(x, 1) loop
        k3[i] := f(xs, u, d, p, i);
      end for;
      xs := x + dt*k3;
      for i in 1:size(x, 1) loop
        k4[i] := f(xs, u, d, p, i);
      end for;
      next := x + dt/6.0*(k1 + 2.0*k2 + 2.0*k3 + k4);
    end rk4;

    function cost "The cost of a plan of moves u from the state x0: at each prediction step the controlled variable's deviation from r (its weight w) and its passing yMin or yMax, each move's change"
      input Real x0[:];
      input Real u[:] "The plan: its moves, each held for size(w, 1) prediction steps";
      input Real uPrev "The move before";
      input Real r "Set point";
      input Real d;
      input Real p[:];
      input Real w[:] "A move's prediction steps' weights";
      input Real dt "A prediction step";
      input Real uSpan;
      input Real yMin;
      input Real yMax;
      input Real wMove;
      input Real wLimit;
      input Derivative f;
      input Output g;
      output Real J;
    protected
      Real x[size(x0, 1)];
      Real y;
      Real over;
      Real move;
      Real before;
    algorithm
      // (each index a loop's own: nothing that can fault, as C code taken back on a fault needs)
      x := x0;
      J := 0.0;
      before := uPrev;
      for k in 1:size(u, 1) loop
        move := (u[k] - before)/uSpan;
        J := J + wMove*move*move;
        before := u[k];
        for j in 1:size(w, 1) loop
          x := rk4(x, u[k], d, p, dt, f);
          y := g(x, p);
          over := max(0.0, y - yMax) + max(0.0, yMin - y);
          J := J + w[j]*(y - r)*(y - r) + wLimit*over*over;
        end for;
      end for;
    end cost;

    function plan "The plan of least cost, each move between uMin and uMax: coordinate descent from uStart, three sweeps; a move's range on a grid of nine points, then a golden section search in the cells beside the best (where it stood, or a grid point); never worse than where it stood"
      input Real x0[:];
      input Real uStart[:] "Where it starts: last cycle's plan, one on";
      input Real uPrev;
      input Real r;
      input Real d;
      input Real p[:];
      input Real w[:];
      input Real dt;
      input Real uMin;
      input Real uMax;
      input Real yMin;
      input Real yMax;
      input Real wMove;
      input Real wLimit;
      input Derivative f;
      input Output g;
      output Real u[size(uStart, 1)];
    protected
      Real lo;
      Real hi;
      Real a;
      Real b;
      Real fa;
      Real fb;
      Real ua[size(uStart, 1)];
      Real ub[size(uStart, 1)];
      Real span;
      Real best;
      Real fbest;
    algorithm
      span := max(uMax - uMin, 1e-9);
      for k in 1:size(u, 1) loop
        u[k] := min(uMax, max(uMin, uStart[k]));
      end for;
      for sweep in 1:3 loop
        for m in 1:size(u, 1) loop
          for j in 1:size(u, 1) loop
            ua[j] := u[j];
            ub[j] := u[j];
          end for;
          // (the best so far: where it stands, then the grid's points; its cost not finite, a NaN
          // or overflowed, the largest number, which any finite one betters)
          best := u[m];
          fa := cost(x0, ua, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
          fbest := if fa <= 1.7976931348623157e308 then fa else 1.7976931348623157e308;
          for i in 0:8 loop
            ua[m] := uMin + i*(uMax - uMin)/8.0;
            fa := cost(x0, ua, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
            if fa < fbest then
              best := ua[m];
              fbest := fa;
            end if;
          end for;
          lo := max(uMin, best - (uMax - uMin)/8.0);
          hi := min(uMax, best + (uMax - uMin)/8.0);
          a := hi - 0.6180339887*(hi - lo);
          b := lo + 0.6180339887*(hi - lo);
          ua[m] := a;
          ub[m] := b;
          fa := cost(x0, ua, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
          fb := cost(x0, ub, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
          for k in 1:16 loop
            if fa < fb then
              hi := b;
              b := a;
              fb := fa;
              a := hi - 0.6180339887*(hi - lo);
              ua[m] := a;
              fa := cost(x0, ua, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
            else
              lo := a;
              a := b;
              fa := fb;
              b := lo + 0.6180339887*(hi - lo);
              ub[m] := b;
              fb := cost(x0, ub, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
            end if;
          end for;
          ua[m] := (lo + hi)/2.0;
          fa := cost(x0, ua, uPrev, r, d, p, w, dt, span, yMin, yMax, wMove, wLimit, f, g);
          u[m] := if fa < fbest then ua[m] else best;
        end for;
      end for;
    end plan;

    function observed "The state as the measurement corrects the prediction: x + L*e, e the measurement less the prediction"
      input Real x[:];
      input Real L[size(x, 1)];
      input Real e;
      output Real corrected[size(x, 1)];
    algorithm
      corrected := x + L*e;
    end observed;

    function shiftedPlan "Last cycle's plan one move on: where this cycle's search starts"
      input Real u[:];
      output Real next[size(u, 1)];
    algorithm
      for k in 1:size(u, 1) - 1 loop
        next[k] := u[k + 1];
      end for;
      next[size(u, 1)] := u[size(u, 1)];
    end shiftedPlan;

    function firstMove "A plan's first move"
      input Real u[:];
      output Real y;
    algorithm
      y := u[1];
    end firstMove;

    function linearStep "The step of a linear model x' = A x + B v over a time t, v held: Phi = exp(A t) and Gam, its integral times B; by scaling and squaring (a Taylor series of order 12 of A h, h = t/2^s, then s doublings), exact for any t, however fast the model's modes"
      input Real A[:, :];
      input Real B[size(A, 1)];
      input Real t;
      output Real Phi[size(A, 1), size(A, 1)];
      output Real Gam[size(A, 1)];
    protected
      Real h;
      Real nrm;
      Real row;
      Real s "The doublings (a Real: no Integer to overflow)";
      Real P[size(A, 1), size(A, 1)] "The sum of (A h)^k/(k + 1)!";
      Real T[size(A, 1), size(A, 1)];
      Real g[size(A, 1)];
    algorithm
      // (h = t/2^s: the norm of A h at most 0.5)
      nrm := 0.0;
      for i in 1:size(A, 1) loop
        row := 0.0;
        for j in 1:size(A, 1) loop
          row := row + abs(A[i, j]);
        end for;
        nrm := max(nrm, row*abs(t));
      end for;
      h := t;
      s := 0.0;
      for k in 1:60 loop
        if nrm > 0.5 then
          nrm := nrm/2.0;
          h := h/2.0;
          s := s + 1.0;
        end if;
      end for;
      // (P by Horner's scheme: I + A h/2 (I + A h/3 (... (I + A h/13))))
      for i in 1:size(A, 1) loop
        for j in 1:size(A, 1) loop
          P[i, j] := if i == j then 1.0 else 0.0;
        end for;
      end for;
      for k in 1:12 loop
        for i in 1:size(A, 1) loop
          for j in 1:size(A, 1) loop
            T[i, j] := 0.0;
            for l in 1:size(A, 1) loop
              T[i, j] := T[i, j] + A[i, l]*P[l, j];
            end for;
          end for;
        end for;
        for i in 1:size(A, 1) loop
          for j in 1:size(A, 1) loop
            P[i, j] := (if i == j then 1.0 else 0.0) + h*T[i, j]/(14.0 - k);
          end for;
        end for;
      end for;
      // (Phi = I + A h P, Gam = h P B)
      for i in 1:size(A, 1) loop
        g[i] := 0.0;
        for j in 1:size(A, 1) loop
          T[i, j] := 0.0;
          for l in 1:size(A, 1) loop
            T[i, j] := T[i, j] + A[i, l]*P[l, j];
          end for;
          g[i] := g[i] + P[i, j]*B[j];
        end for;
      end for;
      for i in 1:size(A, 1) loop
        Gam[i] := h*g[i];
        for j in 1:size(A, 1) loop
          Phi[i, j] := (if i == j then 1.0 else 0.0) + h*T[i, j];
        end for;
      end for;
      // (s doublings: Gam(2 h) = Gam(h) + Phi(h) Gam(h), Phi(2 h) = Phi(h)^2)
      for k in 1:60 loop
        if k <= s then
          for i in 1:size(A, 1) loop
            g[i] := Gam[i];
            for j in 1:size(A, 1) loop
              g[i] := g[i] + Phi[i, j]*Gam[j];
              T[i, j] := 0.0;
              for l in 1:size(A, 1) loop
                T[i, j] := T[i, j] + Phi[i, l]*Phi[l, j];
              end for;
            end for;
          end for;
          for i in 1:size(A, 1) loop
            Gam[i] := g[i];
            for j in 1:size(A, 1) loop
              Phi[i, j] := T[i, j];
            end for;
          end for;
        end if;
      end for;
    end linearStep;

    function stepState "A linear model's state step over a time t: exp(A t)"
      input Real A[:, :];
      input Real t;
      output Real Phi[size(A, 1), size(A, 1)];
    protected
      Real Gam[size(A, 1)];
    algorithm
      (Phi, Gam) := linearStep(A, fill(0.0, size(A, 1)), t);
    end stepState;

    function stepInput "A linear model's input step over a time t, the input held: the integral of exp(A s) over 0..t, times B"
      input Real A[:, :];
      input Real B[size(A, 1)];
      input Real t;
      output Real Gam[size(A, 1)];
    protected
      Real Phi[size(A, 1), size(A, 1)];
    algorithm
      (Phi, Gam) := linearStep(A, B, t);
    end stepInput;

    function linearNext "A linear model's state a step on: Phi x + Gam v + f"
      input Real x[:];
      input Real Phi[size(x, 1), size(x, 1)];
      input Real Gam[size(x, 1)];
      input Real v "The input, as its deviation from the operating point";
      input Real f[size(x, 1)] "The drift's step";
      output Real next[size(x, 1)];
    algorithm
      for i in 1:size(x, 1) loop
        next[i] := Gam[i]*v + f[i];
        for j in 1:size(x, 1) loop
          next[i] := next[i] + Phi[i, j]*x[j];
        end for;
      end for;
    end linearNext;

    function linearOutput "A linear model's output: y0 + C x + D v"
      input Real x[:];
      input Real C[size(x, 1)];
      input Real D;
      input Real v "The input, as its deviation from the operating point";
      input Real y0;
      output Real y;
    algorithm
      y := y0 + D*v;
      for i in 1:size(x, 1) loop
        y := y + C[i]*x[i];
      end for;
    end linearOutput;

    function stepResponses "A linear model's controlled variable at each prediction step [move k, its step j] for a unit of move m alone (held over its part of the horizon, 0 elsewhere): G[k, j, m]"
      input Real Phi[:, :];
      input Real Gam[size(Phi, 1)];
      input Real C[size(Phi, 1)];
      input Real D;
      input Real u[:] "A plan (its size: the moves)";
      input Real w[:] "A move's steps' weights (their number: the steps)";
      output Real G[size(u, 1), size(w, 1), size(u, 1)];
    protected
      Real x[size(Phi, 1)];
      Real xn[size(Phi, 1)];
      Real v;
    algorithm
      for m in 1:size(u, 1) loop
        for i in 1:size(Phi, 1) loop
          x[i] := 0.0;
        end for;
        for k in 1:size(u, 1) loop
          v := if k == m then 1.0 else 0.0;
          for j in 1:size(w, 1) loop
            for i in 1:size(Phi, 1) loop
              xn[i] := Gam[i]*v;
              for l in 1:size(Phi, 1) loop
                xn[i] := xn[i] + Phi[i, l]*x[l];
              end for;
            end for;
            G[k, j, m] := D*v;
            for i in 1:size(Phi, 1) loop
              x[i] := xn[i];
              G[k, j, m] := G[k, j, m] + C[i]*x[i];
            end for;
          end for;
        end for;
      end for;
    end stepResponses;

    function freeResponse "A linear model's controlled variable with no move from the state x on, at each prediction step [move, step]: y0 + C z, z stepped by Phi z + f"
      input Real x[:];
      input Real Phi[size(x, 1), size(x, 1)];
      input Real f[size(x, 1)] "The drift's step";
      input Real C[size(x, 1)];
      input Real y0;
      input Real u[:] "A plan (its size: the moves)";
      input Real w[:] "A move's steps' weights (their number: the steps)";
      output Real yf[size(u, 1), size(w, 1)];
    protected
      Real z[size(x, 1)];
      Real zn[size(x, 1)];
    algorithm
      for i in 1:size(x, 1) loop
        z[i] := x[i];
      end for;
      for k in 1:size(u, 1) loop
        for j in 1:size(w, 1) loop
          for i in 1:size(x, 1) loop
            zn[i] := f[i];
            for l in 1:size(x, 1) loop
              zn[i] := zn[i] + Phi[i, l]*z[l];
            end for;
          end for;
          yf[k, j] := y0;
          for i in 1:size(x, 1) loop
            z[i] := zn[i];
            yf[k, j] := yf[k, j] + C[i]*z[i];
          end for;
        end for;
      end for;
    end freeResponse;

    function restartedIf "The state, or 0 (its operating point) where its model changed"
      input Real x[:];
      input Boolean restart;
      output Real y[size(x, 1)];
    algorithm
      for i in 1:size(x, 1) loop
        y[i] := if restart then 0.0 else x[i];
      end for;
    end restartedIf;

    function startedIf "The observer's covariance, or at the start its first: the states unknown (1e4 times the measurement's variance, through C: a float carries that), the disturbance 0"
      input Real M[:, :];
      input Boolean start;
      input Real C[:];
      output Real M0[size(M, 1), size(M, 2)];
    protected
      Real cc;
    algorithm
      cc := 1e-30;
      for i in 1:size(C, 1) loop
        cc := cc + C[i]*C[i];
      end for;
      for i in 1:size(M, 1) loop
        for j in 1:size(M, 2) loop
          M0[i, j] := if not start then M[i, j] elseif i == j and i <= size(C, 1) then 1e4/cc else 0.0;
        end for;
      end for;
    end startedIf;

    function disturbanceDrift "The variance by which the observer lets the disturbance drift in a cycle, the measurement's 1: (k/g)^2, g what a unit of the manipulated variable held over the horizon does to the controlled one (G's last step, all moves)"
      input Real G[:, :, :] "Each move's step response";
      input Real k "The disturbance gain";
      output Real q;
    protected
      Real g;
    algorithm
      g := 0.0;
      for m in 1:size(G, 3) loop
        g := g + G[size(G, 1), size(G, 2), m];
      end for;
      q := if abs(g) > 1e-30 then (k/g)*(k/g) else 0.0;
    end disturbanceDrift;

    function observerGain "A Kalman filter's gain for the state and, last, the disturbance (an input beside the manipulated variable): K = M h'/(h M h' + 1), h = [C, D], M their covariance before the measurement, the measurement's variance 1"
      input Real M[:, :];
      input Real C[:];
      input Real D;
      output Real K[size(M, 1)];
    protected
      Real s;
    algorithm
      s := 1.0;
      for i in 1:size(M, 1) loop
        K[i] := M[i, size(M, 1)]*D;
        for j in 1:size(C, 1) loop
          K[i] := K[i] + M[i, j]*C[j];
        end for;
      end for;
      for i in 1:size(C, 1) loop
        s := s + C[i]*K[i];
      end for;
      s := s + D*K[size(M, 1)];
      for i in 1:size(M, 1) loop
        K[i] := K[i]/s;
      end for;
    end observerGain;

    function covarianceNext "The observer's covariance a cycle on: Aa (M - K h M) Aa' + Q, Aa = [Phi, Gam; 0, 1] (the disturbance an input that stays), Q the disturbance's drift q alone"
      input Real M[:, :];
      input Real K[size(M, 1)];
      input Real Phi[:, :];
      input Real Gam[size(Phi, 1)];
      input Real C[size(Phi, 1)];
      input Real D;
      input Real q;
      output Real next[size(M, 1), size(M, 2)];
    protected
      Real hm[size(M, 1)];
      Real P[size(M, 1), size(M, 2)];
      Real T[size(M, 1), size(M, 2)];
    algorithm
      // (P = M - K h M, the covariance after the measurement)
      for j in 1:size(M, 1) loop
        hm[j] := D*M[size(M, 1), j];
        for i in 1:size(Phi, 1) loop
          hm[j] := hm[j] + C[i]*M[i, j];
        end for;
      end for;
      for i in 1:size(M, 1) loop
        for j in 1:size(M, 1) loop
          P[i, j] := M[i, j] - K[i]*hm[j];
        end for;
      end for;
      // (T = Aa P)
      for j in 1:size(M, 1) loop
        for i in 1:size(Phi, 1) loop
          T[i, j] := Gam[i]*P[size(M, 1), j];
          for l in 1:size(Phi, 1) loop
            T[i, j] := T[i, j] + Phi[i, l]*P[l, j];
          end for;
        end for;
        T[size(M, 1), j] := P[size(M, 1), j];
      end for;
      // (next = T Aa' + Q)
      for i in 1:size(M, 1) loop
        for j in 1:size(Phi, 1) loop
          next[i, j] := T[i, size(M, 1)]*Gam[j];
          for l in 1:size(Phi, 1) loop
            next[i, j] := next[i, j] + T[i, l]*Phi[j, l];
          end for;
        end for;
        next[i, size(M, 1)] := T[i, size(M, 1)];
      end for;
      next[size(M, 1), size(M, 1)] := next[size(M, 1), size(M, 1)] + q;
      // (kept symmetric against rounding)
      for i in 1:size(M, 1) loop
        for j in 1:i loop
          next[i, j] := (next[i, j] + next[j, i])/2.0;
          next[j, i] := next[i, j];
        end for;
      end for;
    end covarianceNext;

    function correctedBy "The state as the measurement corrects it: x + K e, K's first elements the state's"
      input Real x[:];
      input Real K[:];
      input Real e;
      output Real corrected[size(x, 1)];
    algorithm
      for i in 1:size(x, 1) loop
        corrected[i] := x[i] + K[i]*e;
      end for;
    end correctedBy;

    function lastOf "A vector's last element (the observer's gain: the disturbance's)"
      input Real u[:];
      output Real y;
    algorithm
      y := u[size(u, 1)];
    end lastOf;

    function driftWith "The drift's step with a disturbance beside the manipulated variable: f + Gam d"
      input Real f[:];
      input Real Gam[size(f, 1)];
      input Real d;
      output Real fd[size(f, 1)];
    algorithm
      for i in 1:size(f, 1) loop
        fd[i] := f[i] + Gam[i]*d;
      end for;
    end driftWith;

    function linearPlan "The plan of least cost of a linear model's prediction yf + G v: coordinate descent, 20 sweeps; along a move the cost a quadratic (piecewise, where the prediction passes a limit), its least by a Newton step kept within vMin..vMax, halved where a prediction passes a limit and the cost would rise"
      input Real yf[:, :] "The prediction with no move [move, step]";
      input Real G[size(yf, 1), size(yf, 2), size(yf, 1)] "Each move's step response";
      input Real vStart[size(yf, 1)] "Where it starts";
      input Real vPrev "The move sent last";
      input Real r "Set point";
      input Real w[size(yf, 2)] "A move's steps' weights";
      input Real vMin;
      input Real vMax;
      input Real yMin;
      input Real yMax;
      input Real wMove;
      input Real wLimit;
      input Real span "The manipulated variable's range: a move's unit";
      output Real v[size(yf, 1)];
    protected
      Real y[size(yf, 1), size(yf, 2)];
      Real c;
      Real a;
      Real b;
      Boolean after;
      Real g;
      Real h;
      Real dv;
      Real over;
      Real yt;
      Real J0;
      Real J1;
      Boolean crossed;
    algorithm
      c := wMove/(span*span);
      for k in 1:size(v, 1) loop
        v[k] := min(vMax, max(vMin, vStart[k]));
      end for;
      for k in 1:size(yf, 1) loop
        for j in 1:size(yf, 2) loop
          y[k, j] := yf[k, j];
          for m in 1:size(v, 1) loop
            y[k, j] := y[k, j] + G[k, j, m]*v[m];
          end for;
        end for;
      end for;
      for sweep in 1:20 loop
        for m in 1:size(v, 1) loop
          // (the moves beside it: before the first, the one sent last)
          a := vPrev;
          b := 0.0;
          after := m < size(v, 1);
          for q in 1:size(v, 1) loop
            if q == m - 1 then
              a := v[q];
            end if;
            if q == m + 1 then
              b := v[q];
            end if;
          end for;
          g := 2.0*c*(v[m] - a) - (if after then 2.0*c*(b - v[m]) else 0.0);
          h := 2.0*c + (if after then 2.0*c else 0.0);
          J0 := c*(v[m] - a)*(v[m] - a) + (if after then c*(b - v[m])*(b - v[m]) else 0.0);
          for k in 1:size(yf, 1) loop
            for j in 1:size(yf, 2) loop
              over := if y[k, j] > yMax then y[k, j] - yMax elseif y[k, j] < yMin then y[k, j] - yMin else 0.0;
              g := g + 2.0*w[j]*(y[k, j] - r)*G[k, j, m] + 2.0*wLimit*over*G[k, j, m];
              h := h + 2.0*(w[j] + (if y[k, j] > yMax or y[k, j] < yMin then wLimit else 0.0))*G[k, j, m]*G[k, j, m];
              J0 := J0 + w[j]*(y[k, j] - r)*(y[k, j] - r) + wLimit*over*over;
            end for;
          end for;
          dv := if h > 0.0 then min(vMax, max(vMin, v[m] - g/h)) - v[m] else 0.0;
          // (a prediction that passes a limit along the step: the cost's quadratic changes there, the
          // step halved while the cost would rise; none passing one, the step is the quadratic's least)
          crossed := false;
          for k in 1:size(yf, 1) loop
            for j in 1:size(yf, 2) loop
              yt := y[k, j] + G[k, j, m]*dv;
              crossed := crossed or (yt > yMax and not y[k, j] > yMax) or (y[k, j] > yMax and not yt > yMax) or (yt < yMin and not y[k, j] < yMin) or (y[k, j] < yMin and not yt < yMin);
            end for;
          end for;
          if crossed then
            J1 := J0;
            for trial in 1:10 loop
              J1 := c*(v[m] + dv - a)*(v[m] + dv - a) + (if after then c*(b - v[m] - dv)*(b - v[m] - dv) else 0.0);
              for k in 1:size(yf, 1) loop
                for j in 1:size(yf, 2) loop
                  yt := y[k, j] + G[k, j, m]*dv;
                  over := if yt > yMax then yt - yMax elseif yt < yMin then yt - yMin else 0.0;
                  J1 := J1 + w[j]*(yt - r)*(yt - r) + wLimit*over*over;
                end for;
              end for;
              if J1 > J0 then
                dv := dv/2.0;
              end if;
            end for;
            dv := if J1 > J0 then 0.0 else dv;
          end if;
          v[m] := v[m] + dv;
          for k in 1:size(yf, 1) loop
            for j in 1:size(yf, 2) loop
              y[k, j] := y[k, j] + G[k, j, m]*dv;
            end for;
          end for;
        end for;
      end for;
    end linearPlan;
'''
MPC_DECLS = ('''      replaceable function derivative = TankLevel constrainedby Derivative "The model: dx/dt from the state x, the manipulated variable u, the disturbance d, the parameters ModelParameters (a function of your own: extends Derivative)";
      replaceable function controlled = FirstState constrainedby Output "The model's controlled variable from its state (a function of your own: extends Output)";
'''
    + par("Integer", "States", "1", "", "Number of the model's states")
    + par("Real", "ModelParameters[:]", "{1, 28.35, 3.13}", "", "The model's parameters p (TankLevel: cross section in m2, feed at 100 % in m3/h, outflow at 1 m in m3/h)")
    + par("Real", "XStart[States]", "fill(0.0, States)", "", "The model's state at the start (corrected by the first measurement)")
    + par("Real", "Ts", "2", "s", "Cycle time")[:-2] + " annotation(Evaluate = true);\n"
    + par("Real", "Horizon", "60", "s", "How far it looks ahead")
    + par("Integer", "Moves", "3", "", "Moves of the manipulated variable over the horizon, each held for its part (1: one move held throughout)")
    + par("Integer", "StepsPerMove", "10", "", "Prediction steps of a move (each a Runge-Kutta step): the horizon in Moves*StepsPerMove steps")
    + par("Real", "UMin", "0", "", "Lower limit of the manipulated variable")
    + par("Real", "UMax", "100", "", "Upper limit of the manipulated variable")
    + par("Real", "YMin", "-1e10", "", "Lower limit of the controlled variable (soft: passing it costs LimitWeight)")
    + par("Real", "YMax", "1e10", "", "Upper limit of the controlled variable (soft)")
    + par("Real", "MoveWeight", "0.5", "", "Weight of a move, in parts of the range UMax - UMin, against the controlled variable's deviation: more, calmer and slower")
    + par("Real", "LimitWeight", "1000", "", "Weight of passing a limit of the controlled variable")
    + par("Real", "StateGain[States]", "{if i == 1 then 1.0 else 0.0 for i in 1:States}", "", "Observer: how much of the measurement's error corrects each state (1, a measured state: the measurement itself); by default the first state alone, the others as the model has them")
    + par("Real", "DisturbanceGain", "0.15", "", "Observer: how much of the measurement's error a cycle adds to the disturbance d, in d's unit per the controlled variable's (0: none; offset-free control needs some)")
    + rin("SP", pin_l(40), "", "Set point of the controlled variable")
    + rin("PV", pin_l(-40), "", "Controlled variable, measured")
    + rout("Y", pin_r(0), "", "Manipulated variable UMin..UMax: the first move of the plan").replace('RealOutput Y "', 'RealOutput Y(start = 0) "')
    + '''      discrete Real Disturbance(start = 0) "The disturbance d, as estimated";
      discrete Real Predicted(start = 0) "The controlled variable it predicts for the next cycle";
''')
MPC_PROTECTED = '''      parameter Real weights[StepsPerMove] = fill(1.0, StepsPerMove) "A move's prediction steps' weights";
      discrete Boolean first(start = true) "Its first cycle";
      discrete Real x[States](each start = 0) "The model's state, as the measurement corrects it";
      discrete Real predicted[States](each start = 0) "The state it predicted for this cycle";
      discrete Real moves[Moves](each start = 0) "The plan";
      discrete Real e(start = 0) "The measurement less the prediction";
'''
MPC_EQS = '''      assert(UMax >= UMin, "MPC: its UMax must not be below its UMin");
      when sample(0, Ts) then
        first = false;
        // (the observer: the prediction corrected by the measurement; the disturbance as it accumulates)
        e = PV - controlled(if pre(first) then XStart else pre(predicted), ModelParameters);
        x = observed(if pre(first) then XStart else pre(predicted), StateGain, e);
        Disturbance = if pre(first) then 0.0 else pre(Disturbance) + DisturbanceGain*e;
        // (the plan of least cost from last cycle's, one move on; its first move out)
        moves = plan(x, shiftedPlan(pre(moves)), pre(Y), SP, Disturbance, ModelParameters, weights, Horizon/(Moves*StepsPerMove), UMin, UMax, YMin, YMax, MoveWeight, LimitWeight, function derivative(), function controlled());
        Y = firstMove(moves);
        predicted = rk4(x, Y, Disturbance, ModelParameters, Ts, function derivative());
        Predicted = controlled(predicted, ModelParameters);
      end when;
'''
# (its icon: the past solid, the prediction dashed beyond now, the set point)
MPC_ICON = block_ic(line([(-85, -40), (85, -40)]), line([(-10, -45), (-10, 45)], color=GREY),
                    line([(-85, -25), (-60, -20), (-35, -5), (-10, 10)], thick="0.5"),
                    "Line(points = %s, color = %s, thickness = 0.5, pattern = LinePattern.Dash)" % (pts([(-10, 10), (20, 22), (50, 26), (85, 27)]), BLUE),
                    "Line(points = %s, color = %s, pattern = LinePattern.Dot)" % (pts([(-85, 28), (85, 28)]), C),
                    text("{{-80, 55}, {-20, 35}}", "MPC"), live("{{15, 0}, {95, -30}}", 'String(Y, format = ".0f")'))
# (the linear MPC: its model a linearization, discretized exactly, its plan a quadratic problem)
LMPC_DECLS = (par("Integer", "States", "1", "", "Number of the model's states")
    + par("Real", "A[States, States]", "-0.1*identity(States)", "", "The model: x' = A x + B (u - U0)")
    + par("Real", "B[States]", "fill(0.1, States)", "", "The model's input vector")
    + par("Real", "C[States]", "{if i == 1 then 1.0 else 0.0 for i in 1:States}", "", "The model's output: y = Y0 + C x + D (u - U0)")
    + par("Real", "D", "0", "", "The model's feedthrough")
    + par("Real", "F[States]", "fill(0.0, States)", "", "The model's drift at its operating point: dx/dt there (0 at a steady state)")
    + par("Integer", "ModelVersion", "0", "", "Its model's version: when it changes (an APC gave it a new model), the model's state starts again at its new operating point, and the observer with it (its disturbance at 0)")
    + par("Real", "U0", "0", "", "The manipulated variable at the model's operating point")
    + par("Real", "Y0", "0", "", "The controlled variable at the model's operating point")
    + par("Real", "Ts", "2", "s", "Cycle time")[:-2] + " annotation(Evaluate = true);\n"
    + par("Real", "Horizon", "60", "s", "How far it looks ahead")
    + par("Integer", "Moves", "3", "", "Moves of the manipulated variable over the horizon, each held for its part (1: one move held throughout)")
    + par("Integer", "StepsPerMove", "10", "", "Prediction steps of a move: the horizon in Moves*StepsPerMove steps (exact steps of the model: as many as the cost's resolution needs)")
    + par("Real", "UMin", "0", "", "Lower limit of the manipulated variable")
    + par("Real", "UMax", "100", "", "Upper limit of the manipulated variable")
    + par("Real", "YMin", "-1e10", "", "Lower limit of the controlled variable (soft: passing it costs LimitWeight)")
    + par("Real", "YMax", "1e10", "", "Upper limit of the controlled variable (soft)")
    + par("Real", "MoveWeight", "0.5", "", "Weight of a move, in parts of the range UMax - UMin, against the controlled variable's deviation: more, calmer and slower")
    + par("Real", "LimitWeight", "1000", "", "Weight of passing a limit of the controlled variable")
    + par("Real", "StateGain[States]", "fill(0.0, States)", "", "No longer used (the observer works its gains out by itself): kept so that a diagram that sets it still runs; to go with a later version")
    + par("Real", "DisturbanceGain", "1", "", "Observer: how fast a lasting difference between the measurement and the model becomes a disturbance beside the manipulated variable, which the plan then makes up for (more: faster, and more of the measurement's noise in the manipulated variable; 0: none, the difference an offset of the controlled variable alone, as DMC has it)")
    + rin("SP", pin_l(40), "", "Set point of the controlled variable")
    + rin("PV", pin_l(-40), "", "Controlled variable, measured")
    + rout("Y", pin_r(0), "", "Manipulated variable UMin..UMax: the first move of the plan").replace('RealOutput Y "', 'RealOutput Y(start = 0) "')
    + "      discrete Real Disturbance(start = 0) \"The disturbance as estimated: what acts on the plant beside the manipulated variable, in its unit\";\n"
    + "      discrete Real Offset(start = 0) \"The measurement less the model: the controlled variable's offset\";\n"
    + "      discrete Real Predicted(start = 0) \"The controlled variable it predicts for the next cycle\";\n")
LMPC_PROTECTED = """      parameter Real weights[StepsPerMove] = fill(1.0, StepsPerMove) "A move's prediction steps' weights";
      discrete Real Phi[States, States](each start = 0) "The model's state step over a prediction step";
      discrete Real Gam[States](each start = 0) "Its input step";
      discrete Real PhiTs[States, States](each start = 0) "The model's state step over a cycle";
      discrete Real GamTs[States](each start = 0) "Its input step";
      discrete Real GamF[States](each start = 0) "The drift's step over a prediction step";
      discrete Real GamFTs[States](each start = 0) "The drift's step over a cycle";
      discrete Integer version(start = 0) "The model's version last cycle";
      discrete Real G[Moves, StepsPerMove, Moves](each start = 0) "Each move's step response";
      discrete Boolean first(start = true) "Its first cycle";
      discrete Real vSent(start = 0) "The move sent last, as its deviation from U0";
      discrete Real xp[States](each start = 0) "The model's state a cycle on, before the measurement";
      discrete Real x[States](each start = 0) "The model's state, as the measurement corrects it";
      discrete Real v[Moves](each start = 0) "The plan, as deviations from U0";
      discrete Real e(start = 0) "The measurement less the model";
      discrete Real M[States + 1, States + 1](each start = 0) "The observer's covariance of the state and the disturbance, before the measurement";
      discrete Real K[States + 1](each start = 0) "The observer's gain: the state's, then the disturbance's";
      discrete Real dWas(start = 0) "The disturbance the cycle starts from: last cycle's, 0 with a new model";
"""
LMPC_EQS = """      assert(UMax >= UMin, "LinearMPC: its UMax must not be below its UMin");
      when sample(0, Ts) then
        first = false;
        // (the model discretized: each cycle, as its matrices may change while it runs)
        Phi = stepState(A, Horizon/(Moves*StepsPerMove));
        Gam = stepInput(A, B, Horizon/(Moves*StepsPerMove));
        PhiTs = stepState(A, Ts);
        GamTs = stepInput(A, B, Ts);
        GamF = stepInput(A, F, Horizon/(Moves*StepsPerMove));
        GamFTs = stepInput(A, F, Ts);
        version = ModelVersion;
        G = stepResponses(Phi, Gam, C, D, pre(v), weights);
        // (the model a cycle on with the move sent and the disturbance; the measurement less it corrects the
        // state and the disturbance by a Kalman filter's gain, at the start the state alone: the model
        // starts where the measurement is; what is left an offset)
        vSent = if pre(first) then 0.0 else pre(Y) - U0;
        // (a new model: the observer starts anew with it, as at the first cycle: the disturbance it
        // estimated was the old model's, its covariance the old model's too)
        dWas = if ModelVersion <> pre(version) then 0.0 else pre(Disturbance);
        xp = linearNext(restartedIf(pre(x), ModelVersion <> pre(version)), PhiTs, GamTs, vSent + dWas, GamFTs);
        e = PV - linearOutput(xp, C, D, vSent + dWas, Y0);
        K = observerGain(startedIf(pre(M), pre(first) or ModelVersion <> pre(version), C), C, D);
        x = correctedBy(xp, K, e);
        Disturbance = dWas + lastOf(K)*e;
        M = covarianceNext(startedIf(pre(M), pre(first) or ModelVersion <> pre(version), C), K, PhiTs, GamTs, C, D, disturbanceDrift(G, DisturbanceGain));
        Offset = PV - linearOutput(x, C, D, vSent + Disturbance, Y0);
        // (the plan of least cost from last cycle's, one move on: the free response, the disturbance in it, and the moves' step responses)
        v = linearPlan(freeResponse(x, Phi, driftWith(GamF, Gam, Disturbance), C, Y0 + Offset + D*Disturbance, pre(v), weights), G, shiftedPlan(pre(v)), vSent, SP, weights, UMin - U0, UMax - U0, YMin, YMax, MoveWeight, LimitWeight, max(UMax - UMin, 1e-9));
        Y = U0 + firstMove(v);
        Predicted = linearOutput(linearNext(x, PhiTs, GamTs, Y - U0 + Disturbance, GamFTs), C, D, Y - U0 + Disturbance, Y0) + Offset;
      end when;
"""
LMPC_ICON = MPC_ICON.replace('"MPC"', '"LMPC"')
parts["Predictive"] = ('"Model predictive control: a controller that each cycle predicts, by a model you give as a function, how its controlled variable goes over a horizon for a plan of moves of its manipulated variable, and sends the first move of the plan of least cost; limits of both, an observer for the state and an unmeasured disturbance. Its model a function of your own (extends Derivative, Output) or TankLevel, FirstOrderLag. Sampled: it runs as a PLC task, and exports as C and Structured Text"', [
    PRED_FUNCTIONS,
    block("MPC", "Model predictive controller: each cycle the plan of Moves moves of its manipulated variable over the horizon whose predicted controlled variable (its model: derivative, controlled) stays nearest the set point, within YMin..YMax, with little movement; the first move out. An observer corrects the model's state by the measurement and estimates an unmeasured disturbance, so that it holds the set point without offset",
          MPC_DECLS, MPC_EQS, MPC_ICON, protected=MPC_PROTECTED),
    block("LinearMPC", "Linear model predictive controller: its model x' = A x + B (u - U0), y = Y0 + C x + D (u - U0) around an operating point (a linearization of the plant: fabelica's linear analysis gives one), discretized exactly; each cycle the plan of Moves moves of its manipulated variable over the horizon whose prediction (the free response and the moves' step responses) stays nearest the set point, within YMin..YMax, with little movement, a quadratic problem solved in a fixed number of sweeps; the first move out. An observer (a Kalman filter) starts the model where the measurement is and estimates a disturbance beside the manipulated variable, so that it holds the set point without offset though the plant differs from its model; its matrices may be set while it runs (by an APC above it)",
          LMPC_DECLS, LMPC_EQS, LMPC_ICON, protected=LMPC_PROTECTED),
])

# Learned ------------------------------------------------------------------------------------------
# A controller learned on its plant: a small neural network (two hidden layers of tanh) whose weights
# are parameters, trained by fabelica (--mo-learn, the Learn tab) on the diagram it is placed in. A
# correction of another controller's output, Baseline + Residual: with its weights at 0 it passes the
# baseline. Internal.MLPTraining is its twin with the weights as inputs, which a training sets for
# each run without compiling the model again.
LEARNED_FUNCTIONS = """    package Internal "What the learned controllers are made of"
      function squash "tanh(x), written through exp (the code export has no tanh), its argument held within -20..20"
        input Real x;
        output Real y;
      algorithm
        y := 1 - 2/(exp(2*min(max(x, -20), 20)) + 1);
      end squash;

      function forward "A network's output: the observations x normalized, (x - mean)/scale, through two hidden layers of tanh, W1 and W2, to a linear output W3"
        input Real x[:] "Observations";
        input Real mean[size(x, 1)];
        input Real scale[size(x, 1)];
        input Real W1[:, size(x, 1)];
        input Real B1[size(W1, 1)];
        input Real W2[:, size(W1, 1)];
        input Real B2[size(W2, 1)];
        input Real W3[size(W2, 1)];
        input Real B3;
        output Real y "The network's output";
      protected
        Real h1[size(W1, 1)];
        Real h2[size(W2, 1)];
      algorithm
        for i in 1:size(W1, 1) loop
          h1[i] := B1[i];
          for j in 1:size(x, 1) loop
            h1[i] := h1[i] + W1[i, j]*(x[j] - mean[j])/max(scale[j], 1e-9);
          end for;
          h1[i] := squash(h1[i]);
        end for;
        for i in 1:size(W2, 1) loop
          h2[i] := B2[i];
          for j in 1:size(W1, 1) loop
            h2[i] := h2[i] + W2[i, j]*h1[j];
          end for;
          h2[i] := squash(h2[i]);
        end for;
        y := B3;
        for i in 1:size(W2, 1) loop
          y := y + W3[i]*h2[i];
        end for;
      end forward;
%s    end Internal;
"""
MLP_WEIGHTS = (par("Real", "W1[H1, NIn]", "fill(0.0, H1, NIn)", "", "The first hidden layer's weights: row i, neuron i's of each observation (normalized)")
    + par("Real", "B1[H1]", "fill(0.0, H1)", "", "The first hidden layer's biases")
    + par("Real", "W2[H2, H1]", "fill(0.0, H2, H1)", "", "The second hidden layer's weights: row i, neuron i's of each neuron of the first")
    + par("Real", "B2[H2]", "fill(0.0, H2)", "", "The second hidden layer's biases")
    + par("Real", "W3[H2]", "fill(0.0, H2)", "", "The output's weights of the second hidden layer's neurons")
    + par("Real", "B3", "0", "", "The output's bias"))
def mlp_decls(weights):
    return (par("Integer", "NIn", "1", "", "Number of observations, the elements of X")
        + par("Integer", "H1", "8", "", "Neurons of the first hidden layer")
        + par("Integer", "H2", "8", "", "Neurons of the second hidden layer")
        + weights
        + par("Real", "XMean[NIn]", "fill(0.0, NIn)", "", "Each observation's middle: the network sees (X - XMean)/XScale")
        + par("Real", "XScale[NIn]", "fill(1.0, NIn)", "", "Each observation's spread, above 0 (taken as 1e-9 at least): the network sees (X - XMean)/XScale")
        + par("Real", "ResidualMax", "1", "", "The largest correction: Residual = ResidualMax*tanh(the network's output), in Baseline's unit")
        + par("Real", "YMin", "-1e10", "", "Lower limit of Y")
        + par("Real", "YMax", "1e10", "", "Upper limit of Y")
        + par("Real", "Ts", "0.02", "s", "Cycle time")[:-2] + " annotation(Evaluate = true);\n"
        + '      Interfaces.RealInput X[NIn] "Observations: what the network sees, X[1] .. X[NIn]" annotation(Placement(transformation(extent = {{-120, 50}, {-100, -10}})));\n'
        + rin("Baseline", pin_l(-40), "", "The output of the controller it corrects")
        + rout("Y", pin_r(0), "", "Baseline + Residual, within YMin..YMax").replace('RealOutput Y "', 'RealOutput Y(start = 0) "')
        + '      Interfaces.BooleanOutput Fault(start = false) "An observation that is not a finite number this cycle (NaN, infinite): Residual 0 and Y the baseline for the cycle, the observations held as the cycle before" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));\n'
        + '      discrete Real Residual(start = 0) "The correction, -ResidualMax..ResidualMax, each cycle";\n')
# (an observation not finite, a broken sensor's NaN or an infinity: no correction that cycle, the
# observations held, so that no NaN stays in the block's state; a reduction, as the C export takes no
# array of inputs as a function's argument; `<`, as inf is the float infinity in the C)
MLP_EQS = """      when sample(0, Ts) then
        Fault = sum(if abs(X[i]) < Modelica.Constants.inf then 0 else 1 for i in 1:NIn) > 0 "a NaN or an infinity (inf, the largest number, the C's float infinity): a comparison with a NaN is false";
        x = if Fault then pre(x) else X;
        Residual = if Fault then 0 else ResidualMax*Internal.squash(Internal.forward(x, XMean, XScale, W1, B1, W2, B2, W3, B3));
      end when;
      Y = min(max(Baseline + Residual, YMin), YMax);
"""
def node(x, y): return ell("{{%s, %s}, {%s, %s}}" % (fmt(x - 7), fmt(y + 7), fmt(x + 7), fmt(y - 7)))
MLP_COLS = [(-62, [30, 0, -30]), (-14, [36, 12, -12, -36]), (30, [36, 12, -12, -36]), (70, [0])]
MLP_LINES = [line([(x0 + 7, y0), (x1 - 7, y1)], thick="0.25") for (x0, ys0), (x1, ys1) in zip(MLP_COLS, MLP_COLS[1:]) for y0 in ys0 for y1 in ys1]
MLP_ICON = block_ic(*MLP_LINES, *[node(x, y) for x, ys in MLP_COLS for y in ys])
MLP_DESC = "A controller learned on its plant: a correction of another controller's output, Y = Baseline + Residual within YMin..YMax, Residual = ResidualMax*tanh(a network's output) each cycle of Ts. The network sees the observations X normalized, (X - XMean)/XScale, through two hidden layers of tanh (H1 and H2 neurons) to a linear output; its weights W1, B1, W2, B2, W3, B3 are parameters, which fabelica trains on the diagram it is placed in (Learn: a cost over runs of the diagram in scenarios of its own, by CMA-ES). With its weights at 0 it passes the baseline. An observation that is not a finite number (NaN, infinite) sets Fault and makes Y the baseline for that cycle. Sampled: it runs as a PLC task, and exports as C and Structured Text"
# (the observations copied whole each cycle, then handed to the network: the C export takes a
# discrete array as a function's argument, not an array of inputs)
MLP_X = '      discrete Real x[NIn](each start = 0) "The observations as this cycle read them";\n'
MLP_TRAINING = block("MLPTraining", "MLPController with its weights as inputs: what a training compiles once and runs with each candidate's weights",
    mlp_decls(re.sub(r'parameter Real (\S+(?: \S+)?) = [^"]+ "', r'input Real \1 "', MLP_WEIGHTS)), MLP_EQS.replace("Internal.", ""), MLP_ICON, protected=MLP_X)
parts["Learned"] = ('"Controllers learned on the plant: a small neural network that corrects another controller\'s output, its weights trained by fabelica on the diagram (Learn). Sampled: it runs as a PLC task, and exports as C and Structured Text"', [
    LEARNED_FUNCTIONS % "".join("  " + l if l.strip() else l for l in MLP_TRAINING.splitlines(True)),
    block("MLPController", MLP_DESC, mlp_decls(MLP_WEIGHTS), MLP_EQS, invariants(MLP_ICON, "Residual <= ResidualMax", "Residual >= -ResidualMax"), protected=MLP_X),
])

# MTP ----------------------------------------------------------------------------------------------
# VDI/VDE/NAMUR 2658 (Module Type Package): a PEA's services, procedures, parameters and indicators as
# blocks that a PLC runs. A block's public variables named as the guideline's attributes ARE its MTP
# interface (CommandExt, StateCur, VExt, VOut …): what the POL writes is an input bound to nothing
# (no command), which the coupling overrides by a modifier; what the PEA reports, an output. Each runs
# in `when sample(0, Ts)` as a PLC task runs it, the same class simulated and exported. rumoca and
# GALEC: every clocked value assigned in the `when`, ports by alias only (a clocked value read through
# an unclocked equation comes a tick late), no strings, no `div` of a variable (a command checked
# without its bits, `takes`), Done and Fault read with `pre` (a cycle later, as a PLC reads what the
# logic after it wrote). The state machine after sheet 4, 6.2.2: its 16 states, the commands each
# level takes, CommandEn; its transient states pass in a cycle each.
MTP_STATES = [("Stopped", 4), ("Starting", 8), ("Idle", 16), ("Paused", 32), ("Execute", 64), ("Stopping", 128), ("Aborting", 256), ("Aborted", 512),
              ("Holding", 1024), ("Held", 2048), ("Unholding", 4096), ("Pausing", 8192), ("Resuming", 16384), ("Resetting", 32768), ("Completing", 65536), ("Completed", 131072)]
MTP_COMMANDS = [("Reset", 2), ("Start", 4), ("Stop", 8), ("Hold", 16), ("Unhold", 32), ("Pause", 64), ("Resume", 128), ("Abort", 256), ("Restart", 512), ("Complete", 1024)]
# (VUnit: the MTP's unit codes, as sheet 3 (2019) has them in its table of units; kg/s, 1322, is not in it:
# Recipol's, the PROFIBUS PA code; no unit, 0, neither. Minutes are `minute`: a literal `min` is a second
# `min` beside the built-in function to OpenModelica)
MTP_UNITS = [("percent", "%", 1342), ("bar", "bar", 1137), ("degC", "°C", 1001), ("K", "K", 1000), ("m3h", "m³/h", 1349), ("kgs", "kg/s", 1322),
             ("m", "m", 1010), ("mm", "mm", 1013), ("l", "l", 1038), ("kW", "kW", 1190), ("s", "s", 1054), ("minute", "min", 1058), ("none", "no unit", 0)]
MTP_TYPES = '''    package Types "The codes of VDI/VDE/NAMUR 2658: operation and source modes, the states (StateCur), the commands (CommandOp/Int/Ext, CommandEn's bits), the units (VUnit)"
      constant Integer Off = 1, Operator = 2, Automatic = 3 "Operation modes";
      constant Integer Int = 1, Ext = 2 "Source modes: internal (the PEA), external (the POL)";
      constant Integer Man = 2 "An active element's source mode Manual (sheet 3): the POL's set point, as Ext a service's";
%s
%s
      type Unit = enumeration(%s) "A value's unit, written as its MTP code (VUnit)";
    end Types;
''' % ("      constant Integer " + ", ".join("%s = %d" % s for s in MTP_STATES) + ' "States: StateCur";',
       "      constant Integer " + ", ".join("%s = %d" % c for c in MTP_COMMANDS) + ' "Commands, and the bits of CommandEn";',
       ", ".join('%s "%s"' % (n, u) for n, u, _ in MTP_UNITS))
MTP_CONNECTORS = '''    connector ProcedurePort "A service's port to one of its procedures"
      output Integer State "The service's StateCur";
      output Boolean Selected "This procedure is ProcedureCur";
      output Boolean Online "The service is not Offline";
      output Integer Mode "The service's operation mode: its synced parameters' (Sync)";
      output Boolean ApplyExt, ApplyOp, ApplyInt "The service's ProcParamApplyExt, …Op, …Int: its synced procedure parameters apply";
      output Boolean Freeze "The service's ReportValueFreeze";
      input Boolean Done "The procedure's logic is through";
      input Boolean SelfCompleting "The procedure ends by itself (Done)";
      input Boolean Recipe "A recipe's step is connected to the procedure (a ServiceStep): it calls it, not the POL";
      input Boolean Request "A recipe's step calls the procedure now";
      input Boolean Abort "A recipe's step that calls it is left by a reset (its sequence's): the service aborts the procedure";
      annotation(Icon(graphics = {Rectangle(extent = {{-80, 80}, {80, -80}}, lineColor = {91, 33, 182}, fillColor = {91, 33, 182}, fillPattern = FillPattern.Solid)}));
    end ProcedurePort;
    connector ProcedureSocket "A procedure's link to its service: to the service's Procedures[i], i its ProcedureID"
      input Integer State;
      input Boolean Selected;
      input Boolean Online;
      input Integer Mode;
      input Boolean ApplyExt, ApplyOp, ApplyInt;
      input Boolean Freeze;
      output Boolean Done;
      output Boolean SelfCompleting;
      output Boolean Recipe;
      output Boolean Request;
      output Boolean Abort;
      annotation(Icon(graphics = {Rectangle(extent = {{-80, 80}, {80, -80}}, lineColor = {91, 33, 182}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
    end ProcedureSocket;
    connector ParameterPort "Where parameters and values connect: a procedure's (its procedure parameters, its process values and report values) or a service's Configuration"
      output Integer State "The service's StateCur";
      output Boolean Take "Its parameters take an Apply now (their ApplyEn)";
      output Integer Mode "The service's operation mode: a synced parameter's (Sync)";
      output Boolean ApplyExt, ApplyOp, ApplyInt "The service's applies for its synced parameters (ProcParamApply…, ConfigParamApply…)";
      output Boolean Freeze "The service's ReportValueFreeze: its report values frozen";
      annotation(Icon(graphics = {Polygon(points = {{0, 90}, {90, 0}, {0, -90}, {-90, 0}, {0, 90}}, lineColor = {91, 33, 182}, fillColor = {91, 33, 182}, fillPattern = FillPattern.Solid)}));
    end ParameterPort;
    connector ParameterSocket "A parameter's or a value's link to its procedure or service"
      input Integer State;
      input Boolean Take;
      input Integer Mode;
      input Boolean ApplyExt, ApplyOp, ApplyInt;
      input Boolean Freeze;
      annotation(Icon(graphics = {Polygon(points = {{0, 90}, {90, 0}, {0, -90}, {-90, 0}, {0, 90}}, lineColor = {91, 33, 182}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
    end ParameterSocket;
    connector CallPort "A recipe's step's link to the procedure it calls (a ServiceStep's Service, to a procedure's Call[i])"
      output Boolean Present "The step is there: the recipe calls the procedure, not the POL";
      output Boolean Request "The step calls the procedure: while it is active";
      output Boolean Abort "The step is left by a reset while it calls: the service aborts the procedure";
      input Integer State "The service's StateCur";
      annotation(Icon(graphics = {Ellipse(extent = {{-80, 80}, {80, -80}}, lineColor = {91, 33, 182}, fillColor = {91, 33, 182}, fillPattern = FillPattern.Solid)}));
    end CallPort;
    connector CallSocket "A procedure's link to a recipe's step that calls it (left open: the POL calls it)"
      input Boolean Present;
      input Boolean Request;
      input Boolean Abort;
      output Integer State;
      annotation(Icon(graphics = {Ellipse(extent = {{-80, 80}, {80, -80}}, lineColor = {91, 33, 182}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
    end CallSocket;
'''
MTP_INTERNAL = '''    package Internal "The state machine's rules and the modes', as functions"
      function mode "The operation mode after a cycle's requests: Off and Automatic each reached from Operator, Operator from both; Off before Operator before Automatic (sheet 3, 7.10.1)"
        input Integer m;
        input Boolean off, op, aut;
        output Integer next;
      algorithm
        next := m;
        if m == Types.Off and op then
          next := Types.Operator;
        elseif m == Types.Operator and off then
          next := Types.Off;
        elseif m == Types.Operator and aut then
          next := Types.Automatic;
        elseif m == Types.Automatic and op then
          next := Types.Operator;
        end if;
      end mode;

      function source "The source mode after a cycle's requests (Ext before Int)"
        input Integer s;
        input Boolean int, ext;
        output Integer next;
      algorithm
        next := if ext then Types.Ext elseif int then Types.Int else s;
      end source;

      function selected "n flags, the p-th set"
        input Integer p;
        input Integer n;
        output Boolean y[n];
      algorithm
        for i in 1:n loop
          y[i] := i == p;
        end for;
      end selected;

      function level "The level of state s (sheet 4, 6.2.2.1): a command of a level is taken in the states of that level and those below it"
        input Integer s;
        output Integer l;
      algorithm
        l := if s == Types.Execute or s == Types.Pausing or s == Types.Paused or s == Types.Resuming then 1
          elseif s == Types.Starting or s == Types.Completing or s == Types.Unholding then 2
          elseif s == Types.Holding or s == Types.Held then 3
          elseif s == Types.Stopping or s == Types.Stopped then 4 else 5;
      end level;

      function commandEn "CommandEn: the bits of the commands state s takes (req: the procedure requested; cont: the current procedure is continuous)"
        input Integer s;
        input Integer req;
        input Boolean cont;
        output Integer en;
      protected
        Integer l = level(s);
      algorithm
        en := (if s == Types.Completed or s == Types.Stopped or s == Types.Aborted then Types.Reset else 0)
          + (if s == Types.Idle and req > 0 then Types.Start else 0)
          + (if l <= 3 then Types.Stop else 0)
          + (if l <= 2 then Types.Hold else 0)
          + (if s == Types.Held then Types.Unhold else 0)
          + (if s == Types.Execute then Types.Pause + Types.Restart else 0)
          + (if s == Types.Paused then Types.Resume else 0)
          + (if l <= 4 then Types.Abort else 0)
          + (if l == 1 and cont then Types.Complete else 0);
      end commandEn;

      function takes "Whether state s takes command cmd: CommandEn's rule without its bits (the code export has no div of a variable)"
        input Integer s;
        input Integer cmd;
        input Integer req;
        input Boolean cont;
        output Boolean ok;
      protected
        Integer l = level(s);
      algorithm
        ok := cmd == Types.Reset and (s == Types.Completed or s == Types.Stopped or s == Types.Aborted)
          or cmd == Types.Start and s == Types.Idle and req > 0
          or cmd == Types.Stop and l <= 3
          or cmd == Types.Hold and l <= 2
          or cmd == Types.Unhold and s == Types.Held
          or (cmd == Types.Pause or cmd == Types.Restart) and s == Types.Execute
          or cmd == Types.Resume and s == Types.Paused
          or cmd == Types.Abort and l <= 4
          or cmd == Types.Complete and l == 1 and cont;
      end takes;

      function called "The first procedure a recipe's step calls, its ProcedureID; 0: none"
        input Boolean r[:];
        output Integer i;
      algorithm
        i := 0;
        for k in size(r, 1):-1:1 loop
          if r[k] then
            i := k;
          end if;
        end for;
      end called;

      function anyOf "Whether any of r is true"
        input Boolean r[:];
        output Boolean y;
      algorithm
        y := false;
        for k in 1:size(r, 1) loop
          y := y or r[k];
        end for;
      end anyOf;

      function serviceNext "The service's state after a cycle: a fault aborts; else a command the state takes; else a transient state's end once the PEA's logic is no longer busy in it (SC); else Execute's own end, a self-completing procedure done"
        input Integer s;
        input Integer cmd;
        input Integer req;
        input Boolean cont;
        input Boolean done;
        input Boolean fault;
        input Boolean busy "The PEA's logic still works in the transient state: no state change (SC) yet";
        output Integer next;
      protected
        Integer c = if takes(s, cmd, req, cont) then cmd else 0 "The command, if taken";
      algorithm
        next := if fault and level(s) <= 4 then Types.Aborting
          elseif c == Types.Abort then Types.Aborting
          elseif c == Types.Stop then Types.Stopping
          elseif c == Types.Hold then Types.Holding
          elseif c == Types.Complete then Types.Completing
          elseif c == Types.Pause then Types.Pausing
          elseif c == Types.Resume then Types.Resuming
          elseif c == Types.Unhold then Types.Unholding
          elseif c == Types.Restart or c == Types.Start then Types.Starting
          elseif c == Types.Reset then Types.Resetting
          elseif busy and not steady(s) then s
          elseif s == Types.Starting or s == Types.Unholding or s == Types.Resuming then Types.Execute
          elseif s == Types.Execute and done then Types.Completing
          elseif s == Types.Completing then Types.Completed
          elseif s == Types.Pausing then Types.Paused
          elseif s == Types.Holding then Types.Held
          elseif s == Types.Stopping then Types.Stopped
          elseif s == Types.Aborting then Types.Aborted
          elseif s == Types.Resetting then Types.Idle
          else s;
      end serviceNext;

      function steady "Whether state s is not a transient one: a configuration parameter takes its request then"
        input Integer s;
        output Boolean y;
      algorithm
        y := s == Types.Idle or s == Types.Execute or s == Types.Paused or s == Types.Held or s == Types.Completed or s == Types.Stopped or s == Types.Aborted;
      end steady;

      function unitCode "A unit's MTP code (VUnit)"
        input Types.Unit u;
        output Integer code;
      algorithm
        code := %s;
      end unitCode;
    end Internal;
''' % (" elseif ".join(("if " if i == 0 else "") + "u == Types.Unit.%s then %d" % (n, c) for i, (n, _, c) in enumerate(MTP_UNITS[:-1])) + " else %d" % MTP_UNITS[-1][2])
# (its state as the POL sees it, in the icon while it runs)
MTP_STATE_TEXT = "if StateCur == %d then \"%s\" " % (MTP_STATES[0][1], MTP_STATES[0][0]) + " ".join('elseif StateCur == %d then "%s"' % (c, n) for n, c in MTP_STATES[1:]) + ' else ""'
MTP_MODE_TEXT = 'if StateOffAct then "Off" elseif StateAutAct then (if SrcExtAct then "Aut Ext" else "Aut Int") else "Op"'
VIOLET_MTP = "{91, 33, 182}"
def mtp_ic(tag, *gs): return icon(rect("{{-100, 60}, {100, -60}}"), text("{{-90, 54}, {90, 26}}", tag, C), *gs, name("{{-150, 105}, {150, 70}}"))
MTS = par("Real", "Ts", "0.1", "s", "Cycle time: the period of the PLC task it runs in, its service's")[:-2] + " annotation(Evaluate = true);\n"
MODES = ('      parameter Integer ModeAtStart = Types.Operator "Its operation mode at the start: Types.Off (1), Operator (2), Automatic (3)";\n'
         '      parameter Integer SourceAtStart = Types.Ext "Its source mode at the start (in Automatic): Types.Int (1), Ext (2)";\n'
         '      parameter Boolean ModeByLogic = false "The PEA\'s logic switches its operation mode (StateOffAut, StateOpAut, StateAutAut; StateChannel 1), not the operator (StateOffOp …)";\n'
         '      parameter Boolean SourceByLogic = false "The PEA\'s logic switches its source mode (SrcIntAut, SrcExtAut; SrcChannel 1), not the operator (SrcIntOp, SrcExtOp)";\n')
MODE_INPUTS = ('      input Boolean StateOffOp = false, StateOpOp = false, StateAutOp = false "The operator asks for Off, Operator, Automatic";\n'
               '      input Boolean SrcIntOp = false, SrcExtOp = false "The operator asks for the source Internal, External";\n'
               '      input Boolean StateOffAut = false, StateOpAut = false, StateAutAut = false "The PEA\'s logic asks for Off, Operator, Automatic (with ModeByLogic)";\n'
               '      input Boolean SrcIntAut = false, SrcExtAut = false "The PEA\'s logic asks for the source Internal, External (with SourceByLogic)";\n')
MODE_OUTPUTS = ('      output Boolean StateOffAct(start = false, fixed = true), StateOpAct(start = false, fixed = true), StateAutAct(start = false, fixed = true) "The operation mode";\n'
                '      output Boolean SrcIntAct(start = false, fixed = true), SrcExtAct(start = false, fixed = true) "The source mode";\n'
                '      output Boolean StateChannel = ModeByLogic, SrcChannel = SourceByLogic "Who switches the modes: 0 the operator (*Op), 1 the PEA\'s logic (*Aut)";\n'
                '      output Integer WQC = 255 "Worst quality code: good";\n')
MODE_STATE = ('      discrete Integer m(start = ModeAtStart, fixed = true) "The operation mode";\n'
              '      discrete Integer src(start = SourceAtStart, fixed = true) "The source mode";\n')
MODE_EQS = """        m = Internal.mode(pre(m), if StateChannel then StateOffAut else StateOffOp, if StateChannel then StateOpAut else StateOpOp, if StateChannel then StateAutAut else StateAutOp);
        src = Internal.source(pre(src), if SrcChannel then SrcIntAut else SrcIntOp, if SrcChannel then SrcExtAut else SrcExtOp);
        StateOffAct = m == Types.Off;
        StateOpAct = m == Types.Operator;
        StateAutAct = m == Types.Automatic;
        SrcIntAct = src == Types.Int;
        SrcExtAct = src == Types.Ext;
"""
SOCKET = '      ParameterSocket Owner "To a procedure\'s Parameters (a procedure parameter, applied in any state) or to a service\'s Configuration (a configuration parameter, applied not in a transient state)" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));\n'
OSLEVEL = '      input Integer OSLevel = 0 "The operator station\'s level (the POL writes it)";\n'
VALUE_SOCKET = '      ParameterSocket Owner "To its procedure\'s Parameters: whose value it is" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));\n'
VSTATES = ('      parameter String State0 = "Off" "VState0: its text for false (in the MTP and the PLC\'s frame)" annotation(Dialog(group = "Texts"));\n'
           '      parameter String State1 = "On" "VState1: its text for true (in the MTP and the PLC\'s frame)" annotation(Dialog(group = "Texts"));\n')
def serv_param(cls, kind, desc, typ, conn, y, extra_par, extra_out, take):
    """A service parameter: requested (VExt by the POL, VOp by the operator, VInt by the PEA), VReq the
    request of its source in force, limited (sheet 4, 2022-10, 8.1.2: the value an Apply will take);
    its Apply takes VReq into VOut at once, where its ApplyEn allows (6.2.4: a procedure parameter
    in any state, the POL writing it before a Start or a Restart; a configuration parameter not in a
    transient state)."""
    return block(cls, desc,
        extra_par + MODES + '      parameter Boolean Synced = false "Sync at the start: its operation mode its service\'s";\n' + MTS + SOCKET + conn
        + '      input %s VExt%s, VOp%s, VInt%s "The value requested by the POL, by the operator, by the PEA";\n' % ((typ,) + ((" = 0",) * 3 if typ != "Boolean" else (" = false",) * 3))
        + '      input Boolean ApplyExt = false, ApplyOp = false, ApplyInt = false "Its request applied (a pulse)";\n' + MODE_INPUTS + OSLEVEL
        + '      input Boolean Sync = Synced "Its operation mode synchronised with its service\'s (the POL switches it): then the service\'s ProcParamApply… or ConfigParamApply… apply it too";\n'
        + '      output %s VReq(start = Start, fixed = true) "The value requested";\n' % typ
        + '      output %s VOut(start = Start, fixed = true) "The value in force";\n' % typ
        + '      output %s VFbk = VOut "Its feedback: VOut";\n' % typ
        + extra_out + '      output Boolean ApplyEn = Owner.Take "It takes an Apply now (a configuration parameter not while its service is in a transient state)";\n' + MODE_OUTPUTS,
        # (synced: its service's operation mode, and its service's applies too; unsynced again, it keeps the mode it had.
        # Its source mode stays its own: sheet 4 (2022-10), 8.1.4 and table 11, synchronises the ServiceOperationMode
        # alone; a service-wide apply reaches all synced parameters of the service, table 13, not the chosen procedure's)
        "      when sample(0, Ts) then\n" + MODE_EQS.replace("        m = Internal.mode(", "        m = if Sync then Owner.Mode else Internal.mode(")
        + "        VReq = if m == Types.Operator then %s elseif m == Types.Automatic and src == Types.Ext then %s\n          elseif m == Types.Automatic and src == Types.Int then %s else pre(VReq);\n" % (y("VOp"), y("VExt"), y("VInt"))
        + "        VOut = if %s and (m == Types.Operator and (ApplyOp or Sync and Owner.ApplyOp)\n          or m == Types.Automatic and src == Types.Ext and (ApplyExt or Sync and Owner.ApplyExt)\n          or m == Types.Automatic and src == Types.Int and (ApplyInt or Sync and Owner.ApplyInt)) then VReq else pre(VOut);\n      end when;\n" % take,
        mtp_ic(kind, text("{{-94, 20}, {94, -20}}", None, SETPOINT, 'String(VOut)' if typ != "Boolean" else 'if VOut then "1" else "0"')),  # (what the operator sets: a set point)
        protected=MODE_STATE)
ANA_LIM = lambda v: "min(Max, max(Min, %s))" % v
ANA_PAR = ('      parameter Real Start = 0 "VOut at the start";\n      parameter Real Min = 0 "Least value taken (VMin)";\n      parameter Real Max = 100 "Greatest value taken (VMax)";\n'
           '      parameter Real SclMin = Min "Scale\'s start (VSclMin)";\n      parameter Real SclMax = Max "Scale\'s end (VSclMax)";\n      parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";\n')
ANA_OUT = ('      output Real VMin = Min, VMax = Max "Its limits";\n      output Real VSclMin = SclMin, VSclMax = SclMax "Its scale";\n'
           '      output Integer VUnit = Internal.unitCode(Unit) "Its unit\'s MTP code";\n')
DINT_PAR = ANA_PAR.replace("parameter Real", "parameter Integer")
DINT_OUT = ANA_OUT.replace("output Real", "output Integer")
# (Owner.Take, the parameter's ApplyEn: a procedure's always, its service's not in a transient state)
TAKE = "Owner.Take"
def view(cls, tag, desc, u, v_decl, extra_par, extra_out, owner="", *more):
    # (an OSLevel the monitors only: sheet 3, 2020-09, tables 24 to 29; a view has none)
    return block(cls, desc, extra_par + u + owner + v_decl + extra_out + (OSLEVEL if cls.endswith("Mon") else "") + '      output Integer WQC = 255 "Worst quality code: good";\n', "",
                 mtp_ic(tag, text("{{-94, 20}, {94, -20}}", None, VALUE, "String(V)" if "Bin" not in cls else 'if V then "1" else "0"'), *more))
VIEW_PAR = '      parameter Real SclMin = 0 "Scale\'s start (VSclMin)";\n      parameter Real SclMax = 100 "Scale\'s end (VSclMax)";\n      parameter Types.Unit Unit = Types.Unit.percent "Its unit (VUnit)";\n'
VIEW_OUT = '      output Real VSclMin = SclMin, VSclMax = SclMax "Its scale";\n      output Integer VUnit = Internal.unitCode(Unit) "Its unit\'s MTP code";\n'
U_REAL = rin("U", pin_l(0), "", "The value shown")
U_BOOL = rin("U", pin_l(0), "", "The value shown", boolean=True)
U_INT = '      Modelica.Blocks.Interfaces.IntegerInput U "The value shown" annotation(Placement(transformation(extent = %s)));\n' % pin_l(0)
# AnaMon (VDI/VDE/NAMUR 2658-3, Table 25): an AnaView with its limits, alarm, warning and tolerance, high and
# low; each enabled by the PEA (V..En), its value set by the POL (V..Lim, its start the block's ..Lim), V..Act
# while U is beyond it
MON_LIMITS = [("AH", "alarm high", ">", 95), ("WH", "warning high", ">", 90), ("TH", "tolerance high", ">", 85),
              ("TL", "tolerance low", "<", 15), ("WL", "warning low", "<", 10), ("AL", "alarm low", "<", 5)]
MON_PAR = "".join('      parameter Boolean %sEn = false "Its %s limit monitored (V%sEn)";\n'
                  '      parameter Real %sLim = %g "Its %s limit at the start (V%sLim, which the POL may set)";\n' % (l, d, l, l, v, d, l) for l, d, _, v in MON_LIMITS)
MON_IO = "".join('      input Real V%sLim = %sLim "The %s limit (the POL may set it)";\n'
                 '      output Boolean V%sEn = %sEn "The %s limit monitored";\n'
                 '      output Boolean V%sAct = %sEn and U %s V%sLim "U beyond the %s limit";\n' % (l, l, d, l, l, d, l, l, op, l, d) for l, d, op, _ in MON_LIMITS)
# BinMon (Table 35): a BinView that tells a fluttering signal, counted once a cycle
BIN_MON = block("BinMon", "A binary indicator with flutter monitoring (BinMon, a BinView): V is U, for the POL to read; with FlutEn, VFlutAct says that U flutters: it changed more than VFlutCnt times, each within VFlutTi of the one before; it clears once U has kept its value for VFlutTi. The POL may set VFlutTi and VFlutCnt. Counted once a cycle Ts, as a PLC task runs it",
    '      parameter Boolean FlutEn = true "Flutter monitored (VFlutEn)";\n'
    + '      parameter Real FlutTi(unit = "s") = 10 "VFlutTi at the start: U kept that long is no flutter";\n'
    + '      parameter Integer FlutCnt = 5 "VFlutCnt at the start: the changes allowed, each within VFlutTi of the one before";\n' + VSTATES + MTS
    + U_BOOL + '      output Boolean V = U "The value";\n' + OSLEVEL
    + '      input Real VFlutTi = FlutTi "U kept that long is no flutter, in s (the POL may set it)";\n'
    + '      input Integer VFlutCnt = FlutCnt "The changes allowed, each within VFlutTi of the one before (the POL may set it)";\n'
    + '      output Boolean VFlutEn = FlutEn "Flutter monitored";\n'
    + '      output Boolean VFlutAct(start = false, fixed = true) "U flutters";\n'
    + '      output Integer WQC = 255 "Worst quality code: good";\n',
    """      when sample(0, Ts) then
        first = false;
        changed = not pre(first) and (U and not pre(last) or not U and pre(last));
        last = U;
        window = integer(VFlutTi/Ts + 0.5);
        quiet = if changed then 0 else min(pre(quiet) + 1, 1000000000);
        count = if not changed then pre(count) elseif pre(quiet) < window then pre(count) + 1 else 1;
        VFlutAct = FlutEn and count > VFlutCnt and quiet < window;
      end when;
""",
    mtp_ic("BIN MON", text("{{-94, 20}, {94, -20}}", None, VALUE, 'if VFlutAct then "flutters" elseif V then "1" else "0"')),
    protected=FIRST + '      discrete Boolean last(start = false, fixed = true) "U at the cycle before (its first: U, no change)";\n'
    + '      discrete Boolean changed(start = false, fixed = true) "U changed since the cycle before";\n'
    + '      discrete Integer window(start = 0, fixed = true) "VFlutTi in cycles (whole ones: a sum of Ts compared with a time is off by its rounding)";\n'
    + '      discrete Integer quiet(start = 0, fixed = true) "Cycles since U changed last";\n'
    + '      discrete Integer count(start = 0, fixed = true) "Its changes, each within VFlutTi of the one before";\n')
SERVICE = block("Service", "A service of the PEA (ServiceControl, VDI/VDE/NAMUR 2658-4): the full state machine (16 states, its transient ones a cycle each), run once a cycle Ts as a PLC task runs it. The POL commands it by CommandExt and chooses a procedure by ProcedureExt (in Automatic with the source External; in Operator by CommandOp and ProcedureOp); where a recipe's ServiceStep is connected to one of its procedures, the steps do so in the POL's place (Start from Idle, Reset once none calls). StateCur, CommandEn and ProcedureCur report. Its procedures connect to Procedures[i], i their ProcedureID; its configuration parameters to Configuration. Fault aborts it. A procedure's Done (self-completing) and Fault are taken a cycle later, as a PLC reads what the logic after it wrote",
    '      parameter Integer NumberOfProcedures = 1 "Its procedures: Procedures[1..n], each a ProcedureID";\n' + MODES + MTS
    # (its texts, sheet 4, 2022-10, 6.2.6 and 9.3: in the MTP's TextSet, by their numbers; the run and
    # the code know the numbers alone, GALEC knowing no strings)
    + '      parameter String PositionTexts[:] = fill("", 0) "Its position texts, PosTextID 1, 2 … (in the MTP\'s TextSet)" annotation(Dialog(group = "Texts"));\n'
    + '      parameter String Questions[:] = fill("", 0) "Its questions to the operator, each with its answers after a bar, \\"Vessel clean?|Yes|No\\": InteractQuestionID 1, 2 …, InteractAnswerID 1, 2 … (in the MTP\'s TextSet)" annotation(Dialog(group = "Texts"));\n'
    + '      ProcedurePort Procedures[NumberOfProcedures] "To its procedures, Procedures[i] to the one whose ProcedureID is i" annotation(Placement(transformation(extent = {{100, 30}, {120, 50}})));\n'
    + '      ParameterPort Configuration "To its configuration parameters" annotation(Placement(transformation(extent = {{100, -50}, {120, -30}})));\n'
    + rin("Fault", pin_l(0), "", "The PEA aborts it (an interlock)", boolean=True)
    + rin("Busy", pin_l(-30), "", "1 while the PEA's logic still works in a transient state (Starting, Stopping, Aborting …): the state holds until it is 0, its state change (SC); open, 0: a cycle each", boolean=True)
    + '      input Boolean ProcParamApplyExt = false, ProcParamApplyOp = false "The POL, the operator: all synced procedure parameters apply (pulses)";\n'
    + '      input Boolean ConfigParamApplyExt = false, ConfigParamApplyOp = false "The POL, the operator: all synced configuration parameters apply (pulses)";\n'
    + '      input Boolean ProcParamApplyInt = false, ConfigParamApplyInt = false "The PEA\'s logic: all synced procedure, configuration parameters apply";\n'
    + '      input Boolean ReportValueFreeze = false "The POL: its report values frozen";\n'
    + '      output Boolean ProcParamApplyEn = true "It takes a service-wide apply of its procedure parameters (in any state)";\n'
    + '      output Boolean ConfigParamApplyEn = steady "It takes a service-wide apply of its configuration parameters (not in a transient state)";\n'
    + '      input Integer CommandOp = 0, CommandExt = 0, CommandInt = 0 "A command (a pulse): by the operator, by the POL, by the PEA";\n'
    + '      input Integer ProcedureOp = 0, ProcedureExt = 0, ProcedureInt = 0 "The procedure chosen (its ProcedureID; 0: none): by the operator, by the POL, by the PEA";\n'
    + MODE_INPUTS + '      input Integer OSLevel = 0 "The operator station\'s level";\n'
    + '      input Integer PosTextID = 0 "From the PEA\'s logic: where it is, a position text\'s number (0: none)";\n'
    + '      input Integer InteractQuestionID = 0 "From the PEA\'s logic: a question to the operator, its number (0: none)";\n'
    + '      input Integer InteractAnswerID = 0 "The operator\'s answer, its number (the POL writes it; back to 0 once a cycle has taken it)";\n'
    + '      output Integer StateCur(start = Types.Idle, fixed = true) "Its state (Types: Idle 16, Execute 64 …)";\n'
    + '      output Integer CommandEn(start = 0, fixed = true) "The commands it takes now, a bit each";\n'
    + '      output Integer ProcedureCur(start = 0, fixed = true) "The procedure it runs (0: none)";\n'
    + '      output Integer ProcedureReq(start = 0, fixed = true) "The procedure requested, kept";\n' + MODE_OUTPUTS,
    """      when sample(0, Ts) then
""" + MODE_EQS + """        // (a recipe's steps in the POL's place where one is connected, the POL's commands first: the
        // procedure a step calls started from Idle, the service reset once no step calls any more)
        called = Internal.called(Procedures.Request);
        // (a step left by a reset while it calls the procedure that runs: aborted)
        aborted = Internal.called(Procedures.Abort);
        rcmd = if not recipe then 0 elseif aborted > 0 and aborted == pre(ProcedureCur) then Types.Abort elseif called > 0 and pre(StateCur) == Types.Idle then Types.Start elseif called == 0 and (pre(StateCur) == Types.Completed or pre(StateCur) == Types.Stopped or pre(StateCur) == Types.Aborted) then Types.Reset else 0;
        cmd = if m == Types.Operator then CommandOp elseif m == Types.Automatic then (if src == Types.Ext then (if CommandExt <> 0 then CommandExt else rcmd) else CommandInt) else 0;
        req = if m == Types.Operator then ProcedureOp elseif m == Types.Automatic then (if src == Types.Ext then (if ProcedureExt > 0 then ProcedureExt else called) else ProcedureInt) else 0;
        // (the request kept: what runs the PEA acknowledges ProcedureExt as the service starts)
        ProcedureReq = if req > 0 then req else pre(ProcedureReq);
        // (a command as the state before takes it, with this cycle's procedure request)
        StateCur = if m == Types.Off then pre(StateCur) else Internal.serviceNext(pre(StateCur), cmd, ProcedureReq, pre(continuous), pre(finished), pre(Fault), pre(Busy));
        // (taken as it enters Starting: one the POL chooses while Busy holds it there stays for the next start)
        ProcedureCur = if StateCur == Types.Starting and pre(StateCur) <> Types.Starting then ProcedureReq elseif StateCur == Types.Idle then 0 else pre(ProcedureCur);
        CommandEn = if m == Types.Off then 0 else Internal.commandEn(StateCur, ProcedureReq, pre(continuous));
        sel = Internal.selected(ProcedureCur, NumberOfProcedures);
        steady = Internal.steady(StateCur);
      end when;
      // (ports by alias only: a clocked value read through an unclocked expression comes a tick late)
      for i in 1:NumberOfProcedures loop
        Procedures[i].State = StateCur;
        Procedures[i].Selected = sel[i];
        Procedures[i].Online = not StateOffAct;
        Procedures[i].Mode = m;
        Procedures[i].ApplyExt = ProcParamApplyExt;
        Procedures[i].ApplyOp = ProcParamApplyOp;
        Procedures[i].ApplyInt = ProcParamApplyInt;
        Procedures[i].Freeze = ReportValueFreeze;
      end for;
      Configuration.State = StateCur;
      Configuration.Take = steady;
      Configuration.Mode = m;
      Configuration.ApplyExt = ConfigParamApplyExt;
      Configuration.ApplyOp = ConfigParamApplyOp;
      Configuration.ApplyInt = ConfigParamApplyInt;
      Configuration.Freeze = ReportValueFreeze;
""",
    mtp_ic("SERVICE", text("{{-94, 22}, {94, -8}}", None, VALUE, MTP_STATE_TEXT), text("{{-94, -14}, {94, -44}}", None, VIOLET_MTP, MTP_MODE_TEXT)),
    protected=MODE_STATE
    + '      discrete Integer cmd(start = 0, fixed = true) "The command of this cycle, from the source its modes say";\n'
    + '      discrete Integer req(start = 0, fixed = true) "The procedure requested this cycle";\n'
    + '      discrete Boolean steady(start = true, fixed = true) "Not in a transient state: its configuration parameters take their requests";\n'
    + '      discrete Boolean sel[NumberOfProcedures](each start = false, each fixed = true) "Which procedure is ProcedureCur";\n'
    + '      discrete Integer called(start = 0, fixed = true) "The procedure a recipe\'s step calls this cycle (0: none)";\n'
    + '      discrete Integer aborted(start = 0, fixed = true) "The procedure a recipe\'s step left by a reset called this cycle (0: none)";\n'
    + '      discrete Integer rcmd(start = 0, fixed = true) "The recipe\'s command this cycle";\n'
    + '      Boolean recipe = Internal.anyOf(Procedures.Recipe) "A recipe\'s steps call its procedures, in the POL\'s place";\n'
    + '      Boolean finished = sum(if Procedures[i].Done and Procedures[i].SelfCompleting and ProcedureCur == i then 1 else 0 for i in 1:NumberOfProcedures) > 0 "Its self-completing procedure is through";\n'
    + '      Boolean continuous = sum(if not Procedures[i].SelfCompleting and ProcedureCur == i then 1 else 0 for i in 1:NumberOfProcedures) > 0 "Its procedure is continuous: Complete ends it";\n')
PROCEDURE = block("Procedure", "A procedure of a service (ProcedureHealthView): its instance name the procedure's, connected to the service's Procedures[i] (i its ProcedureID). Execute while it runs, Starting for the cycle it starts (its logic resets); Done from its logic ends it if it is self-completing, else Complete does. Its procedure parameters, process values and report values connect to Parameters; a recipe\'s ServiceStep that calls it to Call[i] (NumberOfCalls of them; 0, the POL calls it)",
    '      parameter Boolean SelfCompleting = true "It ends by itself, by Done; else it runs until Complete or Stop (continuous)";\n' + MTS
    + '      parameter Integer NumberOfCalls = 0 "Recipe steps that call it (ServiceSteps), connected to Call[1..n]; 0, the POL calls it" annotation(Evaluate = true);\n'
    + '      ProcedureSocket Service "To its service\'s Procedures[i], i its ProcedureID" annotation(Placement(transformation(extent = {{-120, 30}, {-100, 50}})));\n'
    + '      CallSocket Call[NumberOfCalls] "From the recipe\'s steps that call it (ServiceSteps), each connected: NumberOfCalls of them" annotation(Placement(transformation(extent = {{-10, -80}, {10, -60}})));\n'
    + '      ParameterPort Parameters "To its procedure parameters, process values and report values" annotation(Placement(transformation(extent = {{-120, -50}, {-100, -30}})));\n'
    + rin("Done", pin_l(0), "", "Its logic is through (a self-completing procedure)", boolean=True)
    + rout("Execute", pin_r(40), "", "It runs", boolean=True).replace("Execute ", "Execute(start = false, fixed = true) ")
    + rout("Starting", pin_r(0), "", "The cycle it starts: its logic resets", boolean=True).replace("Starting ", "Starting(start = false, fixed = true) ")
    + '      output Integer CommandInfo(start = 0, fixed = true) "The commands its service would take with it as its procedure: CommandEn\'s bits, 0 Offline";\n'
    + '      output Integer WQC = 255 "Worst quality code: good";\n',
    """      Service.Done = Done;
      Service.SelfCompleting = SelfCompleting;
      // (Call read in the cycle only; none, the POL's procedure. An empty Call's fields only in a
      // structural branch: rumoca does not flatten them; a Call left open has no equation in Modelica)
      Service.Recipe = present;
      Service.Request = request;
      Service.Abort = aborted;
      for i in 1:NumberOfCalls loop
        Call[i].State = Service.State;
      end for;
      if NumberOfCalls > 0 then
        when sample(0, Ts) then
          present = Internal.anyOf(Call.Present);
          request = Internal.anyOf(Call.Request);
          aborted = Internal.anyOf(Call.Abort);
        end when;
      else
        present = false;
        request = false;
        aborted = false;
      end if;
      when sample(0, Ts) then
        Execute = Service.Selected and Service.State == Types.Execute;
        Starting = Service.Selected and Service.State == Types.Starting;
        CommandInfo = if Service.Online then Internal.commandEn(Service.State, 1, not SelfCompleting) else 0;
      end when;
      Parameters.State = Service.State;
      Parameters.Take = true;
      Parameters.Mode = Service.Mode;
      Parameters.ApplyExt = Service.ApplyExt;
      Parameters.ApplyOp = Service.ApplyOp;
      Parameters.ApplyInt = Service.ApplyInt;
      Parameters.Freeze = Service.Freeze;
""",
    mtp_ic("PROC", text("{{-94, 22}, {94, -8}}", None, VALUE, 'if Execute then "Execute" elseif Starting then "Starting" else ""')),
    protected='      discrete Boolean present(start = false, fixed = true) "A recipe\'s step is connected to it: the recipe calls, not the POL";\n      discrete Boolean request(start = false, fixed = true) "A recipe\'s step calls it this cycle";\n      discrete Boolean aborted(start = false, fixed = true) "A recipe\'s step that calls it is left by a reset this cycle";\n')
# Active elements (VDI/VDE/NAMUR 2658-3, 2020-09, 8.4): an on/off valve (BinVlv) and a drive (BinDrv), with
# Feedback Monitoring their Mon variants; in front of the plant's drive as its operating and control side.
# Their operation mode (7.10, no source mode), locks (7.12: Permit a switch-on lock, Interlock and Protect
# put it into its safe position, Protect latched until a reset), reset (7.14), feedback (7.9) and its
# monitoring (7.13), each a cycle of Ts. Inputs Perm, Intl, Prot: 1 while the lock's condition holds (the
# attributes Permit, Interlock, Protect: 1 too while a lock is not enabled); a monitored error takes effect
# the cycle after it.
def state_only(s): return "".join(l + "\n" for l in s.splitlines() if "Src" not in l and "Source" not in l)
ACT_MODES = state_only(MODES).replace('ModeAtStart = Types.Operator "Its operation mode at the start', 'ModeAtStart = Types.Automatic "Its operation mode at the start (Automatic: it follows the PEA\'s logic)')
ACT_MODE_INPUTS = state_only(MODE_INPUTS)
ACT_MODE_OUTPUTS = state_only(MODE_OUTPUTS) + '      output Boolean StateChannel = ModeByLogic "Who switches its operation mode: 0 the operator (*Op), 1 the PEA\'s logic (*Aut)";\n'
ACT_MODE_EQS = state_only(MODE_EQS)
ACT_MODE_TEXT = 'if StateOffAct then "Off" elseif StateAutAct then "Aut" else "Op"'
LOCK_PAR = ('      parameter Boolean WithPermit = false "Its Permit lock enabled (PermEn): Perm 0 keeps it from switching on";\n'
            '      parameter Boolean WithInterlock = false "Its Interlock enabled (IntlEn): Intl 0 puts it into its safe position";\n'
            '      parameter Boolean WithProtect = false "Its Protect lock enabled (ProtEn): Prot 0 puts it into its safe position until a reset";\n')
LOCK_IN = lambda xs: (rin("Perm", pin_b(xs[0]), "", "1: switching on permitted (Permit)", start="true", rot=90, boolean=True)
                      + rin("Intl", pin_b(xs[1]), "", "1: no interlock (0: its safe position)", start="true", rot=90, boolean=True)
                      + rin("Prot", pin_b(xs[2]), "", "1: no protective trip (0: its safe position, latched until a reset)", start="true", rot=90, boolean=True))
LOCK_OUT = ('      output Boolean PermEn = WithPermit, IntlEn = WithInterlock, ProtEn = WithProtect "Its locks enabled";\n'
            '      output Boolean Permit(start = true, fixed = true), Interlock(start = true, fixed = true), Protect(start = true, fixed = true) "1: the lock lets it (Protect: until a reset)";\n'
            '      input Boolean ResetOp = false "The operator\'s reset (a pulse): Protect, once Prot is 1 again, and a monitored error";\n')
LOCK_EQS = """        Permit = not PermEn or Perm;
        Interlock = not IntlEn or Intl;
        Protect = not ProtEn or Prot and (pre(Protect) or ResetOp or ResetAut);
"""
MON_PAR_ACT = ('      parameter Boolean Monitor = true "MonEn at the start: its feedback monitored (the POL may switch it)";\n'
               '      parameter Boolean MonitorSafePos = true "A monitored error puts it into its safe position (MonSafePos; a drive: stopped); false, it holds";\n'
               '      parameter Real StaticTime(unit = "s") = 5 "MonStatTi: how long the feedback may leave what it was commanded to unasked";\n'
               '      parameter Real DynamicTime(unit = "s") = 10 "MonDynTi: how long the feedback may take to follow a command";\n')
MON_OUT_ACT = ('      input Boolean MonEn = Monitor "Its feedback monitored (the POL may switch it)";\n'
               '      output Boolean MonSafePos = MonitorSafePos "A monitored error puts it into its safe position";\n'
               '      output Real MonStatTi = StaticTime, MonDynTi = DynamicTime "Its monitoring times, in s";\n'
               '      output Boolean MonStatErr(start = false, fixed = true) "Static error: the feedback left what it was commanded to, unasked, for MonStatTi";\n'
               '      output Boolean MonDynErr(start = false, fixed = true) "Dynamic error: the feedback did not follow a command within MonDynTi";\n')
MON_STATE_ACT = ('      discrete Boolean changed(start = false, fixed = true) "The command changed this cycle";\n'
                 '      discrete Integer since(start = 0, fixed = true) "Cycles since the command changed";\n'
                 '      discrete Boolean reached(start = true, fixed = true) "The feedback agreed with the command since it changed";\n'
                 '      discrete Integer away(start = 0, fixed = true) "Cycles the feedback has disagreed after it had agreed";\n')
def mon_eqs(ctrl_changed, mismatch):
    return """        changed = %s;
        since = if changed then 0 else min(pre(since) + 1, 1000000000);
        reached = if changed then not (%s) else pre(reached) or not (%s);
        away = if reached and (%s) then min(pre(away) + 1, 1000000000) else 0;
        MonDynErr = MonEn and (pre(MonDynErr) and not (ResetOp or ResetAut) or not reached and since >= integer(MonDynTi/Ts + 0.5));
        MonStatErr = MonEn and (pre(MonStatErr) and not (ResetOp or ResetAut) or away > 0 and away >= integer(MonStatTi/Ts + 0.5));
""" % (ctrl_changed, mismatch, mismatch, mismatch)
def bin_vlv(mon):
    cls = "MonBinVlv" if mon else "BinVlv"
    err = " or (pre(MonStatErr) or pre(MonDynErr)) and MonSafePos" if mon else ""
    mismatch = "Ctrl and (not OpenFbk or CloseFbk) or not Ctrl and (OpenFbk or not CloseFbk)"
    desc = ("An on/off valve's operating and control side (%s, VDI/VDE/NAMUR 2658-3): Ctrl, open or closed, to the plant's valve drive. "
            "In Operator the POL opens and closes it (OpenOp, CloseOp), in Automatic the PEA's logic (OpenAut, CloseAut; both at once: its safe position). "
            "Interlock (Intl 0) and Protect (Prot 0, latched until ResetOp or ResetAut) put it into its safe position SafeOpen; Permit (Perm 0) keeps it from leaving it. "
            "OpenFbk and CloseFbk from Ctrl, or from the plant's end position switches (OpenSensor, CloseSensor)%s. Run once a cycle Ts, as a PLC task runs it"
            % (cls, "; their disagreement with Ctrl monitored (Feedback Monitoring): MonDynErr if they do not follow a command within MonDynTi, MonStatErr if they leave it unasked for MonStatTi, each until a reset" if mon else ""))
    return block(cls, desc,
        '      parameter Boolean SafeOpen = false "Its safe position (SafePos): open (true) or closed (false)";\n'
        + '      parameter Boolean HasSafePos = true "It has a safe position (SafePosEn); false, a lock holds it where it is";\n'
        + LOCK_PAR
        + '      parameter Boolean OpenFbkFromCtrl = true "OpenFbk worked out from Ctrl (OpenFbkCalc); false, OpenSensor";\n'
        + '      parameter Boolean CloseFbkFromCtrl = true "CloseFbk worked out from Ctrl (CloseFbkCalc); false, CloseSensor";\n'
        + (MON_PAR_ACT if mon else "") + ACT_MODES + MTS
        + rin("OpenAut", pin_l(40), "", "The PEA's logic: open (in Automatic)", boolean=True) + rin("CloseAut", pin_l(0), "", "The PEA's logic: close (in Automatic)", boolean=True)
        + rin("ResetAut", pin_l(-40), "", "The PEA's logic: reset (Protect, a monitored error)", boolean=True) + LOCK_IN((-60, 0, 60))
        + rout("Ctrl", pin_r(40), "", "1: open, 0: closed; to the valve's drive", boolean=True).replace("BooleanOutput Ctrl ", "BooleanOutput Ctrl(start = SafeOpen, fixed = true) ")
        + rin("OpenSensor", pin_r(0), "", "The valve's open end position switch (without OpenFbkFromCtrl)", boolean=True)
        + rin("CloseSensor", pin_r(-40), "", "The valve's closed end position switch (without CloseFbkFromCtrl)", boolean=True)
        + '      input Boolean OpenOp = false, CloseOp = false "The operator\'s open and close (pulses, in Operator)";\n'
        + ACT_MODE_INPUTS + OSLEVEL
        + '      output Boolean SafePos = SafeOpen, SafePosEn = HasSafePos "Its safe position: open (1) or closed (0); whether it has one";\n'
        + '      output Boolean SafePosAct(start = false, fixed = true) "A lock (or a monitored error) holds it in its safe position";\n'
        + '      output Boolean OpenFbkCalc = OpenFbkFromCtrl, CloseFbkCalc = CloseFbkFromCtrl "Its feedbacks worked out from Ctrl (1) or sensed (0)";\n'
        + '      output Boolean OpenFbk(start = SafeOpen, fixed = true), CloseFbk(start = not SafeOpen, fixed = true) "Open, closed";\n'
        + LOCK_OUT + (MON_OUT_ACT if mon else "") + ACT_MODE_OUTPUTS,
        "      when sample(0, Ts) then\n" + ACT_MODE_EQS + LOCK_EQS
        + "        SafePosAct = not Interlock or not Protect%s;\n" % err
        + """        Ctrl = if SafePosAct then (if SafePosEn then SafePos else pre(Ctrl))
          elseif StateOffAct then pre(Ctrl)
          elseif (StateOpAct and OpenOp or StateAutAct and OpenAut) and (StateOpAct and CloseOp or StateAutAct and CloseAut) then SafePos
          elseif (StateOpAct and OpenOp or StateAutAct and OpenAut) and (Permit or SafePos) then true
          elseif (StateOpAct and CloseOp or StateAutAct and CloseAut) and (Permit or not SafePos) then false
          else pre(Ctrl);
        OpenFbk = if OpenFbkCalc then Ctrl else OpenSensor;
        CloseFbk = if CloseFbkCalc then not Ctrl else CloseSensor;
""" + (mon_eqs("Ctrl and not pre(Ctrl) or pre(Ctrl) and not Ctrl", mismatch) if mon else "") + "      end when;\n",
        mtp_ic("MON BIN VLV" if mon else "BIN VLV", text("{{-94, 20}, {94, -20}}", None, VALUE, 'if SafePosAct then "Safe" elseif OpenFbk then "Open" elseif CloseFbk then "Closed" else "Moving"'),
               text("{{-94, -26}, {50, -54}}", None, VIOLET_MTP, ACT_MODE_TEXT), lamp("{{64, -30}, {90, -52}}", "SafePosAct" + (" or MonStatErr or MonDynErr" if mon else ""), bad=True), URGENT("not Protect")),
        protected=MODE_STATE.split("\n")[0] + "\n" + (MON_STATE_ACT if mon else ""))
def bin_drv(mon):
    cls = "MonBinDrv" if mon else "BinDrv"
    mismatch = "FwdFbk and not FwdCtrl or FwdCtrl and not FwdFbk or RevFbk and not RevCtrl or RevCtrl and not RevFbk"
    desc = ("A drive's operating and control side, on and off and its direction (%s, VDI/VDE/NAMUR 2658-3): FwdCtrl and RevCtrl to the plant's motor. "
            "In Operator the POL starts and stops it (FwdOp, RevOp, StopOp), in Automatic the PEA's logic (FwdAut, RevAut, StopAut); Stop before Fwd and Rev, Fwd and Rev at once leave it as it was; "
            "a direction not enabled (Forward, Reverse) is not taken. Interlock (Intl 0) and Protect (Prot 0, latched until ResetOp or ResetAut) put it into its safe position (SafeRunning: forward, else stopped); "
            "Permit (Perm 0) keeps it from starting; Trip 0 (its motor protection) stops it. FwdFbk and RevFbk from the controls, or from the plant (FwdSensor, RevSensor)%s. Run once a cycle Ts, as a PLC task runs it"
            % (cls, "; their disagreement with the controls monitored (Feedback Monitoring): MonDynErr if they do not follow a command within MonDynTi, MonStatErr if they leave it unasked for MonStatTi, each until a reset; an error stops it with MonSafePos" if mon else ""))
    err = " or (pre(MonStatErr) or pre(MonDynErr)) and MonSafePos" if mon else ""
    return block(cls, desc,
        '      parameter Boolean SafeRunning = false "Its safe position (SafePos): running forward (true) or stopped (false)";\n'
        + '      parameter Boolean Forward = true "It may run forward (FwdEn)";\n' + '      parameter Boolean Reverse = false "It may run in reverse (RevEn)";\n'
        + LOCK_PAR
        + '      parameter Boolean FwdFbkFromCtrl = true "FwdFbk worked out from FwdCtrl (FwdFbkCalc); false, FwdSensor";\n'
        + '      parameter Boolean RevFbkFromCtrl = true "RevFbk worked out from RevCtrl (RevFbkCalc); false, RevSensor";\n'
        + (MON_PAR_ACT if mon else "") + ACT_MODES + MTS
        + rin("FwdAut", pin_l(45), "", "The PEA's logic: run forward (in Automatic)", boolean=True) + rin("RevAut", pin_l(15), "", "The PEA's logic: run in reverse (in Automatic)", boolean=True)
        + rin("StopAut", pin_l(-15), "", "The PEA's logic: stop (in Automatic)", boolean=True) + rin("ResetAut", pin_l(-45), "", "The PEA's logic: reset (Protect, a monitored error)", boolean=True)
        + LOCK_IN((-75, -25, 25))
        + rin("Trip", pin_b(75), "", "Its motor protection: 1 no error, 0 tripped (stops it)", start="true", rot=90, boolean=True)
        + rout("FwdCtrl", pin_r(45), "", "1: run forward; to the motor", boolean=True).replace("BooleanOutput FwdCtrl ", "BooleanOutput FwdCtrl(start = false, fixed = true) ")
        + rout("RevCtrl", pin_r(15), "", "1: run in reverse; to the motor", boolean=True).replace("BooleanOutput RevCtrl ", "BooleanOutput RevCtrl(start = false, fixed = true) ")
        + rin("FwdSensor", pin_r(-15), "", "The motor runs forward, as the plant reports it (without FwdFbkFromCtrl)", boolean=True)
        + rin("RevSensor", pin_r(-45), "", "The motor runs in reverse, as the plant reports it (without RevFbkFromCtrl)", boolean=True)
        + '      input Boolean FwdOp = false, RevOp = false, StopOp = false "The operator\'s forward, reverse, stop (pulses, in Operator)";\n'
        + ACT_MODE_INPUTS + OSLEVEL
        + '      output Boolean SafePos = SafeRunning "Its safe position: running (1) or stopped (0)";\n'
        + '      output Boolean SafePosAct(start = false, fixed = true) "A lock (or a monitored error) holds it in its safe position";\n'
        + '      output Boolean FwdEn = Forward, RevEn = Reverse "Its directions enabled";\n'
        + '      output Boolean FwdFbkCalc = FwdFbkFromCtrl, RevFbkCalc = RevFbkFromCtrl "Its feedbacks worked out from the controls (1) or sensed (0)";\n'
        + '      output Boolean FwdFbk(start = false, fixed = true), RevFbk(start = false, fixed = true) "Running forward, in reverse";\n'
        + LOCK_OUT + (MON_OUT_ACT if mon else "") + ACT_MODE_OUTPUTS,
        "      when sample(0, Ts) then\n" + ACT_MODE_EQS + LOCK_EQS
        + "        SafePosAct = not Interlock or not Protect%s;\n" % err
        + """        run = if SafePosAct then (if SafePos%s then 1 else 0)
          elseif not Trip then 0
          elseif StateOffAct then pre(run)
          elseif StateOpAct and StopOp or StateAutAct and StopAut then 0
          elseif (StateOpAct and FwdOp or StateAutAct and FwdAut) and FwdEn and (StateOpAct and RevOp or StateAutAct and RevAut) and RevEn then pre(run)
          elseif (StateOpAct and FwdOp or StateAutAct and FwdAut) and FwdEn and (Permit or pre(run) == 1) then 1
          elseif (StateOpAct and RevOp or StateAutAct and RevAut) and RevEn and (Permit or pre(run) == -1) then -1
          else pre(run);
        FwdCtrl = run == 1;
        RevCtrl = run == -1;
        FwdFbk = if FwdFbkCalc then FwdCtrl else FwdSensor;
        RevFbk = if RevFbkCalc then RevCtrl else RevSensor;
""" % (" and not (pre(MonStatErr) or pre(MonDynErr))" if mon else "") + (mon_eqs("run <> pre(run)", mismatch) if mon else "") + "      end when;\n",
        mtp_ic("MON BIN DRV" if mon else "BIN DRV", text("{{-94, 20}, {94, -20}}", None, VALUE, 'if SafePosAct then "Safe" elseif not Trip then "Trip" elseif FwdFbk then "Fwd" elseif RevFbk then "Rev" else "Stop"'),
               text("{{-94, -26}, {50, -54}}", None, VIOLET_MTP, ACT_MODE_TEXT), lamp("{{64, -30}, {90, -52}}", "SafePosAct or not Trip" + (" or MonStatErr or MonDynErr" if mon else ""), bad=True), URGENT("not Protect or not Trip")),
        protected=MODE_STATE.split("\n")[0] + "\n" + '      discrete Integer run(start = 0, fixed = true) "1 forward, -1 reverse, 0 stopped";\n' + (MON_STATE_ACT if mon else ""))
# The analog ones (8.4.3, 8.4.5): a set point as well, from the PEA's logic (Int: PosInt, RpmInt) or the
# POL (Manual: PosMan, RpmMan) by the source mode (7.10.2: Internal before Manual), within its limits.
SRC_PAR = ('      parameter Integer SourceAtStart = Types.Int "Its source at the start: Types.Int (1), the set point from the PEA\'s logic; Types.Man (2), Manual, the POL\'s";\n'
           '      parameter Boolean SourceByLogic = false "The PEA\'s logic switches its source (SrcIntAut, SrcManAut; SrcChannel 1), not the operator (SrcIntOp, SrcManOp)";\n')
SRC_IN = ('      input Boolean SrcIntOp = false, SrcManOp = false "The operator asks for the source Internal, Manual";\n'
          '      input Boolean SrcIntAut = false, SrcManAut = false "The PEA\'s logic asks for the source Internal, Manual (with SourceByLogic)";\n')
SRC_OUT = ('      output Boolean SrcIntAct(start = SourceAtStart == Types.Int, fixed = true), SrcManAct(start = SourceAtStart == Types.Man, fixed = true) "The source: Internal, Manual";\n'
           '      output Boolean SrcChannel = SourceByLogic "Who switches its source: 0 the operator (*Op), 1 the PEA\'s logic (*Aut)";\n')
SRC_EQS = """        src = if (if SrcChannel then SrcIntAut else SrcIntOp) then Types.Int elseif (if SrcChannel then SrcManAut else SrcManOp) then Types.Man else pre(src);
        SrcIntAct = src == Types.Int;
        SrcManAct = src == Types.Man;
"""
SRC_STATE = '      discrete Integer src(start = SourceAtStart, fixed = true) "The source";\n'
def setpoint_par(what, start):
    return ('      parameter Real Min = 0 "The least %s taken (%sMin)";\n      parameter Real Max = 100 "The greatest %s taken (%sMax)";\n' % (what, PRE[what], what, PRE[what])
            + '      parameter Real SclMin = Min "Its scale\'s start (%sSclMin)";\n      parameter Real SclMax = Max "Its scale\'s end (%sSclMax)";\n' % (PRE[what], PRE[what])
            + '      parameter Types.Unit Unit = Types.Unit.percent "Its unit (%sUnit)";\n' % PRE[what]
            + '      parameter Real ManualStart = %s "%sMan at the start: the POL\'s set point";\n' % (start, PRE[what]))
PRE = {"position": "Pos", "speed": "Rpm"}
def setpoint_out(x):
    return ('      output Real %sMin = Min, %sMax = Max "Its set point\'s limits";\n' % (x, x)
            + '      output Real %sSclMin = SclMin, %sSclMax = SclMax "Its scale";\n' % (x, x)
            + '      output Integer %sUnit = Internal.unitCode(Unit) "Its unit\'s MTP code";\n' % x
            + '      input Real %sMan = ManualStart "The POL\'s set point (Manual)";\n' % x
            + '      output Real %sRbk(start = 0, fixed = true) "The set point read back: %sInt or %sMan, as the source says";\n' % (x, x, x))
def ana_vlv(mon):
    cls = "MonAnaVlv" if mon else "AnaVlv"
    err = " or (pre(MonStatErr) or pre(MonDynErr)) and MonSafePos" if mon else ""
    opn, cls_ = "(StateOpAct and OpenOp or StateAutAct and OpenAut)", "(StateOpAct and CloseOp or StateAutAct and CloseAut)"
    mismatch = "OpenFbk and not openEnd or openEnd and not OpenFbk or CloseFbk and not closeEnd or closeEnd and not CloseFbk"
    desc = ("An analog valve's operating and control side (%s, VDI/VDE/NAMUR 2658-3): Pos, its position set point, to the plant's positioner. "
            "Open, it follows its set point within Min..Max: PosInt from the PEA's logic or PosMan from the POL, as its source says (Internal, Manual); closed, Min. "
            "In Operator the POL opens and closes it (OpenOp, CloseOp), in Automatic the PEA's logic (OpenAut, CloseAut). "
            "Interlock (Intl 0) and Protect (Prot 0, latched until ResetOp or ResetAut) put it into its safe position (SafeOpen: Max, else Min; without HasSafePos it holds), and it goes on as it was once they are gone; Permit (Perm 0) keeps it from leaving it. "
            "OpenFbk, CloseFbk and PosFbk worked out from Pos or from the plant (OpenSensor, CloseSensor, PosSensor)%s. Run once a cycle Ts, as a PLC task runs it"
            % (cls, "; their disagreement monitored (Feedback Monitoring: MonDynErr, MonStatErr, each until a reset), and the position: PosReachedFbk within PosTolerance, MonPosErr while it is not reached for MonPosTi" if mon else ""))
    return block(cls, desc,
        '      parameter Boolean SafeOpen = false "Its safe position (SafePos): Max (true) or Min (false)";\n'
        + '      parameter Boolean HasSafePos = true "It has a safe position (SafePosEn); false, a lock holds Pos where it is";\n'
        + LOCK_PAR + setpoint_par("position", "0")
        + '      parameter Boolean OpenFbkFromCtrl = true "OpenFbk worked out, Pos at Max (OpenFbkCalc); false, OpenSensor";\n'
        + '      parameter Boolean CloseFbkFromCtrl = true "CloseFbk worked out, Pos at Min (CloseFbkCalc); false, CloseSensor";\n'
        + '      parameter Boolean PosFbkFromCtrl = true "PosFbk worked out, Pos (PosFbkCalc); false, PosSensor";\n'
        + (MON_PAR_ACT + '      parameter Real Tolerance = 2 "PosTolerance: PosFbk this near Pos is the position reached";\n'
                       + '      parameter Real PositionTime(unit = "s") = 15 "MonPosTi: how long the position may stay unreached";\n' if mon else "")
        + ACT_MODES + SRC_PAR + MTS
        + rin("OpenAut", pin_l(45), "", "The PEA's logic: open (in Automatic)", boolean=True) + rin("CloseAut", pin_l(15), "", "The PEA's logic: close (in Automatic)", boolean=True)
        + rin("PosInt", pin_l(-15), "", "The PEA's logic's position set point (source Internal)") + rin("ResetAut", pin_l(-45), "", "The PEA's logic: reset (Protect, a monitored error)", boolean=True)
        + LOCK_IN((-60, 0, 60))
        + rout("Pos", pin_r(45), "", "The position set point in force; to the valve's positioner (Value)").replace("RealOutput Pos ", "RealOutput Pos(start = Min, fixed = true) ")
        + rin("OpenSensor", pin_r(15), "", "The valve's open end position switch (without OpenFbkFromCtrl)", boolean=True)
        + rin("CloseSensor", pin_r(-15), "", "The valve's closed end position switch (without CloseFbkFromCtrl)", boolean=True)
        + rin("PosSensor", pin_r(-45), "", "The valve's position as measured (without PosFbkFromCtrl)")
        + '      input Boolean OpenOp = false, CloseOp = false "The operator\'s open and close (pulses, in Operator)";\n'
        + ACT_MODE_INPUTS + SRC_IN + OSLEVEL
        + '      output Boolean SafePos = SafeOpen, SafePosEn = HasSafePos "Its safe position: Max (1) or Min (0); whether it has one";\n'
        + '      output Boolean SafePosAct(start = false, fixed = true) "A lock (or a monitored error) holds it in its safe position";\n'
        + '      output Boolean OpenAct(start = false, fixed = true), CloseAct(start = true, fixed = true) "It is set to open, to close";\n'
        + setpoint_out("Pos")
        + '      output Boolean OpenFbkCalc = OpenFbkFromCtrl, CloseFbkCalc = CloseFbkFromCtrl, PosFbkCalc = PosFbkFromCtrl "Its feedbacks worked out from Pos (1) or sensed (0)";\n'
        + '      output Boolean OpenFbk(start = false, fixed = true), CloseFbk(start = true, fixed = true) "At its open, its closed end";\n'
        + '      output Real PosFbk(start = Min, fixed = true) "Its position";\n'
        + LOCK_OUT
        + (MON_OUT_ACT + '      output Boolean PosReachedFbk(start = true, fixed = true) "PosFbk within PosTolerance of Pos";\n'
                       + '      output Real PosTolerance = Tolerance, MonPosTi = PositionTime "Its position\'s tolerance; how long it may stay unreached, in s";\n'
                       + '      output Boolean MonPosErr(start = false, fixed = true) "The position not reached for MonPosTi";\n' if mon else "")
        + ACT_MODE_OUTPUTS + SRC_OUT,
        "      when sample(0, Ts) then\n" + ACT_MODE_EQS + SRC_EQS + LOCK_EQS
        + "        SafePosAct = not Interlock or not Protect%s;\n" % err
        + """        // (a lock leaves it as it was set: it goes on so once the lock is gone)
        OpenAct = if SafePosAct or StateOffAct then pre(OpenAct)
          elseif %s and %s then SafePos
          elseif %s and (Permit or SafePos) then true
          elseif %s and (Permit or not SafePos) then false
          else pre(OpenAct);
        CloseAct = not OpenAct;
        PosRbk = if SrcIntAct then PosInt else PosMan;
        Pos = if SafePosAct then (if SafePosEn then (if SafePos then PosMax else PosMin) else pre(Pos)) elseif OpenAct then min(PosMax, max(PosMin, PosRbk)) else PosMin;
        PosFbk = if PosFbkCalc then Pos else PosSensor;
        OpenFbk = if OpenFbkCalc then Pos >= PosMax else OpenSensor;
        CloseFbk = if CloseFbkCalc then Pos <= PosMin else CloseSensor;
""" % (opn, cls_, opn, cls_)
        + ("""        openEnd = Pos >= PosMax;
        closeEnd = Pos <= PosMin;
""" + mon_eqs("openEnd and not pre(openEnd) or pre(openEnd) and not openEnd or closeEnd and not pre(closeEnd) or pre(closeEnd) and not closeEnd", mismatch)
           + """        PosReachedFbk = abs(PosFbk - Pos) <= PosTolerance;
        apart = if PosReachedFbk then 0 else min(pre(apart) + 1, 1000000000);
        MonPosErr = MonEn and apart > 0 and apart >= integer(MonPosTi/Ts + 0.5);
""" if mon else "") + "      end when;\n",
        mtp_ic("MON ANA VLV" if mon else "ANA VLV", text("{{-94, 20}, {94, -20}}", None, VALUE, 'if SafePosAct then "Safe" elseif OpenAct then String(Pos, significantDigits = 3) + " %" else "Closed"'),
               text("{{-94, -26}, {50, -54}}", None, VIOLET_MTP, ACT_MODE_TEXT), lamp("{{64, -30}, {90, -52}}", "SafePosAct" + (" or MonStatErr or MonDynErr or MonPosErr" if mon else ""), bad=True), URGENT("not Protect")),
        protected=MODE_STATE.split("\n")[0] + "\n" + SRC_STATE
        + (MON_STATE_ACT + '      discrete Boolean openEnd(start = false, fixed = true), closeEnd(start = true, fixed = true) "Pos at its ends: what the end switches should say";\n'
                         + '      discrete Integer apart(start = 0, fixed = true) "Cycles the position has not been reached";\n' if mon else ""))
def ana_drv(mon):
    cls = "MonAnaDrv" if mon else "AnaDrv"
    err = " or (pre(MonStatErr) or pre(MonDynErr)) and MonSafePos" if mon else ""
    mismatch = "FwdFbk and not FwdCtrl or FwdCtrl and not FwdFbk or RevFbk and not RevCtrl or RevCtrl and not RevFbk"
    fwd, rev = "(StateOpAct and FwdOp or StateAutAct and FwdAut) and FwdEn", "(StateOpAct and RevOp or StateAutAct and RevAut) and RevEn"
    desc = ("A drive's operating and control side with its speed (%s, VDI/VDE/NAMUR 2658-3): FwdCtrl and RevCtrl to the plant's motor, Rpm its speed set point within Min..Max, "
            "from the PEA's logic (RpmInt) or the POL (RpmMan) as its source says (Internal, Manual). "
            "In Operator the POL starts and stops it (FwdOp, RevOp, StopOp), in Automatic the PEA's logic (FwdAut, RevAut, StopAut); Stop before Fwd and Rev, Fwd and Rev at once leave it as it was. "
            "Interlock (Intl 0) and Protect (Prot 0, latched until ResetOp or ResetAut) put it into its safe position (SafeRunning: forward, else stopped); Permit (Perm 0) keeps it from starting; Trip 0 stops it. "
            "FwdFbk, RevFbk and RpmFbk worked out or from the plant (FwdSensor, RevSensor, RpmSensor)%s. Run once a cycle Ts, as a PLC task runs it"
            % (cls, "; their disagreement monitored (Feedback Monitoring: MonDynErr, MonStatErr, each until a reset; an error stops it with MonSafePos), RpmErr = Rpm - RpmFbk, alarms on RpmFbk above RpmAHLim and, running, below RpmALLim" if mon else ""))
    return block(cls, desc,
        '      parameter Boolean SafeRunning = false "Its safe position (SafePos): running forward (true) or stopped (false)";\n'
        + '      parameter Boolean Forward = true "It may run forward (FwdEn)";\n' + '      parameter Boolean Reverse = false "It may run in reverse (RevEn)";\n'
        + LOCK_PAR + setpoint_par("speed", "100")
        + '      parameter Boolean FwdFbkFromCtrl = true "FwdFbk worked out from FwdCtrl (FwdFbkCalc); false, FwdSensor";\n'
        + '      parameter Boolean RevFbkFromCtrl = true "RevFbk worked out from RevCtrl (RevFbkCalc); false, RevSensor";\n'
        + '      parameter Boolean RpmFbkFromCtrl = true "RpmFbk worked out, Rpm while it runs (RpmFbkCalc); false, RpmSensor";\n'
        + (MON_PAR_ACT + '      parameter Boolean HighAlarm = false "Its speed above RpmAHLim an alarm (RpmAHEn)";\n'
                       + '      parameter Boolean LowAlarm = false "Its speed below RpmALLim, while it runs, an alarm (RpmALEn)";\n'
                       + '      parameter Real HighLimit = 100 "RpmAHLim at the start (the POL may set it)";\n'
                       + '      parameter Real LowLimit = 0 "RpmALLim at the start (the POL may set it)";\n' if mon else "")
        + ACT_MODES + SRC_PAR + MTS
        + rin("FwdAut", pin_l(50), "", "The PEA's logic: run forward (in Automatic)", boolean=True) + rin("RevAut", pin_l(25), "", "The PEA's logic: run in reverse (in Automatic)", boolean=True)
        + rin("StopAut", pin_l(0), "", "The PEA's logic: stop (in Automatic)", boolean=True) + rin("RpmInt", pin_l(-25), "", "The PEA's logic's speed set point (source Internal)")
        + rin("ResetAut", pin_l(-50), "", "The PEA's logic: reset (Protect, a monitored error)", boolean=True)
        + LOCK_IN((-75, -25, 25))
        + rin("Trip", pin_b(75), "", "Its motor protection: 1 no error, 0 tripped (stops it)", start="true", rot=90, boolean=True)
        + rout("FwdCtrl", pin_r(50), "", "1: run forward; to the motor", boolean=True).replace("BooleanOutput FwdCtrl ", "BooleanOutput FwdCtrl(start = false, fixed = true) ")
        + rout("RevCtrl", pin_r(30), "", "1: run in reverse; to the motor", boolean=True).replace("BooleanOutput RevCtrl ", "BooleanOutput RevCtrl(start = false, fixed = true) ")
        + rout("Rpm", pin_r(10), "", "The speed set point in force; to the motor's speed (a PumpDrive's LowSpeed, its Speed 0)").replace("RealOutput Rpm ", "RealOutput Rpm(start = 0, fixed = true) ")
        + rin("FwdSensor", pin_r(-10), "", "The motor runs forward, as the plant reports it (without FwdFbkFromCtrl)", boolean=True)
        + rin("RevSensor", pin_r(-30), "", "The motor runs in reverse, as the plant reports it (without RevFbkFromCtrl)", boolean=True)
        + rin("RpmSensor", pin_r(-50), "", "The motor's speed as measured (without RpmFbkFromCtrl)")
        + '      input Boolean FwdOp = false, RevOp = false, StopOp = false "The operator\'s forward, reverse, stop (pulses, in Operator)";\n'
        + ACT_MODE_INPUTS + SRC_IN + OSLEVEL
        + '      output Boolean SafePos = SafeRunning "Its safe position: running (1) or stopped (0)";\n'
        + '      output Boolean SafePosAct(start = false, fixed = true) "A lock (or a monitored error) holds it in its safe position";\n'
        + '      output Boolean FwdEn = Forward, RevEn = Reverse "Its directions enabled";\n'
        + setpoint_out("Rpm")
        + '      output Boolean FwdFbkCalc = FwdFbkFromCtrl, RevFbkCalc = RevFbkFromCtrl, RpmFbkCalc = RpmFbkFromCtrl "Its feedbacks worked out (1) or sensed (0)";\n'
        + '      output Boolean FwdFbk(start = false, fixed = true), RevFbk(start = false, fixed = true) "Running forward, in reverse";\n'
        + '      output Real RpmFbk(start = 0, fixed = true) "Its speed";\n'
        + LOCK_OUT
        + (MON_OUT_ACT + '      output Real RpmErr(start = 0, fixed = true) "Rpm - RpmFbk";\n'
                       + '      output Boolean RpmAHEn = HighAlarm, RpmALEn = LowAlarm "Its speed alarms enabled";\n'
                       + '      input Real RpmAHLim = HighLimit, RpmALLim = LowLimit "Its speed alarms\' limits (the POL may set them)";\n'
                       + '      output Boolean RpmAHAct(start = false, fixed = true), RpmALAct(start = false, fixed = true) "Its speed above RpmAHLim; running, below RpmALLim";\n' if mon else "")
        + ACT_MODE_OUTPUTS + SRC_OUT,
        "      when sample(0, Ts) then\n" + ACT_MODE_EQS + SRC_EQS + LOCK_EQS
        + "        SafePosAct = not Interlock or not Protect%s;\n" % err
        + """        run = if SafePosAct then (if SafePos%s then 1 else 0)
          elseif not Trip then 0
          elseif StateOffAct then pre(run)
          elseif StateOpAct and StopOp or StateAutAct and StopAut then 0
          elseif %s and %s then pre(run)
          elseif %s and (Permit or pre(run) == 1) then 1
          elseif %s and (Permit or pre(run) == -1) then -1
          else pre(run);
        FwdCtrl = run == 1;
        RevCtrl = run == -1;
        RpmRbk = if SrcIntAct then RpmInt else RpmMan;
        Rpm = min(RpmMax, max(RpmMin, RpmRbk));
        FwdFbk = if FwdFbkCalc then FwdCtrl else FwdSensor;
        RevFbk = if RevFbkCalc then RevCtrl else RevSensor;
        RpmFbk = if RpmFbkCalc then (if run <> 0 then Rpm else 0) else RpmSensor;
""" % (" and not (pre(MonStatErr) or pre(MonDynErr))" if mon else "", fwd, rev, fwd, rev)
        + (mon_eqs("run <> pre(run)", mismatch) + """        RpmErr = Rpm - RpmFbk;
        RpmAHAct = RpmAHEn and RpmFbk > RpmAHLim;
        RpmALAct = RpmALEn and run <> 0 and RpmFbk < RpmALLim;
""" if mon else "") + "      end when;\n",
        mtp_ic("MON ANA DRV" if mon else "ANA DRV", text("{{-94, 20}, {94, -20}}", None, VALUE, 'if SafePosAct then "Safe" elseif not Trip then "Trip" elseif FwdFbk or RevFbk then String(RpmFbk, significantDigits = 3) + " %" else "Stop"'),
               text("{{-94, -26}, {50, -54}}", None, VIOLET_MTP, ACT_MODE_TEXT), lamp("{{64, -30}, {90, -52}}", "SafePosAct or not Trip" + (" or MonStatErr or MonDynErr or RpmAHAct or RpmALAct" if mon else ""), bad=True), URGENT("not Protect or not Trip")),
        protected=MODE_STATE.split("\n")[0] + "\n" + SRC_STATE + '      discrete Integer run(start = 0, fixed = true) "1 forward, -1 reverse, 0 stopped";\n' + (MON_STATE_ACT if mon else ""))
# PIDCtrl (8.4.1): a PID controller in front of the plant, its parameters P, Ti, Td the POL's at run time,
# so its algorithm here, sampled: its integral part held within MV's limits (no windup), its derivative
# on PV (no kick at a step of SP), taken over from manual without a bump (the integral part follows MV).
def pid_ctrl():
    e = "(if DirectActing then PV - SP else SP - PV)"
    hold = "(if StateOpAct then min(MVMax, max(MVMin, MVMan)) else pre(MV))"
    return block("PIDCtrl",
        "A PID controller's operating and control side (PIDCtrl, VDI/VDE/NAMUR 2658-3): MV to the plant (a valve's PosInt, a positioner's Value) from PV and its set point SP. "
        "In Automatic its algorithm runs with P, Ti and Td, which the POL may change: P the gain, % of MV per unit of PV; Ti the integral time (0: none); Td the derivative time (0: none), on PV, so that a step of SP does not kick. "
        "In Operator (manual) MV is MVMan, the POL's; Offline it holds. SP is SPInt from the PEA's logic or SPMan from the POL, as its source says (Internal, Manual), within SPMin..SPMax; MV within YMin..YMax, the integral part held there (no windup), "
        "taken over from manual without a bump. Run once a cycle Ts, as a PLC task runs it",
        '      parameter Real Kp = 1 "P at the start: the gain, % of MV per unit of PV (the POL may change it)";\n'
        + '      parameter Real Tn(unit = "s") = 10 "Ti at the start: the integral time (0: no integral part)";\n'
        + '      parameter Real Tv(unit = "s") = 0 "Td at the start: the derivative time (0: no derivative part)";\n'
        + '      parameter Boolean DirectActing = false "%s";\n' % REVERSE
        + '      parameter Real YMin = 0 "The least MV (MVMin)";\n      parameter Real YMax = 100 "The greatest MV (MVMax)";\n'
        + '      parameter Types.Unit YUnit = Types.Unit.percent "MV\'s unit (MVUnit)";\n'
        + '      parameter Real YStart = 0 "MVMan at the start, and the integral part\'s";\n'
        + '      parameter Real SPMin = 0 "The least set point taken (SPIntMin, SPManMin)";\n      parameter Real SPMax = 100 "The greatest set point taken (SPIntMax, SPManMax)";\n'
        + '      parameter Real SPStart = 0 "SPMan at the start: the POL\'s set point";\n'
        + '      parameter Real ScaleMin = 0 "PV\'s and SP\'s scale\'s start (PVSclMin, SPSclMin)";\n      parameter Real ScaleMax = 100 "Their scale\'s end (PVSclMax, SPSclMax)";\n'
        + '      parameter Types.Unit Unit = Types.Unit.percent "PV\'s and SP\'s unit (PVUnit, SPUnit)";\n'
        + ACT_MODES + SRC_PAR + MTS
        + rin("PV", pin_l(40), "", "Process value") + rin("SPInt", pin_l(0), "", "The PEA's logic's set point (source Internal), in PV's unit")
        + rout("MV", pin_r(0), "", "Manipulated value, YMin..YMax; to the plant").replace("RealOutput MV ", "RealOutput MV(start = YStart, fixed = true) ")
        + '      input Real SPMan = SPStart "The POL\'s set point (Manual)";\n'
        + '      input Real MVMan = YStart "The POL\'s MV (in Operator)";\n'
        + '      input Real P = Kp, Ti = Tn, Td = Tv "Its gain, integral and derivative time (the POL may change them)";\n'
        + ACT_MODE_INPUTS + SRC_IN + OSLEVEL
        + '      output Real PVSclMin = ScaleMin, PVSclMax = ScaleMax, SPSclMin = ScaleMin, SPSclMax = ScaleMax "PV\'s and SP\'s scale";\n'
        + '      output Integer PVUnit = Internal.unitCode(Unit), SPUnit = Internal.unitCode(Unit) "Their unit\'s MTP code";\n'
        + '      output Real SPIntMin = SPMin, SPIntMax = SPMax, SPManMin = SPMin, SPManMax = SPMax "The set points\' limits";\n'
        + '      output Real SP(start = SPStart, fixed = true) "The set point in force: SPInt or SPMan, as the source says";\n'
        + '      output Real MVMin = YMin, MVMax = YMax, MVSclMin = YMin, MVSclMax = YMax "MV\'s limits and scale";\n'
        + '      output Integer MVUnit = Internal.unitCode(YUnit) "MV\'s unit\'s MTP code";\n'
        + ACT_MODE_OUTPUTS + SRC_OUT,
        "      when sample(0, Ts) then\n" + ACT_MODE_EQS + SRC_EQS
        + """        SP = if SrcIntAct then min(SPIntMax, max(SPIntMin, SPInt)) else min(SPManMax, max(SPManMin, SPMan));
        err = %s;
        // (the derivative on PV, none in its first cycle)
        der_ = if Td > 0 and not pre(first) then (if DirectActing then 1 else -1)*P*Td*(PV - pre(pvLast))/Ts else 0;
        pvLast = PV;
        first = false;
        // (automatic: the integral part on, within what leaves MV inside its limits; else it follows MV, for a
        // take-over without a bump)
        I = if StateAutAct then min(MVMax - P*err - der_, max(MVMin - P*err - der_, pre(I) + (if Ti > 0 then P*Ts/Ti*err else 0))) else %s - P*err - der_;
        MV = if StateAutAct then min(MVMax, max(MVMin, P*err + I + der_)) else %s;
""" % (e, hold, hold) + "      end when;\n",
        mtp_ic("PID CTRL", text("{{-94, 22}, {94, 2}}", None, VALUE, 'String(PV, significantDigits = 3)'), text("{{-94, -2}, {94, -22}}", None, SETPOINT, 'String(SP, significantDigits = 3)'),
               text("{{-94, -26}, {94, -54}}", None, VIOLET_MTP, 'if StateOffAct then "Off" elseif StateAutAct then "Aut" else "Man"')),
        protected=MODE_STATE.split("\n")[0] + "\n" + SRC_STATE
        + '      discrete Real err(start = 0, fixed = true) "The control error, signed as it acts";\n'
        + '      discrete Real der_(start = 0, fixed = true) "The derivative part";\n'
        + '      discrete Real I(start = YStart, fixed = true) "The integral part (without one, MV\'s bias)";\n'
        + '      discrete Real pvLast(start = 0, fixed = true) "PV the cycle before";\n'
        + '      discrete Boolean first(start = true, fixed = true) "Its first cycle";\n')
# LockView4, 8, 16 (8.5, tables 49 to 51): a lock's display and its logic, AND or OR of its inputs used,
# each inverted or not, active low as Permit, Interlock and Protect: Out to an active element's Perm,
# Intl or Prot. Their texts (In1Txt …) are strings: not yet (GALEC has none).
def lock_view(n):
    cls = "LockView%d" % n
    # (its inputs 30 apart, 8 and 16 of them 10 apart, 16 in a taller frame: placed at a size of 5 or 10 each
    # pin's middle on the diagram's grid, a line ends on it exactly)
    half, step = {4: (60, 30), 8: (60, 10), 16: (100, 10)}[n]
    ys = [step * (n - 1) / 2 - step * i for i in range(n)]
    pin = lambda y: "{{-120, %s}, {-100, %s}}" % (fmt(y - 5), fmt(y + 5))
    xor = lambda i: "(In%d and not In%dInv or In%dInv and not In%d)" % (i, i, i, i)
    ins = range(1, n + 1)
    andl = " and ".join("(not In%dEn or %s)" % (i, xor(i)) for i in ins)
    orl = " or ".join("In%dEn and %s" % (i, xor(i)) for i in ins)
    used = " or ".join("In%dEn" % i for i in ins)
    frame = "{{-100, %d}, {100, %d}}" % (half, -half)
    ic = icon(rect(frame), text("{{-90, %d}, {90, %d}}" % (half - 6, half - 34), "LOCK %d" % n, C),
              by_parameters('Text(extent = {{-60, 20}, {60, -20}}, textString = DynamicSelect("&", if Logic then "&" else "≥" + "1"), textColor = %s)' % C),
              lamp("{{64, %d}, {90, %d}}" % (-half + 30, -half + 8), "not Out", bad=True), name("{{-150, %d}, {150, %d}}" % (half + 45, half + 10)))
    return block(cls,
        "A lock's display and logic (%s, VDI/VDE/NAMUR 2658-3): Out, the AND (Logic) or OR of its inputs used (In1En …), each inverted where In1Inv …, "
        "active low as an active element's locks: to its Perm, Intl or Prot, 0 locked. None used: Out 1. OutQC the worst quality code of the inputs used (16#FF, 255: none given)" % cls,
        '      parameter Boolean And = true "Logic: AND of its inputs used (true), else OR";\n'
        + "".join('      parameter Boolean Use%d = false "In%dEn: input %d used";\n      parameter Boolean Invert%d = false "In%dInv: input %d inverted";\n' % (i, i, i, i, i, i) for i in ins)
        + "".join('      parameter String Text%d = "" "In%dTxt: input %d\'s text (in the MTP and the PLC\'s frame)" annotation(Dialog(group = "Texts"));\n' % (i, i, i) for i in ins)
        + "".join('      Interfaces.BooleanInput In%d(start = true) "Input %d (1 lets it, unless inverted)" annotation(Placement(transformation(extent = %s)));\n' % (i, i, pin(ys[i - 1])) for i in ins)
        + rout("Out", pin_r(0), "", "1: not locked; to an active element's Perm, Intl or Prot", boolean=True)
        + "".join('      input Integer In%dQC = 255 "Input %d\'s quality code (255: none)";\n' % (i, i) for i in ins)
        + '      output Boolean Logic = And "Its logic: 1 AND, 0 OR";\n'
        + "".join('      output Boolean In%dEn = Use%d, In%dInv = Invert%d "Input %d used, inverted";\n' % (i, i, i, i, i) for i in ins)
        + '      output Integer OutQC "Out\'s quality code: the worst of the inputs used";\n'
        + '      output Integer WQC = OutQC "Worst quality code";\n',
        "      Out = if not (%s) then true elseif Logic then %s else %s;\n" % (used, andl, orl)
        + "      // ponytail: the worst taken as the least byte; the series' sheet on quality codes orders them\n"
        + "      OutQC = min({%s});\n" % ", ".join("if In%dEn then In%dQC else 255" % (i, i) for i in ins),
        ic)
# Operation elements (sheet 3, 2020-09, tables 31 to 37): a value the POL gives the PEA's logic, VMan;
# VOut the one in force (within VMin..VMax), VRbk the one as written, VFbk the quantity it acts on. The
# ...Int variants take the PEA's logic's VInt instead while their source is Internal. BinMan's VState0/1
# its State0, State1 (in the MTP and the PLC's frame).
def man(kind, internal):
    typ, t = {"Ana": ("Real", "REAL"), "DInt": ("Integer", "DINT"), "Bin": ("Boolean", "BOOL")}[kind]
    cls = kind + "Man" + ("Int" if internal else "")
    conn = lambda d, n, ext, desc: ('      %s %s "%s" annotation(Placement(transformation(extent = %s)));\n'
                                    % ({"Real": "Interfaces.Real", "Integer": "Modelica.Blocks.Interfaces.Integer", "Boolean": "Interfaces.Boolean"}[typ] + d, n, desc, ext))
    lim = (lambda v: v) if kind == "Bin" else (lambda v: "min(VMax, max(VMin, %s))" % v)
    start = {"Real": "0", "Integer": "0", "Boolean": "false"}[typ]
    what = {"Ana": "An analog", "DInt": "An integer", "Bin": "A binary"}[kind]
    desc = ("%s operation element (%s, VDI/VDE/NAMUR 2658-3): Y, VOut, to the PEA's logic: %s%s. "
            "VFbk is the quantity it acts on, worked out (VOut) or measured (Fbk). Run once a cycle Ts, as a PLC task runs it"
            % (what, cls, "VInt from the PEA's logic or VMan from the POL, as its source says (Internal, Manual)" if internal else "VMan, the POL's value",
               "" if kind == "Bin" else " within VMin..VMax; VRbk the value as given"))
    pars = ('      parameter %s ManualStart = %s "VMan at the start: the POL\'s value";\n' % (typ, start) + (VSTATES if kind == "Bin" else "")
            + ("" if kind == "Bin" else (ANA_PAR if kind == "Ana" else DINT_PAR).replace('      parameter %s Start = 0 "VOut at the start";\n' % typ, ""))
            + '      parameter Boolean FbkFromOut = true "VFbk worked out, VOut; false, Fbk";\n')
    first = "min(Max, max(Min, ManualStart))" if kind != "Bin" else "ManualStart"
    return block(cls, desc,
        pars + (SRC_PAR if internal else "") + MTS
        + conn("Output", "Y = VOut", pin_r(0), "VOut, to the PEA's logic")
        + (conn("Input", "VInt", pin_l(20), "The PEA's logic's value (source Internal)") if internal else "")
        + conn("Input", "Fbk", pin_l(-20), "The quantity it acts on, as measured (without FbkFromOut)")
        + '      input %s VMan = ManualStart "The POL\'s value (Manual)";\n' % typ
        + (SRC_IN if internal else "") + OSLEVEL
        + '      output %s VOut(start = %s, fixed = true) "The value in force";\n' % (typ, first)
        + ("" if kind == "Bin" else (ANA_OUT if kind == "Ana" else DINT_OUT)
           + '      output %s VRbk(start = ManualStart, fixed = true) "The value as given: %s";\n' % (typ, "VInt or VMan, as the source says" if internal else "VMan"))
        + '      output %s VFbk(start = %s, fixed = true) "The quantity it acts on";\n' % (typ, first)
        + (SRC_OUT + '      output Integer WQC = 255 "Worst quality code: good";\n' if internal else ""),
        "      when sample(0, Ts) then\n" + (SRC_EQS if internal else "")
        + ("" if kind == "Bin" else "        VRbk = %s;\n" % ("if SrcIntAct then VInt else VMan" if internal else "VMan"))
        + "        VOut = %s;\n" % lim("VRbk" if kind != "Bin" else ("if SrcIntAct then VInt else VMan" if internal else "VMan"))
        + "        VFbk = if FbkFromOut then VOut else Fbk;\n      end when;\n",
        mtp_ic(kind.upper() + " MAN",
               text("{{-94, 20}, {94, -20}}", None, SETPOINT, 'if VOut then "1" else "0"' if kind == "Bin" else "String(VOut)"),
               # (its source: both in the design, the one in force in a run)
               *(['Text(extent = {{-94, -26}, {94, -54}}, textString = DynamicSelect("Int / Man", if SrcIntAct then "Int" else "Man"), textColor = %s)' % VIOLET_MTP] if internal else [])),
        protected=SRC_STATE if internal else "")

# ReportValue (sheet 4, 2022-10, 6.2.5): an AnaView whose value the service's ReportValueFreeze freezes,
# and its final states (Completed, Stopped, Aborted), each taking it anew as it enters. MissedValue (an
# optional role class): not there.
REPORT_VALUE = block("AnaReportValue", "A value a procedure reports at its end (ReportValue, an AnaView): V is U, for the POL to read; frozen while its service's ReportValueFreeze is set and in Completed, Stopped and Aborted, which take it anew as they come. Its Owner to the procedure's Parameters",
    VIEW_PAR + U_REAL + VALUE_SOCKET + '      output Real V "The value: U, or as it froze";\n' + VIEW_OUT + '      output Integer WQC = 255 "Worst quality code: good";\n',
    """      when {frozen, ended} then
        held = U;
      end when;
      V = if frozen then held else U;
""",
    mtp_ic("REPORT", text("{{-94, 20}, {94, -20}}", None, VALUE, "String(V)")),
    protected='      Boolean ended = Owner.State == Types.Completed or Owner.State == Types.Stopped or Owner.State == Types.Aborted "Its service in a final state";\n'
    + '      Boolean frozen = Owner.Freeze or ended "Its value frozen";\n'
    + '      discrete Real held(start = 0, fixed = true) "U as it froze";\n')
# ProcessValueIn (sheet 4, 2022-10, tables 22 to 25): a process value the POL gives a procedure (another
# PEA's, say), V, with its quality VQC; Y, V, to the logic. Ana and DInt: their unit and scale configured
# by the POL (UnitExt, SclMinExt, SclMaxExt, taken by Apply). StringProcessValueIn: a string, not yet.
def pv_in(kind):
    typ = {"Ana": "Real", "DInt": "Integer", "Bin": "Boolean"}[kind]
    cls = kind + "ProcessValueIn"
    out = {"Real": "Interfaces.RealOutput", "Integer": "Interfaces.IntegerOutput", "Boolean": "Interfaces.BooleanOutput"}[typ]
    start = "false" if kind == "Bin" else "0"
    common = ('      input %s V = Start "The value, as the POL gives it";\n' % typ
              + '      input Integer VQC = 255 "Its quality code, as the POL gives it";\n'
              + '      output Integer WQC = 255 "Worst quality code of its configuration: good";\n'
              + '      %s Y = V "V, to the procedure\'s logic" annotation(Placement(transformation(extent = %s)));\n' % (out, pin_r(0)))
    desc = ("A process value the POL gives a procedure (%s, VDI/VDE/NAMUR 2658-4): V, another PEA's value say, with its quality VQC; Y, V, to the procedure's logic. %sIts Owner to the procedure's Parameters"
            % (cls, "" if kind == "Bin" else "The POL may configure its unit and scale: UnitExt, SclMinExt, SclMaxExt, taken by Apply into UnitCur, SclMinCur, SclMaxCur. "))
    if kind == "Bin":
        return block(cls, desc, '      parameter Boolean Start = false "V at the start";\n' + VSTATES + VALUE_SOCKET + common, "",
                     mtp_ic("PV IN", text("{{-94, 20}, {94, -20}}", None, SETPOINT, 'if V then "1" else "0"')))
    return block(cls, desc,
        '      parameter %s Start = 0 "V at the start";\n' % typ
        + '      parameter %s SclMin = 0 "Its scale\'s start at the start (SclMinCur)";\n      parameter %s SclMax = 100 "Its scale\'s end at the start (SclMaxCur)";\n' % (typ, typ)
        + '      parameter Types.Unit Unit = Types.Unit.percent "Its unit at the start (UnitCur)";\n' + MTS + VALUE_SOCKET + common + OSLEVEL
        + '      input Integer UnitExt = Internal.unitCode(Unit) "The unit the POL configures (its MTP code)";\n'
        + '      input %s SclMinExt = SclMin, SclMaxExt = SclMax "The scale the POL configures";\n' % typ
        + '      input Boolean Apply = false "The POL\'s configuration taken (a pulse)";\n'
        + '      output Integer UnitCur(start = Internal.unitCode(Unit), fixed = true) "Its unit (its MTP code)";\n'
        + '      output %s SclMinCur(start = SclMin, fixed = true), SclMaxCur(start = SclMax, fixed = true) "Its scale";\n' % typ
        + '      output Boolean ApplyEn = true "It takes a configuration";\n',
        """      when sample(0, Ts) then
        UnitCur = if Apply then UnitExt else pre(UnitCur);
        SclMinCur = if Apply then SclMinExt else pre(SclMinCur);
        SclMaxCur = if Apply then SclMaxExt else pre(SclMaxCur);
      end when;
""",
        mtp_ic("PV IN", text("{{-94, 20}, {94, -20}}", None, SETPOINT, "String(V)")))

PEA_INFO_TEXTS = [("AssetId", "", "its asset's id, the operator's (the POL may set it)"), ("ComponentName", "", "its name in the plant (the POL may set it)"),
                  ("DeviceClass", "", "its class (the POL may set it)"), ("DeviceManual", "", "its manual, a URL"), ("DeviceRevision", "1.0.0", "its revision"),
                  ("HardwareRevision", "", "its hardware's revision"), ("Manufacturer", "", "its maker"), ("ManufacturerUri", "", "its maker's URI"),
                  ("Model", "", "its type's name (empty: the diagram's, its MTP's)"), ("ProductCode", "", "its type's code"), ("ProductInstanceUri", "", "its URI"),
                  ("SerialNumber", "", "its serial number"), ("SoftwareRevision", "", "its software's revision")]
PEA_INFO = block("PeaInformationLabel", "The PEA's identity (PeaInformationLabel, VDI/VDE/NAMUR 2658-1, table 31): its maker, type, revisions, serial number, as texts in the MTP and the PLC's frame (GALEC knows no strings); the operator's AssetId, ComponentName and DeviceClass, which the POL may set; DeviceHealth, the PEA's worst quality code. One in a PEA",
    "".join('      parameter String %s = "%s" "%s" annotation(Dialog(group = "Texts"));\n' % (n, v, d[0].upper() + d[1:]) for n, v, d in PEA_INFO_TEXTS)
    + '      parameter Integer Revision = 0 "RevisionCounter: its parameters\' revision";\n'
    + '      input Integer Health = 255 "Its worst quality code, as the PEA\'s logic aggregates it (255: good)";\n'
    + '      output Integer DeviceHealth = Health "The PEA\'s worst quality code";\n'
    + '      output Integer RevisionCounter = Revision "Its parameters\' revision";\n',
    "", mtp_ic("PEA INFO", text("{{-94, 20}, {94, -20}}", "", VALUE, "")))

parts["MTP"] = ('"A process equipment assembly (PEA) after VDI/VDE/NAMUR 2658 (Module Type Package): its services with their state machine, their procedures, the parameters the POL sets and the values it reads, as blocks a PLC runs (sampled every Ts, exported as C and Structured Text). Each block\'s attributes are named as the guideline\'s; fabelica writes the MTP of a diagram of them"', [
    MTP_TYPES, MTP_CONNECTORS, MTP_INTERNAL, SERVICE, PROCEDURE,
    serv_param("AnaServParam", "ANA PAR", "An analog service parameter (AnaServParam): requested by the POL (VExt), the operator (VOp) or the PEA (VInt), VReq the request of its source in force within Min..Max, taken into VOut by its Apply at once where ApplyEn allows: a procedure parameter's in any state (the POL applies it before a Start or a Restart), a configuration parameter's not in a transient state. Y: VOut, to the procedure's logic",
               "Real", rout("Y", pin_r(0), "", "VOut, to the logic").replace("RealOutput Y ", "RealOutput Y = VOut "), ANA_LIM, ANA_PAR, ANA_OUT, TAKE),
    serv_param("DIntServParam", "DINT PAR", "An integer service parameter (DIntServParam): as AnaServParam, its values whole numbers. Y: VOut, to the procedure's logic",
               "Integer", rout("Y", pin_r(0), "", "VOut, to the logic").replace("Interfaces.RealOutput Y ", "Interfaces.IntegerOutput Y = VOut "), ANA_LIM, DINT_PAR, DINT_OUT, TAKE),
    serv_param("BinServParam", "BIN PAR", "A binary service parameter (BinServParam): as AnaServParam, its value true or false (no limits). Y: VOut, to the procedure's logic",
               "Boolean", rout("Y", pin_r(0), "", "VOut, to the logic", boolean=True).replace("BooleanOutput Y ", "BooleanOutput Y = VOut "), lambda v: v,
               '      parameter Boolean Start = false "VOut at the start";\n' + VSTATES, "", TAKE),
    view("AnaView", "ANA VIEW", "An analog indicator (AnaView): V is U, for the POL to read", U_REAL, '      output Real V = U "The value";\n', VIEW_PAR, VIEW_OUT),
    view("DIntView", "DINT VIEW", "An integer indicator (DIntView): V is U, for the POL to read", U_INT, '      output Integer V = U "The value";\n', VIEW_PAR.replace("parameter Real", "parameter Integer"), VIEW_OUT.replace("output Real", "output Integer")),
    view("BinView", "BIN VIEW", "A binary indicator (BinView): V is U, for the POL to read", U_BOOL, '      output Boolean V = U "The value";\n', VSTATES, ""),
    view("AnaMon", "ANA MON", "An analog indicator with limit monitoring (AnaMon, an AnaView): V is U, for the POL to read; each limit enabled (AHEn …: alarm, warning and tolerance, high and low) monitored, V..Act while U is beyond it. The POL may set the limits (VAHLim …); a limit's start is the block's (AHLim …). On its symbol the worst limit U is beyond as an alarm: alarm 2 High, warning 3 Medium, tolerance 4 Low (ISA-18.2's priorities)", U_REAL, '      output Real V = U "The value";\n', VIEW_PAR + MON_PAR, VIEW_OUT + MON_IO, "",
         alarm("{{64, -28}, {92, -54}}", [("VAHAct or VALAct", "High"), ("VWHAct or VWLAct", "Medium"), ("VTHAct or VTLAct", "Low")], "VAHAct or VALAct or VWHAct or VWLAct or VTHAct or VTLAct")),
    view("DIntMon", "DINT MON", "An integer indicator with limit monitoring (DIntMon, a DIntView): as AnaMon, its value and limits whole numbers", U_INT, '      output Integer V = U "The value";\n',
         VIEW_PAR.replace("parameter Real", "parameter Integer") + MON_PAR.replace("parameter Real", "parameter Integer"), VIEW_OUT.replace("output Real", "output Integer") + MON_IO.replace("input Real", "input Integer"), "",
         alarm("{{64, -28}, {92, -54}}", [("VAHAct or VALAct", "High"), ("VWHAct or VWLAct", "Medium"), ("VTHAct or VTLAct", "Low")], "VAHAct or VALAct or VWHAct or VWLAct or VTHAct or VTLAct")),
    BIN_MON,
    bin_vlv(False), bin_vlv(True), bin_drv(False), bin_drv(True),
    ana_vlv(False), ana_vlv(True), ana_drv(False), ana_drv(True),
    pid_ctrl(),
    lock_view(4), lock_view(8), lock_view(16),
    man("Ana", False), man("Ana", True), man("DInt", False), man("DInt", True), man("Bin", False), man("Bin", True),
    view("AnaProcessValueOut", "PV OUT", "A process value a procedure reports (ProcessValueOut, an AnaView): V is U, for the POL to read; its Owner to the procedure's Parameters", U_REAL, '      output Real V = U "The value";\n', VIEW_PAR, VIEW_OUT, VALUE_SOCKET),
    REPORT_VALUE,
    pv_in("Ana"), pv_in("DInt"), pv_in("Bin"),
    PEA_INFO,
])

# MQTT ---------------------------------------------------------------------------------------------
# A model's messages over an MQTT broker (fabelica#40): blocks that name their topics, at any depth of
# the model (in a station's class too); the run subscribes and publishes as they say, over the broker
# the Coupling names (MQTT): the same model at another broker unchanged. The values the run sets are
# variables of their own, bound by the run as the material flow's parts' are.
MQTT_TOPIC = '      parameter String Topic = "%s" "%s";\n'
MQTT_FIELD = '      parameter String Field = "" "A field of a JSON object (a.b: b inside a); empty: the message itself";\n'
MQTT_QOS = '      parameter Integer QoS(min = 0, max = 1) = 0 "0: at most once; 1: at least once (the broker confirms it)";\n'
MQTT_RUN = '      Real MqttValue = 0 "The last message\'s value (the run sets it)";\n      Real MqttCount = 0 "How many messages came (the run sets it)";\n'
def mqtt_ic(tag, *gs): return mtp_ic(tag, text("{{-94, -24}, {94, -52}}", "%Topic"), *gs)
SUB_DESC = ("A topic's messages, %s: Y the last one's value (%s until one came), Count how many came; each one counts, two equal in a row too (when change(Count) then: a message). "
            "Topic may be a filter (+ one level, # all levels below). Field: a field of a JSON object (a.b: b inside a), a number, a Boolean or a string of a number. "
            "The run takes the messages at the start of each of its steps; its broker is the Coupling's (MQTT), off there: Y stays %s")
PUB_DESC = ("U as a message on Topic%s at the start of the run's step after the one it changed in, and once at the start: a counter published (a TriggeredAdd's) sends one message each time it counts. "
            "Field: sent as a JSON object of that field. Retain: the broker keeps the last one for those who subscribe later. A value that changes each step is sent each step (a Sampler before it sends less). Its broker is the Coupling's (MQTT)")
parts["MQTT"] = ('"Messages over an MQTT broker: Subscribe gives a topic\'s last value and how many messages came, Publish sends a value on a topic as it changes, Connection tells whether the broker is there. The broker is the Coupling\'s (MQTT), not the model\'s: the same model runs at another broker unchanged. The blocks may stand at any depth of the model (inside a station)"', [
    block("Subscribe", SUB_DESC % ("as a number", "0", "0"),
          MQTT_TOPIC % ("fabelica/in", "The topic, or a filter: + one level, # all levels below") + MQTT_FIELD + MQTT_QOS
          + rout("Y", pin_r(20), "", "The last message's value") + rout("Count", pin_r(-20), "", "How many messages came") + MQTT_RUN,
          "      Y = MqttValue;\n      Count = MqttCount;\n",
          mqtt_ic("MQTT IN", text("{{-94, 20}, {94, -20}}", None, VALUE, "String(Y)"))),
    block("SubscribeBoolean", SUB_DESC % ("as true or false (true, on, or a number above 0.5)", "false", "false"),
          MQTT_TOPIC % ("fabelica/in", "The topic, or a filter: + one level, # all levels below") + MQTT_FIELD + MQTT_QOS
          + rout("Y", pin_r(20), "", "The last message's value", boolean=True) + rout("Count", pin_r(-20), "", "How many messages came") + MQTT_RUN,
          "      Y = MqttValue > 0.5;\n      Count = MqttCount;\n",
          mqtt_ic("MQTT IN", text("{{-94, 20}, {94, -20}}", None, VALUE, 'if Y then "1" else "0"'))),
    block("Publish", PUB_DESC % " (a number, as short as it is: 3, 0.25)",
          MQTT_TOPIC % ("fabelica/out", "The topic") + MQTT_FIELD + MQTT_QOS + par("Boolean", "Retain", "false", "", "The broker keeps the last message for those who subscribe later")
          + rin("U", pin_l(0), "", "The value sent"),
          "", mqtt_ic("MQTT OUT", text("{{-94, 20}, {94, -20}}", None, VALUE, "String(U)"))),
    block("PublishBoolean", PUB_DESC % " (true or false)",
          MQTT_TOPIC % ("fabelica/out", "The topic") + MQTT_FIELD + MQTT_QOS + par("Boolean", "Retain", "false", "", "The broker keeps the last message for those who subscribe later")
          + rin("U", pin_l(0), "", "The value sent", boolean=True),
          "", mqtt_ic("MQTT OUT", text("{{-94, 20}, {94, -20}}", None, VALUE, 'if U then "1" else "0"'))),
    block("Connection", "The broker's connection: Connected while the run is connected to the Coupling's broker (MQTT); false before it is up, after it is lost (tried again each second), and with MQTT off",
          rout("Connected", pin_r(0), "", "Connected to the broker", boolean=True) + '      Real MqttConnected = 0 "1 while connected (the run sets it)";\n',
          "      Connected = MqttConnected > 0.5;\n",
          mtp_ic("MQTT", text("{{-94, 20}, {94, -20}}", None, VALUE, 'if Connected then "up" else "down"'))),
])

# Requirements ---------------------------------------------------------------------------------------
# What the model is to do, as blocks in the diagram (stage 1 of checking a model against it): each run
# watches them at its start and at each of its steps' ends and gives each its verdict, holds, violated
# (at the first time it was), not tested; fabelica's run sets ReqState, its icon shows it.
REQ_STATE = '      Real ReqState = 0 "0 not tested (yet), 1 holds (so far), 2 violated (the run sets it)";\n'
REQ_FROM = par("Real", "From", "0", "s", "Watched from this time on (a start-up left out)")
REQ_ACTIVE = rin("Active", pin_l(-30), "", "Watched while true (open: always)", start="true", boolean=True)
# (the moments a Boolean changes, recorded at their events: the run reads them at its samples, so a
# pulse shorter than its Interval is judged at its very time)
REQ_FALSE_AT = '      discrete Real ReqFalseAt(start = -1e10, fixed = true) "When Condition last turned false while Active (the run reads it)";\n'
REQ_FALSE_AT_PLAIN = '      discrete Real ReqFalseAt(start = -1e10, fixed = true) "When Condition last turned false (the run reads it)";\n'
REQ_TESTED_AT = '      discrete Real ReqTestedAt(start = -1e10, fixed = true) "When Condition last held as it became Active from From on (the run reads it)";\n'
REQ_TRIGGER_AT = '      discrete Real ReqTriggerAt(start = -1e10, fixed = true) "When Trigger last rose (the run reads it)";\n'
REQ_RESPONSE_AT = '      discrete Real ReqResponseAt(start = -1e10, fixed = true) "When Response was first on since Trigger last rose, or since the start (the run reads it)";\n'
REQ_TRIGGER_EQ = "      when Trigger then\n        ReqTriggerAt = time;\n      end when;\n"
# (a Within's: the earliest Trigger not answered yet, a rise while one waits counting from the earlier one,
# two rises within one Interval too)
REQ_WITHIN_TRIGGER_AT = '      discrete Real ReqTriggerAt(start = -1e10, fixed = true) "When Trigger first rose since its Response last answered it, or the start with it on (the run reads it)";\n'
REQ_LATE_AT = '      discrete Real ReqLateAt(start = -1e10, fixed = true) "When the Time of a Trigger not answered ran out (the run reads it)";\n'
REQ_ANSWERED_AT = '      discrete Real ReqAnsweredAt(start = -1e10, fixed = true) "When a Response last answered a Trigger (the run reads it)";\n'
# (its block judges each deadline itself, at its very time: the run reads when one ran out, however many
# Triggers and Responses come within one Interval; a Response at the deadline's very instant in time, as
# the proof has it: not Response, its value at that instant, which rumoca has where it takes the two as one
# event before it records the Response)
REQ_WITHIN_EQ = (
    "      when {initial() and Trigger, edge(Trigger)} then\n"
    "        ReqTriggerAt = if initial() or pre(ReqResponseAt) >= pre(ReqTriggerAt) then time else pre(ReqTriggerAt);\n      end when;\n"
    "      when {initial() and Response, edge(Trigger), edge(Response)} then\n"
    "        ReqResponseAt = if Response and (initial() or pre(ReqResponseAt) < max(ReqTriggerAt, -1e9)) then time else pre(ReqResponseAt);\n"
    "        ReqAnsweredAt = if Response and (initial() or pre(ReqResponseAt) < max(ReqTriggerAt, -1e9)) and ReqTriggerAt > -1e9 then time else pre(ReqAnsweredAt);\n      end when;\n"
    "      when time >= ReqTriggerAt + Time and ReqResponseAt < ReqTriggerAt and not Response then\n        ReqLateAt = time;\n      end when;\n")
REQ_TRIGGER = rin("Trigger", pin_l(40), "", "Each time it turns true the requirement starts again (open: true from the start)", start="true", boolean=True)
REQ_HOW = (" Watched in each run at its start and at each of its steps' ends; a Boolean's change at its very time (a pulse shorter than the Interval too), a value's (U) at those samples. Its verdict: holds, violated (at the first time), not tested (%s);"
           " in the run's log, in Problems where violated, on its icon as the run goes (grey not tested, green holds, orange violated), in --mo-run's requirements (--verify: exit code 1 where one is violated)."
           " What it requires in words: its description in the diagram (Always noOverflow \\\"The tank never overflows\\\")")
def req_ic(tag, what, bad="violated"):
    fill = "DynamicSelect(%s, if ReqState > 1.5 then %s elseif ReqState > 0.5 then %s else %s)" % (W, ABNORMAL, isa("good_green"), isa("non_operating"))
    middle = [text("{{-94, 20}, {94, -12}}", what, C)] if what else []
    return icon('Rectangle(extent = {{-100, 60}, {100, -60}}, lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)' % (C, fill),
                text("{{-90, 54}, {90, 26}}", tag, C), *middle,
                text("{{-94, -22}, {94, -52}}", None, C, 'if ReqState > 1.5 then "%s" elseif ReqState > 0.5 then "holds" else "not tested"' % bad),
                name("{{-150, 105}, {150, 70}}"))
parts["Requirements"] = ('"What the model is to do, as blocks: a condition that always holds, a value in its range, a response within a time, a value settled near its reference. Each run watches them and gives each its verdict (holds, violated at a time, not tested): in its log, in Problems, on their icons, and on the command line (--mo-run --verify) for a check in CI or a grader; a proof (the Requirements tab, --mo-prove) proves them for every run asked. Two more say what a proof may use: an invariant, a lemma proven with them, and an assumption, what the plant\'s surroundings promise"', [
    block("Always", "A requirement: Condition holds while Active, from From on." + REQ_HOW % "never Active from From on",
          REQ_FROM + rin("Condition", pin_l(30), "", "What must hold", boolean=True) + REQ_ACTIVE + REQ_STATE + REQ_FALSE_AT + REQ_TESTED_AT,
          # (also at From where Condition is false then: a fall before it that lasts into it)
          "      when {Active and not Condition, time >= From and Active and not Condition} then\n        ReqFalseAt = time;\n      end when;\n"
          # (and where it held while Active from From on: an Active period between two samples tested it)
          "      when time >= From and Active and Condition then\n        ReqTestedAt = time;\n      end when;\n", req_ic("ALWAYS", "")),
    block("InRange", "A requirement: U between Min and Max while Active, from From on (a level never above its overflow, a temperature in its band)." + REQ_HOW % "never Active from From on",
          REQ_FROM + par("Real", "Min", "-Modelica.Constants.inf", "", "U not below it") + par("Real", "Max", "Modelica.Constants.inf", "", "U not above it")
          + rin("U", pin_l(30), "", "The value watched") + REQ_ACTIVE + REQ_STATE,
          "", req_ic("IN RANGE", "")),
    block("Within", "A requirement: after each Trigger (as it turns true), Response true within Time (a valve open within 5 s of its command, an alarm within 2 s of a high level). Violated at the deadline of the first Trigger not answered in time; a Trigger while one waits counts from the earlier one." + REQ_HOW % "no Trigger answered",
          par("Real", "Time", "1", "s", "The time a Trigger is to be answered in") + REQ_TRIGGER + rin("Response", pin_l(-30), "", "Its answer", boolean=True) + REQ_STATE + REQ_WITHIN_TRIGGER_AT + REQ_RESPONSE_AT + REQ_LATE_AT + REQ_ANSWERED_AT,
          REQ_WITHIN_EQ, req_ic("WITHIN", "%Time s")),
    block("Settles", "A requirement: from Time after each Trigger (as it turns true) until the next, U within Tolerance of Reference: a set point reached and held (a level within 0.05 m of its set point 120 s after the start)." + REQ_HOW % "no Trigger its Time before the run's end",
          par("Real", "Time", "10", "s", "The time U has to settle after a Trigger") + par("Real", "Tolerance", "0.01", "", "How far U may be from Reference, settled, above 0")
          + REQ_TRIGGER + rin("Reference", pin_l(0), "", "Where it is to settle (a set point)") + rin("U", pin_l(-40), "", "The value watched") + REQ_STATE + REQ_TRIGGER_AT,
          REQ_TRIGGER_EQ, req_ic("SETTLES", "%Time s")),
    # (what a proof may use rather than what the model is to do: a lemma, a promise of its surroundings)
    block("Invariant", "An invariant: Condition holds in every state the model can reach, stated to help prove its requirements (a bound the plant keeps, a relation of the PLC's states). Watched in each run at its start and its steps' ends, a fall of Condition between two at its very time: holds or violated, in the run's log and in Problems where violated, --verify failing on it as on a requirement. Proven with the requirements; each requirement's proof by induction may use it (those a proof needed name it)",
          rin("Condition", pin_l(0), "", "What holds in every state", boolean=True) + REQ_STATE + REQ_FALSE_AT_PLAIN,
          "      when not Condition then\n        ReqFalseAt = time;\n      end when;\n", req_ic("INVARIANT", "")),
    block("Assumption", "An assumption: Condition holds in every run the requirements are claimed for, what the plant's surroundings promise (two buttons never pressed at once, a reset only with the bore empty). A proof follows only the runs where it holds. Judged at the run's start and its steps' ends, as a proof judges it: holds, or not met (no violation: the run outside the claim from that sample on, a requirement not violated before it not tested; in the run's log, not in Problems; --verify fails on it, the run being no check of the requirements). Its Condition must read a variable of the model's: one a constant, or an assumption declared with others, is refused by a proof",
          rin("Condition", pin_l(0), "", "What the surroundings keep to", boolean=True) + REQ_STATE,
          "", req_ic("ASSUMPTION", "", bad="not met")),
    block("LyapunovFunction", "A Lyapunov function: V, an expression of the model's values, stays at most Level in every state the model can reach, an invariant (V <= Level) stated to help prove its requirements where a loop is not linear (a tank's outflow by the square root of its level). V about the rest the inputs set, a quadratic form of the states' distances from it, is the usual one: its level set then holds the loop as it moves. Watched in each run as an Invariant is. A proof by induction checks it by boxes: V at the start at most Level for every value of the inputs, and every box of a search box the runs span, widened by their span each side and grown where a step leaves it, lies above Level throughout, or V after the step lies within Level (or falls) and the step stays in the search box; then it is proven, and V at most Level and the bounds of the boxes not above Level are facts of every step",
          rin("V", pin_l(0), "", "The function: an expression of the model's values (states, inputs, the set point a rest depends on)") + par("Real", "Level", "1", "", "Its level: V at most this in every state")
          + '      Boolean Condition = V <= Level "V at most its Level: what the run watches, as an Invariant\'s";\n' + REQ_STATE + REQ_FALSE_AT_PLAIN,
          "      when not Condition then\n        ReqFalseAt = time;\n      end when;\n", req_ic("LYAPUNOV", "V <= Level")),
    # (a requirement's Condition said as it is meant: logic as pure functions, standard Modelica; the proof
    # reads them as the and, or and not they are)
    """    function implies "Whether a implies b: b wherever a holds (not a or b). A Condition as it is meant: implies(tunnel.Vehicles > 90, fans.Fan1 and fans.Fan2)"
      input Boolean a "The premise";
      input Boolean b "What holds wherever the premise does";
      output Boolean y "Whether b holds where a does";
    algorithm
      y := not a or b;
      annotation(Inline = true);
    end implies;
""",
    """    function iff "Whether a and b agree: both hold or neither"
      input Boolean a;
      input Boolean b;
      output Boolean y "Whether both hold or neither";
    algorithm
      y := a and b or not a and not b;
      annotation(Inline = true);
    end iff;
""",
    """    function xor "Whether exactly one of a and b holds"
      input Boolean a;
      input Boolean b;
      output Boolean y "Whether exactly one holds";
    algorithm
      y := a and not b or not a and b;
      annotation(Inline = true);
    end xor;
""",
])

# Instrumentation ----------------------------------------------------------------------------------
# The measurement as the PLC sees it, between a measured value and a controller: a sensor's lag, a
# 4-20 mA transmitter with NE 43's signals, noise, an ADC's steps. The noise draws by the MSL's
# random generator and distribution (rumoca: the MSL's noise blocks and their GlobalSeed do not
# initialize, the seeds' external C functions do not run), its lag worked out between the draws.
RND = "Modelica.Math.Random.Generators.Xorshift128plus"
def curve(f, n=13, x0=-60, w=130, y0=-40, h=68): return [(x0 + w * k / (n - 1), y0 + h * f(w * k / (n - 1))) for k in range(n)]
def lag_line(f, order): return vis(line(curve(f), thick="0.5"), "visible = DynamicSelect(%s, Order == LagOrder.%s)" % ("true" if order == "First" else "false", order))
NOISE = [0, 14, -6, 22, -18, 4, -24, 10, 20, -4, -22, 16, -10, 24, -14, 2, -20, 12, 0]
BAR = "-85 + 130*min(max(Current, 0), 22)/22"
parts["Instrumentation"] = ('"The measurement as the PLC sees it: a sensor\'s lag, a 4-20 mA transmitter with NE 43\'s fault signals, noise, an ADC\'s steps; signal blocks between a measured value and a controller"', [
    'type LagOrder = enumeration(First "One lag, T1", Second "Two lags in series, T1 and T2 (a sensor in a thermowell)") "A sensor\'s order";\n',
    'type ValueOnFault = enumeration(Hold "Its last good value", Low "RangeLow", High "RangeHigh") "What a transmitter\'s Y is while its current is faulty";\n',
    'type LinkLevel = enumeration(Function "L0, the function: the value as it is", Signal "L1, the signal: 4-20 mA, held within NE 43\'s 3.8 and 20.5 mA, a wire break and a short", Loop "L2, the current loop: the card\'s voltage against the cable\'s and the positioner\'s resistance") "How deep a signal link is simulated (fabelica#43)";\n',
    block("SensorLag", "Sensor lag: Y follows U through one lag of T1 (Order First) or through two in series, T1 and T2 (Second: a sensor in a thermowell, the well's lag and the sensor's own); a step of U is 63 % through after T1 (First). At rest at the start: Y starts at U",
          par("LagOrder", "Order", "LagOrder.First", "", "First: one lag, T1; Second: two in series, T1 and T2 (set before a run)") + par("Real", "T1", "10.0", "s", "Time constant of the first lag (in a thermowell, the well's), above 0")
          + par("Real", "T2", "2.0", "s", "Time constant of the second lag (the sensor's own), above 0; with Order Second") + U_IN + rout("Y", pin_r(0), "", "The input, lagged"),
          '''      assert(T1 > 0 and (Order == LagOrder.First or T2 > 0), "SensorLag: its time constants must be above 0");
      // (the lags carry U's change since the start, from 0: rumoca: a lag started at rest by
      // der(y) = 0 behind a plant's state takes that state's start value away)
      when initial() then
        u0 = U;
      end when;
      lag1.u = U - u0;
      lag2.u = lag1.y;
      Y = u0 + (if Order == LagOrder.Second then lag2.y else lag1.y);
''',
          block_ic(*axes(-80, -40, 80, 48), line([(-80, -40), (-60, -40), (-60, 28), (70, 28)], color=GREY),
                   lag_line(lambda t: 1 - math.exp(-t / 22), "First"), lag_line(lambda t: 1 - (1 + t / 13) * math.exp(-t / 13), "Second"),
                   by_parameters(live("{{-30, 0}, {70, -26}}", 'if Order == LagOrder.Second then String(T1, significantDigits = 3) + " + " + String(T2, significantDigits = 3) + " s" else String(T1, significantDigits = 3) + " s"'))),
          protected='''      discrete Real u0(start = 0) "U at the start";
      Modelica.Blocks.Continuous.FirstOrder lag1(k = 1, T = max(T1, 1e-6), initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0);
      Modelica.Blocks.Continuous.FirstOrder lag2(k = 1, T = if Order == LagOrder.Second then max(T2, 1e-6) else 1, initType = Modelica.Blocks.Types.Init.InitialOutput, y_start = 0) "(with Order First: any, not a stiff one)";
'''),
    block("Transmitter", "Transmitter: the measured value U as a 4-20 mA signal, and back as the PLC reads it. Current: 4 mA at RangeLow, 20 mA at RangeHigh, held within 3.8 and 20.5 mA beyond the range (NE 43's measuring signal); 0 mA while WireBreak, 22 mA while ShortCircuit. Y: the value the PLC works out from the current, within RangeLow and RangeHigh. Fault below 3.6 mA or above 21 mA (NE 43's failure signals); while it lasts Y is its last good value (a fault from the start: RangeLow, none was read), RangeLow or RangeHigh (FaultValue)",
          par("Real", "RangeLow", "0.0", "", "U at 4 mA, in its unit") + par("Real", "RangeHigh", "100.0", "", "U at 20 mA, in its unit, above RangeLow")
          + par("ValueOnFault", "FaultValue", "ValueOnFault.Hold", "", "Y during a fault: Hold, its last good value (a fault from the start: RangeLow, none was read); Low, RangeLow; High, RangeHigh (set before a run)")
          + rin("U", pin_l(0), "", "The measured value, in its unit") + rin("WireBreak", pin_b(-40), "", "1: the loop's wire broken, no current", start="false", rot=90, boolean=True)
          + rin("ShortCircuit", pin_b(40), "", "1: the loop shorted, 22 mA", start="false", rot=90, boolean=True)
          + rout("Current", pin_r(40), "mA", "The loop's current in mA") + rout("Y", pin_r(0), "", "What the PLC reads, in the unit of U, within RangeLow and RangeHigh")
          + rout("Fault", pin_r(-40), "", "1 while the current is below 3.6 mA or above 21 mA (NE 43)", boolean=True),
          '''      assert(RangeHigh > RangeLow, "Transmitter: its RangeHigh must be above its RangeLow");
      Current = if WireBreak then 0 elseif ShortCircuit then 22 else min(max(4 + 16*(U - RangeLow)/(RangeHigh - RangeLow), 3.8), 20.5);
      // (the sound current stays within 3.8 and 20.5 mA: below 3.6 or above 21 mA by these alone)
      Fault = WireBreak or ShortCircuit;
      // (the last good value: what the PLC read before the fault came, U just before it and within
      // the range (U may change at the fault's own instant: that value was never read); with a
      // fault from the start none was read: RangeLow)
      when {initial(), Fault} then
        held = if initial() then RangeLow else min(max(pre(U), RangeLow), RangeHigh);
      end when;
      Y = if not Fault then min(max(RangeLow + (Current - 4)/16*(RangeHigh - RangeLow), RangeLow), RangeHigh) elseif FaultValue == ValueOnFault.Low then RangeLow elseif FaultValue == ValueOnFault.High then RangeHigh else held;
''',
          block_ic(text("{{-90, 56}, {90, 30}}", "4-20 mA"), live("{{-90, 22}, {56, -6}}", 'String(Current, format = ".1f") + " mA"'),
                   rect("{{-85, -30}, {45, -48}}"), 'Rectangle(extent = DynamicSelect({{-85, -30}, {-14, -48}}, {{-85, -30}, {%s, -48}}), lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)' % (BAR, VALUE, VALUE),
                   line([(-61.4, -26), (-61.4, -52)]), line([(33.2, -26), (33.2, -52)]), lamp("{{62, -30}, {88, -50}}", "Fault", bad=True), text("{{62, -30}, {88, -50}}", "!")),
          protected='      discrete Real held(start = 0) "Its last good value";\n'),
    block("OutputLoop", "Analog output 4-20 mA, from the PLC's output card to an actuator's positioner, simulated as deep as its Level says (fabelica#43). Function: Y is U. Signal: U as a current, 4 mA at RangeLow, 20 mA at RangeHigh, held within 3.8 and 20.5 mA (NE 43); a wire break or a short at the positioner leaves it no current (0 mA), and it goes to its rest, Y at RangeLow. Loop: besides, the card drives at most CardVoltage: the loop's resistance, the cable's two cores (CableLength, CrossSection, copper) and the positioner's Burden, caps the current at CardVoltage over it; Limited while the current asked for is more. Y: what the positioner works out from its current, within RangeLow and RangeHigh. Fault below 3.6 mA or above 21 mA (NE 43)",
          par("LinkLevel", "Level", "LinkLevel.Signal", "", "Function, Signal or Loop: how deep the link is simulated (set before a run)")
          + par("Real", "RangeLow", "0.0", "", "U at 4 mA, in its unit (a valve's position: 0 %)") + par("Real", "RangeHigh", "100.0", "", "U at 20 mA, in its unit, above RangeLow")
          + par("Real", "CardVoltage", "21.0", "V", "Loop: the highest voltage the output channel drives (its compliance)")
          + par("Real", "Burden", "500.0", "Ohm", "Loop: the positioner's input resistance (500 Ohm: 10 V at 20 mA)")
          + par("Real", "CableLength", "100.0", "m", "Loop: the cable's length, its two cores in the loop")
          + par("Real", "CrossSection", "0.75", "mm2", "Loop: a core's cross-section (copper, 0.0175 Ohm mm2/m)")
          + rin("U", pin_l(0), "", "The controller's value, in its unit") + rin("WireBreak", pin_b(-40), "", "1: the loop's wire broken, no current", start="false", rot=90, boolean=True)
          + rin("ShortCircuit", pin_b(40), "", "1: the positioner shorted, no current through it", start="false", rot=90, boolean=True)
          + rout("Current", pin_r(40), "mA", "The current through the positioner, in mA") + rout("Y", pin_r(0), "", "What the positioner works out, in the unit of U, within RangeLow and RangeHigh")
          + rout("Fault", pin_r(-40), "", "1 while the current is below 3.6 mA or above 21 mA (NE 43)", boolean=True)
          + '      output Boolean Limited "Loop: the loop cannot carry the current asked for, the card\'s voltage too low for its resistance";\n'
          + '      output Real LoopResistance(unit = "Ohm") = 2*CableLength*0.0175/max(CrossSection, 1e-6) + Burden "The loop\'s resistance: the cable\'s two cores and the positioner";\n',
          '''      assert(RangeHigh > RangeLow, "OutputLoop: its RangeHigh must be above its RangeLow");
      Asked = min(max(4 + 16*(U - RangeLow)/(RangeHigh - RangeLow), 3.8), 20.5);
      Limited = Level == LinkLevel.Loop and Asked > 1000*CardVoltage/LoopResistance;
      Current = if Level == LinkLevel.Function then 4 + 16*(U - RangeLow)/(RangeHigh - RangeLow) elseif WireBreak or ShortCircuit then 0 elseif Level == LinkLevel.Loop then min(Asked, 1000*CardVoltage/LoopResistance) else Asked;
      Fault = Level <> LinkLevel.Function and (Current < 3.6 or Current > 21);
      Y = if Level == LinkLevel.Function then U elseif Fault then RangeLow else min(max(RangeLow + (Current - 4)/16*(RangeHigh - RangeLow), RangeLow), RangeHigh);
''',
          block_ic(text("{{-90, 56}, {90, 30}}", "AO 4-20 mA"), live("{{-90, 22}, {56, -6}}", 'if Level == LinkLevel.Function then "L0" else String(Current, format = ".1f") + " mA"'),
                   text("{{-90, -26}, {50, -50}}", None, C, 'if Level == LinkLevel.Function then "function" elseif Level == LinkLevel.Signal then "signal" else "loop"'),
                   lamp("{{62, -30}, {88, -50}}", "Fault or Limited", bad=True), text("{{62, -30}, {88, -50}}", "!")),
          protected='      Real Asked(unit = "mA") "The current the card is asked for: U scaled, held within 3.8 and 20.5 mA";\n'),
    block("Noise", "Noise: U plus random noise of standard deviation Sigma and correlation time Tc, band-limited: white noise through a lag of Tc, its band up to 1/(2 pi Tc). Its mean 0; it starts at 0 (Y at U) and has its full Sigma after a few Tc. The same Seed, the same noise in every run; another Seed, another noise: give each Noise its own. A new random number every Ts, an event each",
          par("Real", "Sigma", "1.0", "", "Standard deviation of the noise, in the unit of U") + par("Real", "Tc", "1.0", "s", "Correlation time: the lag the white noise passes, above 0 (its band up to 1/(2 pi Tc) Hz)")
          + par("Integer", "Seed", "1", "", "Seed of the random numbers: the same, the same noise")
          + par("Real", "Ts", "Tc", "s", "A new random number every Ts, an event each, above 0: any Ts gives Sigma; one well below Tc gives a smoother noise for more events")
          + U_IN + rout("Y", pin_r(0), "", "The input and the noise"),
          '''      assert(Tc > 0 and Ts > 0, "Noise: its Tc and its Ts must be above 0");
      // (a random number every Ts, by the MSL's xorshift128+, made normal by the MSL's quantile;
      // the lag's output worked out exactly from the last draw on)
      when sample(0, Ts) then
        (r, state) = %s.random(pre(state));
        x = pre(x)*exp(-(time - pre(drawn))/Tc) + pre(w)*(1 - exp(-(time - pre(drawn))/Tc));
        w = White*Modelica.Math.Distributions.Normal.quantile(r, 0, 1);
        drawn = time;
      end when;
      Y = U + x*exp(-(time - drawn)/Tc) + w*(1 - exp(-(time - drawn)/Tc));
''' % RND,
          block_ic(line([(-85, -12), (85, -12)], color=GREY), line([(-85 + 170 * k / (len(NOISE) - 1), -12 + y) for k, y in enumerate(NOISE)], thick="0.5"),
                   by_parameters(live("{{-90, 56}, {90, 30}}", '"σ " + String(Sigma, significantDigits = 3) + ", " + String(Tc, significantDigits = 3) + " s"'))),
          protected='''      parameter Real White = Sigma/sqrt(1 - Tc/Ts*(1 - exp(-Ts/Tc))) "The white noise's deviation that gives Sigma behind the lag (over a period Ts on the average: (1 - Tc/Ts*(1 - exp(-Ts/Tc))) times its square)";
      parameter Integer state0[%s.nState] = %s.initialState(Seed, 0) "The generator's state at the start, from the seed";
      Integer state[%s.nState](start = state0, each fixed = true) "The generator's state";
      discrete Real r(start = 0.5, fixed = true) "The random number drawn, uniform in (0, 1]";
      discrete Real w(start = 0, fixed = true) "The white noise drawn, held";
      discrete Real x(start = 0, fixed = true) "The lag's output at the last draw";
      discrete Real drawn(unit = "s", start = 0, fixed = true) "When the last random number was drawn";
''' % (RND, RND, RND)),
    block("Quantizer", "Quantizer: an analog input's resolution and its cycle. Every SamplePeriod U is read, within RangeLow and RangeHigh in steps of (RangeHigh - RangeLow)/(2^Bits - 1) (the codes 0 to 2^Bits - 1, the range's ends among them): Y the nearest step, beyond the range its end, held until the next reading",
          par("Real", "RangeLow", "0.0", "", "U at the code 0, in its unit") + par("Real", "RangeHigh", "100.0", "", "U at the highest code, in its unit, above RangeLow")
          + par("Integer", "Bits", "12", "", "Resolution in bits, 1 to 30") + par("Real", "SamplePeriod", "0.1", "s", "How often U is read (the PLC's cycle), above 0: an event each")
          + U_IN + rout("Y", pin_r(0), "", "The input in steps, as last read"),
          '''      assert(RangeHigh > RangeLow and Bits >= 1 and Bits <= 30 and SamplePeriod > 0, "Quantizer: its RangeHigh must be above its RangeLow, its Bits 1 to 30, its SamplePeriod above 0");
      // (read in a cycle, as a PLC does: read at every crossing of a step, a loop around it
      // would switch back and forth without end)
      when sample(0, SamplePeriod) then
        Y = RangeLow + Step*floor((min(max(U, RangeLow), RangeHigh) - RangeLow)/Step + 0.5);
      end when;
''',
          block_ic(*axes(-80, -45, 80, 52), line([(-70, -40), (70, 40)], color=GREY),
                   line([(-70, -40)] + [p for k in range(7) for p in ((-60 + 20 * k, -40 + 80 * k / 7), (-60 + 20 * k, -40 + 80 * (k + 1) / 7))] + [(70, 40)], thick="0.5"),
                   by_parameters(live("{{-74, 56}, {20, 30}}", 'String(Bits) + " bit"'))),
          protected='      parameter Real Step = (RangeHigh - RangeLow)/(2^Bits - 1) "One step: the least significant bit, in the unit of U";\n'),
])


# ---- more parts: a compressor, a turbine; a heating jacket, an agitator;
# a burner; a separator
parts["Pumps"] = ('"Pumps, compressors and turbines; their drives: Automation.Drives"', parts["Pumps"][1] + [
'''    model Compressor "Compressor: pressure rise quadratic in the volume flow at normal conditions, through ShutoffPressure and NominalPressure at NominalVolumeFlow, scaled by the speed squared; the gas compressed polytropic (PolytropicExponent); against the flow a check valve (Kv0)"
''' + GAS + par("Real", "ShutoffPressure", "5.0", "bar", "Pressure rise at zero flow (the shut-off head), the whole of it: larger than NominalPressure, or the pressure rise would grow with the flow") + par("Real", "NominalPressure", "4.0", "bar", "Pressure rise at NominalVolumeFlow") + par("Real", "NominalVolumeFlow", "1.0", "m3/s", "Volume flow at the nominal point, at normal conditions (0 degC, 1.01325 bar)") + par("Real", "Kv0", "0.001", "m3/h", "Flow coefficient against the flow (a check valve)") + par("Real", "PolytropicExponent", "1.4", "", "Polytropic exponent of its compression") + rin("Speed", "{{-10, 90}, {10, 110}}", "%", "Speed 0..100 % (from its drive's Y, above it)", start="0", rot=-90) + port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True) + rout("P", "{{-10, -110}, {10, -90}}", "kW", "Shaft power in kW: its mass flow times the enthalpy it adds", rot=-90) + '''      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      Real dP(unit = "bar") = (B.p - A.p)/1e5 "Pressure rise";
      Real T_out(unit = "degC") = compression.T_out - 273.15 "Temperature at its outlet";
    protected
      // (an ideal gas's, from its inlet's, A's: rumoca works out no medium's function of constants; not
      // compression's state_a, which is protected there)
      Medium.ThermodynamicState inlet = Medium.setState_phX(A.p, inStream(A.h_outflow), inStream(A.Xi_outflow)) "Its inlet's state";
      Real d_N = Medium.density(inlet)*101325/max(A.p, 1)*Medium.temperature(inlet)/273.15 "Its gas's density at normal conditions (0 degC, 1.01325 bar)";
      Internal.CompressorCurve compression(redeclare package Medium = Medium, n = Fabelica.Internal.lim(Speed/100, 0, 1), dp0 = ShutoffPressure*1e5, k = (ShutoffPressure - NominalPressure)*1e5/(NominalVolumeFlow*d_N)^2, k0 = 100/d_N*(3600/max(Kv0, 1e-9))^2, kappa = PolytropicExponent);
    equation
      assert(ShutoffPressure > NominalPressure, "ShutoffPressure, the pressure rise at zero flow, must be larger than NominalPressure: else the compressor's pressure rise grows with its flow, and against a head it has no steady flow");
      connect(A, compression.port_a);
      connect(compression.port_b, B);
      P = max(0, m_flow)*(B.h_outflow - inStream(A.h_outflow))/1000;
      %s;
    end Compressor;
''' % icon(ell("{{-80, 80}, {80, -80}}", fill=state("abs(Speed) > 1")), line([(-43.8, 67.9), (68.9, 39.4)]), line([(-43.8, -67.9), (68.9, -39.4)]), line([(-100, 0), (-80, 0)]), line([(80, 0), (100, 0)]),
           text("{{15, -82}, {150, -112}}", None, VALUE, 'String(Speed, format = ".0f") + " %"'), name("{{-150, -82}, {-15, -112}}")),
'''    model Turbine "Turbine: a gas expanded from In to Out, polytropic; its flow coefficient and polytropic exponent from its operating point (OP_...); its power P in kW, times its Efficiency; against the flow a check valve (Kv0)"
''' + GAS + par("Real", "DesignGasFlow", "5000", "kg/h", "Gas flow at the operating point") + par("Real", "DesignPower", "200", "kW", "Power at the operating point") + par("Real", "DesignInletPressure", "15", "bar", "Pressure at its inlet at the operating point") + par("Real", "DesignOutletPressure", "5", "bar", "Pressure at its outlet at the operating point") + par("Real", "DesignInletTemperature", "400", "degC", "Temperature at its inlet at the operating point")
+ par("Real", "Efficiency", "100", "%", "Efficiency") + par("Real", "Kv0", "0.000001", "m3/h", "Flow coefficient against the flow (a check valve)")
+ '''      Modelica.Fluid.Interfaces.FluidPort_a In(redeclare package Medium = Medium) "Inlet" annotation(Placement(transformation(extent = {{-60, 90}, {-40, 110}})));
      Modelica.Fluid.Interfaces.FluidPort_b Out(redeclare package Medium = Medium) "Outlet" annotation(Placement(transformation(extent = {{40, -110}, {60, -90}})));
''' + rout("P", "{{100, -10}, {120, 10}}", "kW", "Power in kW (its shaft)") + '''      Real m_flow(unit = "kg/s") = In.m_flow "Mass flow from In to Out";
      Real dP(unit = "bar") = (In.p - Out.p)/1e5 "Pressure difference over it";
      Real T_out(unit = "degC") = expansion.T_out - 273.15 "Temperature at its outlet";
    protected
      Internal.TurbineCurve expansion(redeclare package Medium = Medium, m_op = DesignGasFlow, P_op = DesignPower, p_in_op = DesignInletPressure, p_out_op = DesignOutletPressure, T_in_op = DesignInletTemperature, eta = Efficiency, kv0 = Kv0) "(its parameters named otherwise: rumoca reads DesignGasFlow = DesignGasFlow as the expansion's own)";
    equation
      connect(In, expansion.port_a);
      connect(expansion.port_b, Out);
      P = expansion.P;
      %s;
    end Turbine;
''' % icon(poly([(-50, 25), (50, 75), (50, -75), (-50, -25), (-50, 25)], fill=state("P > 0.1")), line([(-50, 100), (-50, 25)]), line([(50, -75), (50, -100)]), line([(50, 0), (100, 0)], thick="0.5"),
           text("{{-100, -85}, {40, -113}}", None, VALUE, 'String(P, format = ".0f") + " kW"'), name("{{-150, 145}, {150, 110}}")),
'''    model Shaft "Shaft of a machine set: what drives it (a turbine's P at Drive), what it drives (a compressor's P at Driven, a generator's Load) and its inertia set its speed, Inertia*w*dw/dt = Drive - Driven - Load (braked to a stop, it stays at rest); Speed in % of NominalSpeed to a compressor's or a pump's Speed"
''' + par("Real", "Inertia", "10", "kg.m2", "Moment of inertia of all on the shaft (rotors, coupling, generator)") + par("Real", "NominalSpeed", "3000", "1/min", "Speed at 100 %") + par("Real", "SpeedStart", "100", "%", "Speed at the start")
+ rin("Drive", "{{-120, 30}, {-100, 50}}", "kW", "Power driving it in kW (a turbine's P)", start="0")
+ rin("Driven", "{{-120, -50}, {-100, -30}}", "kW", "Power a machine on it takes in kW (a compressor's P)", start="0")
+ rin("Load", "{{-10, -120}, {10, -100}}", "kW", "Power taken off in kW (a generator's load): a signal, or, open, its value in the properties", start="0", rot=90)
+ rout("Speed", "{{100, -10}, {120, 10}}", "%", "Speed in % of NominalSpeed")
+ '''      Real n(unit = "1/min") = w*30/Modelica.Constants.pi "Speed";
      Real Surplus(unit = "kW") = Drive - Driven - Load "Power left to speed it up (negative: it slows down)";
    protected
      parameter Real w_nom = NominalSpeed*Modelica.Constants.pi/30 "Speed at 100 %% in rad/s";
      Real w(start = SpeedStart/100*w_nom, fixed = true) "Angular speed in rad/s";
    equation
      // (power is torque times speed; below 1 %% of its speed taken as at 1 %%: a shaft at rest has no torque from no power;
      // braked to a stop, it stays there until what drives it exceeds its load: it does not turn backwards)
      Inertia*der(w) = if w > 0 or Surplus > 0 then Surplus*1000/max(w, 0.01*w_nom) else 0;
      Speed = w/w_nom*100;
      %s;
    end Shaft;
''' % icon(rect("{{-100, 8}, {100, -8}}"), rect("{{-20, 70}, {20, -70}}", fill=state("Speed > 1")), line([(-60, 40), (-100, 40)]), line([(-60, -40), (-100, -40)]), line([(-60, 40), (-60, 8)]), line([(-60, -40), (-60, -8)]), line([(0, -70), (0, -100)]),
           text("{{30, -40}, {150, -70}}", None, VALUE, 'String(n, format = ".0f") + " 1/min"'), name("{{-150, 115}, {150, 80}}")),
])
JACKET = [(-80, 60), (-80, -60), (80, -60), (80, 60)]
JACKET_IN = [(-60, 60), (-60, -40), (60, -40), (60, 60)]
parts["Vessels"][1].extend([
'''    model HeatingJacket "Heating jacket of a tank: its medium through it from A to B (Kvs), a mixed volume; the heat flow k times Area times its temperature over the tank's (from the tank's measuring point M) to the tank (Q in kW, to its Q), the less the lower its level (LevelDependence); Q_In further heat into its medium (negative: a loss to the ambient)"
''' + MEDIUM + par("Real", "Kvs", "10.0", "m3/h", "Flow coefficient kVS of its passage") + par("Real", "LevelDependence", "0", "%", "How much the heat flow falls with the tank's level: 100 % none with the tank empty") + par("Real", "Volume", "0.1", "m3", "Its volume")
+ par("Real", "Area", "10", "m2", "Heat transfer area") + par("Real", "k", "1", "kW/(m2.K)", "Heat transfer coefficient") + par("Real", "TemperatureStart", "20", "degC", "Temperature at the start")
+ port("A", "{{-110, -50}, {-90, -30}}") + port("B", "{{90, 30}, {110, 50}}", b=True) + '''      Interfaces.MeasureIn M "The tank's measuring point (at its bottom)" annotation(Placement(transformation(origin = {-40, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
''' + rout("Q", "{{30, 90}, {50, 110}}", "kW", "Heat flow to the tank in kW (to its Q)", rot=90) + rin("Q_In", "{{-120, 10}, {-100, 30}}", "kW", "Further heat into its medium in kW, besides the tank's (negative: a loss to the ambient)", start="0") + '''      Real T(unit = "degC") = jacket.medium.T - 273.15 "Its temperature";
      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
    protected
      Internal.KvResistance inlet(redeclare package Medium = Medium, Kv = Kvs);
      Modelica.Fluid.Vessels.ClosedVolume jacket(redeclare package Medium = Medium, V = Volume, nPorts = 2, use_portsData = false, use_HeatTransfer = true, T_start = TemperatureStart + 273.15, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial);
      Modelica.Thermal.HeatTransfer.Sources.PrescribedHeatFlow out;
    equation
      connect(A, inlet.port_a);
      connect(inlet.port_b, jacket.ports[1]);
      connect(jacket.ports[2], B);
      Q = k*Area*(1 - LevelDependence/100*(1 - min(1, max(0, M.L/max(M.H, 1e-9)))))*(T - M.T);
      out.Q_flow = (Q_In - Q)*1000;
      connect(out.port, jacket.heatPort);
      %s;
    end HeatingJacket;
''' % icon(line(JACKET), line(JACKET_IN), rect("{{-80, -40}, {-60, 60}}", fill=state("Q > 0.1 or Q < -0.1"), pat="Solid"), rect("{{60, -40}, {80, 60}}", fill=state("Q > 0.1 or Q < -0.1")), rect("{{-80, -60}, {80, -40}}", fill=state("Q > 0.1 or Q < -0.1")),
           line([(-100, -40), (-80, -40)]), line([(80, 40), (100, 40)]), text("{{-60, 20}, {60, -20}}", None, VALUE, 'String(Q, format = ".1f") + " kW"'), name("{{-150, -70}, {150, -105}}")),
'''    model ElectricJacket "Electric heating jacket of a tank: the heating power Q_In in kW to the tank (Q, to its Q)"
''' + rin("Q_In", "{{-120, -10}, {-100, 10}}", "kW", "Heating power in kW", start="0") + rout("Q", "{{30, 90}, {50, 110}}", "kW", "Heat flow to the tank in kW (to its Q)", rot=90) + '''    equation
      Q = Q_In;
      %s;
    end ElectricJacket;
''' % icon(line(JACKET), line(JACKET_IN), line([(-70, 50), (-62, 40), (-78, 25), (-62, 10), (-78, -5), (-62, -20), (-70, -30)], color="DynamicSelect(%s, if Q > 0.1 then %s else %s)" % (C, C, OFF)), line([(70, 50), (62, 40), (78, 25), (62, 10), (78, -5), (62, -20), (70, -30)], color="DynamicSelect(%s, if Q > 0.1 then %s else %s)" % (C, C, OFF)),
           text("{{-60, 20}, {60, -20}}", None, VALUE, 'String(Q, format = ".1f") + " kW"'), name("{{-150, -70}, {150, -105}}")),
'''    model Agitator "Agitator of a tank: turns as its Speed (%%) says, shown; mixing is ideal in the tank anyway"
''' + rin("Speed", "{{-10, 90}, {10, 110}}", "%", "Speed 0..100 % (from its drive's Y, above it)", start="0", rot=-90) + '''    equation
      %s;
    end Agitator;
''' % icon(ell("{{-20, 90}, {20, 50}}", fill=state("abs(Speed) > 1")), text("{{-20, 85}, {20, 55}}", "M"), line([(0, 50), (0, -60)]),
           poly([(-60, -52), (-5, -52), (-5, -72), (-60, -60), (-60, -52)], fill=state("abs(Speed) > 1")), poly([(60, -52), (5, -52), (5, -72), (60, -60), (60, -52)], fill=state("abs(Speed) > 1")),
           name("{{-150, 30}, {-25, 0}}")),
])
parts["Combustion"] = ('"Burners"', [
'''    model Burner "Burner: its fuel through it from A to B (Kvs); lit by Ignition while fuel flows, its heat Q = mass flow times HeatingValue (kW), to a tank's or heat exchanger's Q; no fuel: the flame goes out"
''' + MEDIUM + par("Real", "HeatingValue", "10.0", "MJ/kg", "Heating value of its fuel (natural gas 53, fuel oil 45)") + par("Real", "Kvs", "0.1", "m3/h", "Flow coefficient kVS") + par("Real", "Kv0", "0.000001", "m3/h", "Flow coefficient kV0, its leakage")
+ port("A", "{{-110, -70}, {-90, -50}}") + port("B", "{{90, -70}, {110, -50}}", b=True) + rin("Ignition", "{{-120, 20}, {-100, 40}}", "", "Ignition: lights it while fuel flows", boolean=True)
+ rout("Q", "{{-10, 90}, {10, 110}}", "kW", "Heat flow in kW", rot=90) + '''      Boolean burning(start = false) "Its flame burns";
      Real m_flow(unit = "kg/s") = A.m_flow "Fuel mass flow from A to B";
    protected
      Internal.KvResistance resistance(redeclare package Medium = Medium, Kv = max(Kv0, Kvs));
    equation
      connect(A, resistance.port_a);
      connect(resistance.port_b, B);
      burning = if m_flow <= 1e-6 then false elseif Ignition then true else pre(burning) "(a latch: lit by Ignition, out without fuel)";
      Q = if burning then m_flow*HeatingValue*1000 else 0;
      %s;
    end Burner;
''' % icon(line([(-100, -60), (100, -60)], color=FLUID, thick=FLUID_LINE), poly([(-30, -40), (30, -40), (0, -60), (-30, -40)], fill=C),
           poly([(0, -35), (-30, 0), (-15, 40), (0, 25), (10, 70), (30, 10), (0, -35)], fill=state("burning"), line=C),
           text("{{40, 40}, {100, 10}}", None, VALUE, 'String(Q, format = ".0f") + " kW"'), name("{{-150, -75}, {150, -110}}")),
])
parts["Separators"] = ('"Separators"', [
'''    model Separator "Separator: its main stream between A and B (Kvs); out of C the part RateA (from A) or RateB (from B) of what enters, in %, at its temperature and composition; nothing into C"
''' + MEDIUM + par("Real", "Kvs", "10.0", "m3/h", "Flow coefficient kVS of its main stream")
+ port("A", "{{-110, -10}, {-90, 10}}") + port("B", "{{90, -10}, {110, 10}}", b=True) + port("C", "{{-10, -110}, {10, -90}}", b=True, desc="What it separates")
+ rin("RateA", "{{-60, 90}, {-40, 110}}", "%", "Part separated of what enters at A, 0..100 %", start="0", rot=-90) + rin("RateB", "{{40, 90}, {60, 110}}", "%", "Part separated of what enters at B, 0..100 %", start="0", rot=-90)
+ '''      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow in at A";
      Real m_flow_C(unit = "kg/s") = -C.m_flow "Mass flow out of C";
      // (a medium's own composition where it has a fixed one, else the mass fractions it carries,
      // the last of them the rest where the medium leaves it out, none below 0, summing to 1, as
      // the source checks them)
      Real X_C[Medium.nX](each unit = "kg/kg") = if Medium.fixedX then Medium.reference_X else noEvent(if sum(x) > 1e-9 then x/sum(x) else Medium.reference_X) "Composition of what leaves at C: as it enters";
    protected
      Internal.KvResistance main(redeclare package Medium = Medium, Kv = Kvs);
      Modelica.Fluid.Sources.MassFlowSource_h out(redeclare package Medium = Medium, nPorts = 1, use_m_flow_in = true, use_h_in = true, use_X_in = true) "What leaves at C: as it enters";
      Modelica.Fluid.Sensors.MassFlowRate inA(redeclare package Medium = Medium);
      Modelica.Fluid.Sources.MassFlowSource_h taken(redeclare package Medium = Medium, nPorts = 1, use_m_flow_in = true, use_h_in = true) "Taken from the main stream";
      Medium.MassFraction xi[Medium.nXi] = noEvent(if inA.m_flow >= 0 then inStream(A.Xi_outflow) else inStream(B.Xi_outflow)) "Composition of what enters";
      Real x[Medium.nX] = cat(1, {max(0, xi[i]) for i in 1:Medium.nXi}, fill(max(0, 1 - sum(xi)), Medium.nX - Medium.nXi)) "All its mass fractions, none below 0";
    equation
      connect(A, inA.port_a);
      connect(inA.port_b, main.port_a);
      connect(main.port_b, B);
      connect(taken.ports[1], main.port_a);
      connect(out.ports[1], C);
      // (what C gets is taken out of the stream where it enters)
      out.m_flow_in = Fabelica.Internal.lim(RateA/100, 0, 1)*max(0, inA.m_flow) + Fabelica.Internal.lim(RateB/100, 0, 1)*max(0, -main.m_flow);
      taken.m_flow_in = -out.m_flow_in;
      out.h_in = noEvent(if inA.m_flow >= 0 then inStream(A.h_outflow) else inStream(B.h_outflow));
      taken.h_in = out.h_in;
      out.X_in = X_C;
      %s;
    end Separator;
''' % icon(rect("{{-80, 50}, {80, -50}}"), line([(-100, 0), (-80, 0)]), line([(80, 0), (100, 0)]), line([(-40, 50), (-10, -20)]), line([(40, 50), (10, -20)]), poly([(-20, -50), (20, -50), (0, -80), (-20, -50)]), line([(0, -80), (0, -100)]),
           text("{{-80, -55}, {-20, -85}}", None, VALUE, 'String(m_flow_C, format = ".2f") + " kg/s"'), name("{{-150, 95}, {150, 60}}")),
])


# Bulk ---------------------------------------------------------------------------------------------
# Bulk solids conveyed, as mass balances: a screw feeder under a silo, a belt conveyor with its feed
# chute, a bin. Their flows signals in kg/s, from one to the next; a drive's run-up and run-down
# within their part, a first-order lag (no switch in it: a proof steps it as it is), its speed monitor
# (IsRunning) its feedback.
BULK_RAMP = ("      der(Speed) = (target - Speed)/max(T, 1e-3);\n"
             "      IsRunning = Speed >= 99;\n")
BULK_TARGET = '      Real target(unit = "%") = if Run then 100 else 0 "Where its drive runs to";\n'
def bulk_drive(t, run=pin_l(40), speed=pin_b(-40), running=pin_r(40), rot=None):
    return (par("Real", "T", t, "s", "Its drive's time constant: its speed follows its contactor as a first-order lag, 95 % of the way after 3 T")
            + rin("Run", run, "", "Its motor's contactor: 1 runs it", boolean=True)
            + rout("Speed", speed, "%", "Its speed, 0..100 %", rot=-90).replace('(unit = "%")', '(unit = "%", start = 0)')
            + rout("IsRunning", running, "", "Its speed monitor: 1 at full speed (99 % and above)", boolean=True, rot=rot))
parts["Bulk"] = ('"Bulk solids conveyed, as mass balances: a screw feeder under a silo, a belt conveyor with its feed chute, a bin; their flows signals in kg/s from one to the next, each drive\'s run-up (a first-order lag) and speed monitor within its part"', [
    block("Feeder", "Screw feeder under a silo: Run 1 (its motor\'s contactor) brings its screw up to full speed, 0 to a stop, as a first-order lag of time constant T (95 % of the way after 3 T); it delivers Capacity at full speed, in proportion to its speed below (the silo never runs empty). IsRunning: its speed monitor, at full speed (99 %)",
          par("Real", "Capacity", "2", "kg/s", "What it delivers at full speed") + bulk_drive("0.5")
          + rout("Flow", pin_r(-20), "kg/s", "What it delivers (to a belt\'s Feed)"),
          BULK_RAMP + "      Flow = Capacity*Speed/100;\n",
          invariants(icon(poly([(-60, 90), (60, 90), (60, 50), (20, 10), (-20, 10), (-60, 50), (-60, 90)], fill=CONTENT),
               rect("{{-90, 10}, {90, -40}}", fill=state("Run")),
               line([(-80, -15), (-65, 5), (-50, -35), (-35, 5), (-20, -35), (-5, 5), (10, -35), (25, 5), (40, -35), (55, 5), (70, -35), (80, -15)]),
               line([(90, -15), (100, -15), (100, -20)]),
               live("{{-60, -45}, {60, -70}}", 'String(Flow, format = ".2f") + " kg/s"'), name("{{-150, 135}, {150, 100}}")), "Speed >= 0", "Speed <= 100"),
          protected=BULK_TARGET),
    block("BeltConveyor", "Belt conveyor for bulk solids: Run 1 (its motor\'s contactor) brings its belt up to full speed, 0 to a stop, as a first-order lag of time constant T (95 % of the way after 3 T). What Feed brings collects in its feed chute; the running belt draws it off, the share 1/DrawTime of it a second at full speed (in proportion to its speed below), and carries it Length at BeltSpeed to its end, where it falls off (Discharge). The belt as Stretches stretches of it, each well mixed: what it carries spreads a little on the way and is off it not at once after Length/BeltSpeed but over some more time. Its chute holds ChuteCapacity: more, and it jams (Jam). IsRunning: its speed monitor, at full speed (99 %)",
          par("Real", "Length", "10", "m", "From its feed chute to its end") + par("Real", "BeltSpeed", "0.5", "m/s", "Belt speed at full speed")
          + par("Real", "ChuteCapacity", "20", "kg", "What its feed chute holds: more, a jam") + par("Real", "DrawTime", "1", "s", "Its chute\'s time constant at full speed: the belt draws the share 1/DrawTime a second of what the chute holds")
          + "      parameter Integer Stretches = 4 \"Stretches of its belt, each well mixed (more: what it carries spreads less)\";\n"
          + bulk_drive("1", run=pin_l(0), speed=pin_b(-80), running=pin_b(-40), rot=-90)
          + rin("Feed", pin_l(60), "kg/s", "What falls into its feed chute")
          + rout("Discharge", pin_r(0), "kg/s", "What falls off its end")
          + rout("Load", pin_b(0), "kg", "What its belt carries", rot=-90).replace('(unit = "kg")', '(unit = "kg", start = 0)')
          + rout("Chute", pin_b(40), "kg", "What its feed chute holds", rot=-90).replace('(unit = "kg")', '(unit = "kg", start = 0)')
          + rout("Jam", pin_b(80), "", "1: its chute holds more than ChuteCapacity, a jam", boolean=True, rot=-90)
          + '      Real m[Stretches](each unit = "kg", each start = 0) "What each stretch of its belt carries, from its chute on";\n',
          BULK_RAMP + "      der(Chute) = Feed - Speed/100*Chute/DrawTime;\n      der(m[1]) = Speed/100*Chute/DrawTime - pass*m[1];\n"
          "      for i in 2:Stretches loop\n        der(m[i]) = pass*(m[i - 1] - m[i]);\n      end for;\n"
          "      Discharge = pass*m[Stretches];\n      Load = sum(m);\n      Jam = Chute > ChuteCapacity;\n",
          invariants(icon(poly([(-95, 90), (-35, 90), (-55, 35), (-75, 35), (-95, 90)], fill="DynamicSelect(%s, if Jam then %s else %s)" % (W, ABNORMAL, W)),
               ell("{{-90, 20}, {-50, -20}}", fill=state("Run")), ell("{{50, 20}, {90, -20}}", fill=state("Run")),
               line([(-70, 20), (70, 20)], thick="0.5"), line([(-70, -20), (70, -20)], thick="0.5"),
               live("{{-60, -28}, {60, -52}}", 'String(Load, format = ".1f") + " kg"'), name("{{-150, 135}, {150, 100}}")), "Speed >= 0", "Speed <= 100", "Chute >= 0"),
          protected=BULK_TARGET + '      Real pass(unit = "1/s") = Speed/100*BeltSpeed*Stretches/Length "Each stretch\'s share passed on a second";\n'),
    block("Bin", "Bin for bulk solids: In fills it; Full (its full switch) at FullPercent of its Capacity, Overflow above its Capacity (it spills)",
          par("Real", "Capacity", "400", "kg", "What it holds") + par("Real", "FullPercent", "85", "", "Its full switch, in % of Capacity")
          + par("Real", "MassStart", "0", "kg", "What it holds at the start")
          + rin("In", pin_l(0), "kg/s", "What falls into it")
          + rout("Mass", pin_r(-40), "kg", "What it holds").replace('(unit = "kg")', '(unit = "kg", start = MassStart, fixed = true)')
          + rout("Level", pin_r(-10), "%", "Its level, in % of Capacity")
          + rout("Full", pin_r(20), "", "Its full switch: 1 at FullPercent and above", boolean=True)
          + rout("Overflow", pin_r(50), "", "1: above its Capacity, it spills", boolean=True),
          "      der(Mass) = In;\n      Level = 100*Mass/Capacity;\n      Full = Level >= FullPercent;\n      Overflow = Mass > Capacity;\n",
          invariants(icon(rect("DynamicSelect({{-70, -80}, {70, -40}}, {{-70, -80}, {70, -80 + 160*min(1, max(0, Mass/Capacity))}})", fill=CONTENT, line=CONTENT),
               line([(-70, 80), (-70, -80), (70, -80), (70, 80)], thick="1"),
               with_attr(line([(55, -80 + 1.6 * 85), (70, -80 + 1.6 * 85)]).replace("points = {{55, 56}, {70, 56}}", "points = DynamicSelect({{55, 56}, {70, 56}}, {{55, -80 + 1.6*FullPercent}, {70, -80 + 1.6*FullPercent}})"), BY_PARAMETERS),
               lamp("{{-60, 72}, {-40, 52}}", "Overflow", bad=True), lamp("{{-30, 72}, {-10, 52}}", "Full"),
               live("{{-60, 0}, {60, -25}}", 'String(Mass, format = ".0f") + " kg"'), name("{{-150, 125}, {150, 90}}")), "Mass >= 0")),
])

# Traffic ------------------------------------------------------------------------------------------
# Road traffic: a tunnel bore with its vehicles and its air, jet fans. Vehicles counted as events at
# its loops, the air a balance whose derivative switches only where the vehicles or the fans do (at
# events: a proof by induction steps it as it is).
ARCH = [(-100, -60), (-100, 0), (-86.6, 50), (-50, 86.6), (0, 100), (50, 86.6), (86.6, 50), (100, 0), (100, -60)]
parts["Traffic"] = ('"Road traffic: a one-way tunnel bore with its vehicles, its portal light and the CO in its air, and its jet fans; the lane into a car park with its two loops and its barrier; the vehicles counted at loops, the air a balance in ppm"', [
    block("TunnelBore", "A one-way tunnel bore of one lane: vehicles drive in over its entry loop and out over its exit loop; Vehicles: how many are in it. A vehicle at the portal (Arriving rising: one vehicle) drives in only where the portal light was green the instant before (Green as a driver sees it before driving on); one at the exit (Departing rising) leaves only where one is in it. Besides those, its own traffic: ArrivalsPerHour vehicles an hour come to the portal evenly spaced (one finding the light red turns away), DeparturesPerHour leave while any are in it (0: none; the first of each at the start). The loops' signals as the PLC reads them, 1 while a vehicle is on them (EntryLoop, ExitLoop; its own vehicles' for the second about their time: periods of whole seconds and a run's Interval of 1 s see each once). The air: each vehicle in it gives off Emission cm3/s of CO, Airflow m3/s of fresh air (the jet fans' and the natural draft) carries its air out, well mixed over its Length times Area; CO in ppm (cm3 a m3). SpeedLimit, the PLC's sign at the portal, is shown on it. Capacity: the vehicles it holds in a queue",
          par("Real", "Length", "1000", "m", "From portal to portal") + par("Real", "Area", "45", "m2", "Its cross-section, for the air")
          + par("Real", "Emission", "20", "cm3/s", "The CO a vehicle in it gives off (a slow queue's)") + par("Integer", "Capacity", "120", "", "The vehicles it holds in a queue")
          + par("Real", "ArrivalsPerHour", "0", "1/h", "Its own vehicles coming to the portal, evenly spaced (0: none)") + par("Real", "DeparturesPerHour", "0", "1/h", "Its own vehicles leaving while any are in it (0: none)")
          + rin("Arriving", pin_l(60), "", "A vehicle at the portal: each rise one more (a hand's or a test's)", boolean=True)
          + rin("Departing", pin_l(20), "", "A vehicle at the exit: each rise one leaves, where one is in it", boolean=True)
          + rin("Green", pin_l(-20), "", "The portal light: 1 green, 0 red (the PLC's)", start="true", boolean=True)
          + '      Modelica.Blocks.Interfaces.IntegerInput SpeedLimit(start = 100) "The speed limit sign at the portal, km/h (the PLC\'s)" annotation(Placement(transformation(extent = %s)));\n' % pin_l(-60)
          + rin("Airflow", pin_b(0), "m3/s", "Fresh air through it (the jet fans\' Airflow)", rot=90)
          + rout("EntryLoop", pin_r(60), "", "Its entry loop: 1 while a vehicle drives in over it", boolean=True)
          + rout("ExitLoop", pin_r(20), "", "Its exit loop: 1 while a vehicle drives out over it", boolean=True)
          + '      Interfaces.IntegerOutput Vehicles(start = 0, fixed = true) "How many vehicles are in it" annotation(Placement(transformation(extent = %s)));\n' % pin_r(-20)
          + rout("CO", pin_r(-60), "ppm", "The CO in its air").replace('(unit = "ppm")', '(unit = "ppm", start = 0, fixed = true)'),
          """      // (its own traffic: a vehicle every 3600/ArrivalsPerHour s at the portal, one every
      // 3600/DeparturesPerHour s at the exit, the first at the start, each on its loop for the second
      // about its time: a run's samples a second apart see each one once, none at a loop's edge)
      EntryLoop = (Arriving or ArrivalsPerHour > 0 and mod(time + 0.5, 3600/max(ArrivalsPerHour, 1e-9)) < 1) and pre(Green);
      ExitLoop = (Departing or DeparturesPerHour > 0 and mod(time + 0.5, 3600/max(DeparturesPerHour, 1e-9)) < 1) and pre(Vehicles) > 0;
      // (one in and one out at the same time: as many as before)
      Vehicles = pre(Vehicles) + (if EntryLoop and not pre(EntryLoop) then 1 else 0) - (if ExitLoop and not pre(ExitLoop) then 1 else 0);
      der(CO) = (Emission*Vehicles - Airflow*CO)/(Length*Area);
""",
          invariants(icon(poly(ARCH, fill=W), line([(-100, -60), (100, -60)], thick="1"), line([(0, -60), (0, -45)]), line([(0, -35), (0, -20)]),
               rect("{{-84, 44}, {-72, 20}}", fill=C), ell("{{-82, 42}, {-74, 34}}", fill=abnormal("not Green"), line=C), ell("{{-82, 30}, {-74, 22}}", fill=state("Green"), line=C),
               ell("{{-30, 90}, {30, 40}}", fill=W, line=ABNORMAL), live("{{-25, 78}, {25, 52}}", "String(SpeedLimit)"),
               live("{{-70, 30}, {70, 5}}", 'String(Vehicles) + " vehicles"'), live("{{-70, 0}, {70, -25}}", 'String(CO, format = ".1f") + " ppm CO"'),
               name("{{-150, 145}, {150, 110}}")), "Vehicles >= 0", "CO >= 0")),
    block("JetFans", "Jet fans of a tunnel, two groups: Fan1 and Fan2 (their contactors) each blow Flow1 and Flow2 m3/s of fresh air through it, the natural draft NaturalFlow besides; Airflow to a TunnelBore",
          par("Real", "Flow1", "150", "m3/s", "What fan group 1 blows") + par("Real", "Flow2", "250", "m3/s", "What fan group 2 blows") + par("Real", "NaturalFlow", "10", "m3/s", "The natural draft, the fans off")
          + rin("Fan1", pin_l(40), "", "Fan group 1's contactor: 1 runs it", boolean=True) + rin("Fan2", pin_l(-40), "", "Fan group 2's contactor: 1 runs it", boolean=True)
          + rout("Airflow", pin_r(0), "m3/s", "Fresh air through the bore"),
          "      Airflow = NaturalFlow + (if Fan1 then Flow1 else 0) + (if Fan2 then Flow2 else 0);\n",
          icon(rect("{{-90, 60}, {90, -60}}"), ell("{{-75, 45}, {-15, -15}}", fill=state("Fan1")), ell("{{15, 45}, {75, -15}}", fill=state("Fan2")),
               line([(-45, 45), (-45, -15)]), line([(-75, 15), (-15, 15)]), line([(45, 45), (45, -15)]), line([(15, 15), (75, 15)]),
               live("{{-80, -25}, {80, -52}}", 'String(Airflow, format = ".0f") + " m3/s"'), name("{{-150, 105}, {150, 70}}"))),
    block("Barrier", "A barrier arm and its drive, which runs the arm to its end as a barrier's own control does: Open sets it going up towards 90 degrees, Close down towards 0, both at once stop it, neither leaves it as it goes (Raising, Lowering). The arm moves as a damped drive, fast at first and slower towards its end, with the time constant T: from one end within 1 degree of the other after T*ln(90) s. Up and Down: its end switches, within 1 degree of the top and of the bottom",
          par("Real", "T", "1", "s", "Its drive's time constant")
          + rin("Open", pin_l(40), "", "Its drive up: 1 sets it going up", boolean=True)
          + rin("Close", pin_l(-40), "", "Its drive down: 1 sets it going down", boolean=True)
          + rout("Up", pin_r(60), "", "Its upper end switch: the arm within 1 degree of the top", boolean=True)
          + rout("Down", pin_r(20), "", "Its lower end switch: the arm within 1 degree of the bottom", boolean=True)
          + rout("Raising", pin_r(-20), "", "1: its drive runs up", boolean=True).replace("Raising ", "Raising(start = false, fixed = true) ")
          + rout("Lowering", pin_r(-60), "", "1: its drive runs down", boolean=True).replace("Lowering ", "Lowering(start = false, fixed = true) ")
          + rout("Angle", pin_b(0), "deg", "The arm's angle: 0 down, 90 up", rot=-90).replace('(unit = "deg")', '(unit = "deg", start = 0, fixed = true)'),
          """      Raising = if Open then not Close else not Close and pre(Raising);
      Lowering = if Close then not Open else not Open and pre(Lowering);
      der(Angle) = if Raising then (90 - Angle)/T elseif Lowering then -Angle/T else 0;
      Up = Angle >= 89;
      Down = Angle <= 1;
""",
          invariants(icon(rect("{{-100, 70}, {100, -70}}", fill=W), rect("{{-90, -50}, {-70, 30}}", fill=C), ell("{{-86, 4}, {-74, -8}}", fill=W),
               with_attr(line([(-80, -2), (90, -2)], color=ABNORMAL, thick="2"), "visible = DynamicSelect(true, Angle < 45)"),
               with_attr(line([(-80, -2), (-80, 65)], color=ABNORMAL, thick="2"), "visible = DynamicSelect(false, Angle >= 45)"),
               live("{{-60, -20}, {90, -45}}", 'String(Angle, format = ".0f") + " deg"'), name("{{-150, 115}, {150, 75}}")), "Angle >= 0", "Angle <= 90")),
    block("CarParkLane", "One lane into a car park and out of it through a barrier, an induction loop on either side: Outer before the barrier, Inner behind it. A car coming in (Arriving rising, the lane free for Gap) stands on the outer loop until the arm is up and not coming down (ArmUp), then drives under it, on both loops for UnderTime, and on over the inner loop for LoopTime; then it is inside (Cars one more). One the arm does not let in drives away after Patience. A car going out (Leaving rising, a car inside that is not going out already) waits until the lane is free for Gap (OutWaiting), stands on the inner loop until the arm is up, drives under it and away over the outer loop; then Cars is one less. A car going out goes first where one could come in at the same time. Its own traffic besides: a car coming every 3600/ArrivalsPerHour s, one going every 3600/DeparturesPerHour s. UnderArm: a car under the arm; Busy: a car in the lane; Phase: where it is",
          par("Real", "UnderTime", "2", "s", "A car under the arm, on both loops") + par("Real", "LoopTime", "1", "s", "A car past the arm, still on its loop")
          + par("Real", "Patience", "15", "s", "How long a car waits at a closed arm before it drives away")
          + par("Real", "Gap", "1", "s", "The lane free at least this long before the next car drives onto a loop")
          + par("Real", "ArrivalsPerHour", "0", "1/h", "Its own cars coming, evenly spaced (0: none)") + par("Real", "DeparturesPerHour", "0", "1/h", "Its own cars going, evenly spaced (0: none)")
          + rin("Arriving", pin_l(60), "", "A car at the outer loop to come in: each rise one, where the lane is free", boolean=True)
          + rin("Leaving", pin_l(0), "", "A car inside to go out: each rise one, where a car is inside that is not going out already", boolean=True)
          + rin("ArmUp", pin_l(-60), "", "The arm up and not coming down (the barrier's upper end switch, its drive not running down): a car drives under it only then", boolean=True)
          + rout("Outer", pin_r(80), "", "The outer loop: 1 while a car is on it", boolean=True)
          + rout("Inner", pin_r(48), "", "The inner loop: 1 while a car is on it", boolean=True)
          + rout("UnderArm", pin_r(16), "", "1: a car under the arm", boolean=True)
          + rout("Busy", pin_r(-16), "", "1: a car in the lane", boolean=True)
          + rout("OutWaiting", pin_r(-48), "", "1: a car inside waits to go out", boolean=True).replace("OutWaiting ", "OutWaiting(start = false, fixed = true) ")
          + '      Interfaces.IntegerOutput Cars(start = 0, fixed = true) "How many cars are inside" annotation(Placement(transformation(extent = %s)));\n' % pin_r(-80)
          + '      Interfaces.IntegerOutput Phase "Where the lane\'s car is: 0 none; coming in 1 before the arm, 2 under it, 3 past it; going out -1 before the arm, -2 under it, -3 past it" annotation(Placement(transformation(%s)));\n' % placement(pin_b(0), -90),
          """      // (its own traffic: a car every 3600/ArrivalsPerHour s coming, one every 3600/DeparturesPerHour s
      // going, each its signal for the second about its time)
      arrive = Arriving or ArrivalsPerHour > 0 and mod(time + 0.5, 3600/max(ArrivalsPerHour, 1e-9)) < 1;
      leave = Leaving or DeparturesPerHour > 0 and mod(time + 0.5, 3600/max(DeparturesPerHour, 1e-9)) < 1;
      // (where its car is, one Boolean each: a proof keeps them apart; the next car onto a loop only
      // Gap after the last one left it, none in no time)
      ready = not (pre(inBefore) or pre(inUnder) or pre(inPast) or pre(outBefore) or pre(outUnder) or pre(outPast)) and time >= pre(since) + Gap;
      goOut = ready and pre(OutWaiting) and pre(Cars) > 0;
      comeIn = ready and not goOut and arrive and not pre(arrive);
      inBefore = comeIn or pre(inBefore) and not ArmUp and time < pre(since) + Patience;
      inUnder = pre(inBefore) and ArmUp or pre(inUnder) and time < pre(since) + UnderTime;
      inPast = pre(inUnder) and time >= pre(since) + UnderTime or pre(inPast) and time < pre(since) + LoopTime;
      outBefore = goOut or pre(outBefore) and not ArmUp;
      outUnder = pre(outBefore) and ArmUp or pre(outUnder) and time < pre(since) + UnderTime;
      outPast = pre(outUnder) and time >= pre(since) + UnderTime or pre(outPast) and time < pre(since) + LoopTime;
      Phase = if inBefore then 1 elseif inUnder then 2 elseif inPast then 3 elseif outBefore then -1 elseif outUnder then -2 elseif outPast then -3 else 0;
      when Phase <> pre(Phase) then
        since = time;
      end when;
      Cars = pre(Cars) + (if pre(inPast) and not inPast then 1 else 0) - (if pre(outPast) and not outPast then 1 else 0);
      OutWaiting = if leave and not pre(leave) and pre(Cars) > (if pre(outBefore) or pre(outUnder) or pre(outPast) then 1 else 0) then true elseif goOut or pre(Cars) == 0 then false else pre(OutWaiting);
      Outer = inBefore or inUnder or outUnder or outPast;
      Inner = inUnder or inPast or outBefore or outUnder;
      UnderArm = inUnder or outUnder;
      Busy = Phase <> 0;
""",
          invariants(icon(rect("{{-100, 90}, {100, -90}}", fill=W), line([(0, 90), (0, -90)], color=ABNORMAL, thick="1"),
               rect("{{-80, 60}, {-20, -20}}", fill=state("Outer")), rect("{{20, 60}, {80, -20}}", fill=state("Inner")),
               live("{{-90, -35}, {90, -65}}", 'String(Cars) + " cars"'), name("{{-150, 135}, {150, 95}}")), "Cars >= 0", "outBefore => Cars >= 1", "outUnder => Cars >= 1", "outPast => Cars >= 1"),
          protected="""      Boolean inBefore(start = false, fixed = true), inUnder(start = false, fixed = true), inPast(start = false, fixed = true) "A car coming in: before the arm, under it, past it";
      Boolean outBefore(start = false, fixed = true), outUnder(start = false, fixed = true), outPast(start = false, fixed = true) "A car going out: before the arm, under it, past it";
      Boolean arrive(start = false, fixed = true) "A car to come in, its own or Arriving";
      Boolean leave(start = false, fixed = true) "A car to go out, its own or Leaving";
      Boolean ready "The lane free for Gap";
      Boolean goOut "The car waiting to go out drives onto the inner loop";
      Boolean comeIn "A car coming drives onto the outer loop";
      discrete Real since(unit = "s", start = -Gap, fixed = true) "When the lane's car came to where it is (the lane free: since when)";
"""),
])

# Machines -----------------------------------------------------------------------------------------
# Machines as their motion, signals in and out: a press's ram. Its motion a lag of second order,
# overdamped (no end stop, no switch in its derivatives: a proof by induction steps it as it is).
parts["Machines"] = ('"Machines as their motion, signals in and out: a press with its ram"', [
    block("Press", "A press, its ram driven by a valve: Down 1 drives the ram down towards its bottom, 0 back up to its top. The ram follows as its valve and its mass let it: its speed heads for RamSpeed times the share of the stroke still to go (a full stroke from rest at RamSpeed at first, slower towards its end) and follows that with the time constant TimeConstant, the valve's and the ram's own lag; it never goes past either end (TimeConstant below a quarter of Stroke/RamSpeed). The valve closed while the ram goes down, it stops within some TimeConstants and goes back up. Position from its top (0) down, Speed down positive; AtTop within 1 mm of its top, AtBottom within 1 mm of its bottom (the tool closed)",
          par("Real", "Stroke", "200", "mm", "From its top to its bottom") + par("Real", "RamSpeed", "200", "mm/s", "Its speed down at the start of a full stroke")
          + par("Real", "TimeConstant", "0.05", "s", "How fast its speed follows its valve: the valve's and the ram's lag; below Stroke/RamSpeed/4")
          + rin("Down", pin_l(0), "", "Its valve: 1 drives the ram down, 0 back up", boolean=True)
          + rout("Position", pin_r(40), "mm", "The ram's position from its top, down").replace('(unit = "mm")', '(unit = "mm", start = 0, fixed = true)')
          + rout("Speed", pin_r(0), "mm/s", "The ram's speed, down positive").replace('(unit = "mm/s")', '(unit = "mm/s", start = 0, fixed = true)')
          + rout("AtTop", pin_r(-40), "", "1: the ram within 1 mm of its top", boolean=True)
          + rout("AtBottom", pin_r(-80), "", "1: the ram within 1 mm of its bottom, the tool closed", boolean=True),
          """      der(Position) = Speed;
      der(Speed) = ((if Down then Stroke else 0) - Position)*RamSpeed/Stroke/TimeConstant - Speed/TimeConstant;
      AtTop = Position <= 1;
      AtBottom = Position >= Stroke - 1;
""",
          invariants(icon(rect("{{-100, 90}, {-80, -90}}", fill=W), rect("{{80, 90}, {100, -90}}", fill=W), rect("{{-100, 100}, {100, 80}}", fill=W),
               rect("{{-80, -70}, {80, -90}}", fill=CONTENT, line=C),
               rect("DynamicSelect({{-60, 80}, {60, 40}}, {{-60, 80 - 100*min(1, max(0, Position/Stroke))}, {60, 40 - 100*min(1, max(0, Position/Stroke))}})", fill=state("Down")),
               live("{{-78, -40}, {78, -64}}", 'String(Position, format = ".0f") + " mm"'), name("{{-150, 145}, {150, 110}}")), "Position >= 0", "Position <= Stroke")),
])

parts["Reactors"] = ('"Reactors"', [
    'type ReactionScheme = enumeration(AB_C "A + B > C", AB_2C "A + B > 2C", A2B_C "A + 2B > C", A2B_2C "A + 2B > 2C", AB_CD "A + B > C + D", AB_C2D "A + B > C + 2D", A2B_CD "A + 2B > C + D", A2B_C2D "A + 2B > C + 2D") "A reactor\'s reaction scheme";\n',
'''    model StirredTankReactor "Stirred tank reactor: its liquid a mixture of A, B, C, D and I (Fabelica.Media.LiquidMixture), A and B reacting to C (and D) as Reaction says, of first order in each, at RateConstant*xA*xB*exp(-ActivationEnergy/(R*T)) times CatalystActivity, back at RateConstantBack; its reaction heat ReactionEnthalpy; closed over a gas cushion; ports N[i] at their heights, measuring points M[i], heat Q in kW"
      replaceable package Medium = Fabelica.Media.LiquidMixture constrainedby Modelica.Media.Interfaces.PartialMixtureMedium "Medium: a mixture of A, B, C, D, I (set by the net's NetMedium)";
''' + par("Real", "Volume", "1.0", "m3", "Volume of the tank") + par("Real", "Height", "1.0", "m", "Height of the reactor") + par("Real", "RateConstant", "30", "kg/(m3.s)", "Reaction constant of the reaction") + par("Real", "RateConstantBack", "0", "kg/(m3.s)", "Reaction constant of the back reaction (0: none)")
+ par("ReactionScheme", "Reaction", "ReactionScheme.AB_C", "", "Reaction scheme") + par("Integer", "NumberOfPorts", "2", "", "Number of ports N") + par("Real", "PortHeights[NumberOfPorts]", "zeros(NumberOfPorts)", "m", "Height of each port over the bottom")
+ par("Integer", "NumberOfMeasuringPoints", "1", "", "Number of measuring points M") + par("Real", "MeasuringPointHeights[NumberOfMeasuringPoints]", "zeros(NumberOfMeasuringPoints)", "m", "Height of each measuring point over the bottom")
+ par("Real", "ActivationEnergy", "30.0", "kJ/kg", "Activation energy of the reaction") + par("Real", "ActivationEnergyBack", "30.0", "kJ/kg", "Activation energy of the back reaction") + par("Real", "ReactionEnthalpy", "0", "kJ/kg", "Reaction enthalpy per kg of A converted (negative: exothermic)")
+ par("Real", "TemperatureStart", "20.0", "degC", "Initial temperature") + par("Real", "PressureStart", "1.0", "bar", "Initial pressure of its gas cushion") + par("Real", "LevelStart", "20.0", "%", "Initial level")
+ par("Real", "xA_Start", "0.0", "kg/kg", "Initial mass fraction of A") + par("Real", "xB_Start", "0.0", "kg/kg", "Initial mass fraction of B") + par("Real", "xC_Start", "0.0", "kg/kg", "Initial mass fraction of C") + par("Real", "xD_Start", "0.0", "kg/kg", "Initial mass fraction of D") + par("Real", "xI_Start", "1.0", "kg/kg", "Initial mass fraction of I (inert)")
+ par("Real", "FreeboardPercent", "5.0", "%", "Part of the volume it does not fill") + par("Real", "HeelPercent", "0.5", "%", "Part of the volume that stays when it runs empty")
+ '''      Modelica.Fluid.Interfaces.FluidPort_b N[NumberOfPorts](redeclare each package Medium = Medium) "Ports, at their heights" annotation(Placement(transformation(extent = {{-100, -90}, {-80, 90}})), __fabelica(along = "PortHeights/Height"));
      Interfaces.MeasureOut M[NumberOfMeasuringPoints] "Measuring points, at their heights" annotation(Placement(transformation(extent = {{80, -90}, {100, 90}})), __fabelica(along = "MeasuringPointHeights/Height"));
''' + rin("Q", "{{-10, -120}, {10, -100}}", "kW", "Heat flow into the liquid in kW", start="0", rot=90) + rin("CatalystActivity", "{{-60, 100}, {-40, 120}}", "%", "Activity of the catalyst 0..100 %", start="100", rot=-90) + '''      Real level(unit = "m") = tank.level "Level";
      Real T(unit = "degC") = tank.T "Temperature";
      Real p_gas(unit = "bar") = tank.p_gas "Pressure of its gas cushion";
      Real xA(unit = "kg/kg") = tank.X[1] "Mass fraction of A";
      Real xB(unit = "kg/kg") = tank.X[2] "Mass fraction of B";
      Real xC(unit = "kg/kg") = tank.X[3] "Mass fraction of C";
      Real xD(unit = "kg/kg") = tank.X[4] "Mass fraction of D";
      Real xI(unit = "kg/kg") = tank.X[5] "Mass fraction of I";
      Real r(unit = "kg/(m3.s)") = RateConstant*xA*xB*exp(-ActivationEnergy/(R*max(T, 0.1)))*Fabelica.Internal.lim(CatalystActivity/100, 0, 1) - RateConstantBack*xC*(if d > 0 then xD else 1)*exp(-ActivationEnergyBack/(R*max(T, 0.1)))*Fabelica.Internal.lim(CatalystActivity/100, 0, 1) "Reaction rate: A converted per volume (the temperature in degC)";
      Real Q_reaction(unit = "kW") = -ReactionEnthalpy*r*tank.V_liquid "Heat of its reaction";
    protected
      constant Real R = 8.314 "Gas constant of the rate";
      parameter Real a = if Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_C or Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_2C or Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_CD or Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_C2D then 2 else 1 "B per A";
      parameter Real c = if Reaction == Fabelica.Process.Reactors.ReactionScheme.AB_2C or Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_2C then 2 else 1 "C per A";
      parameter Real d = if Reaction == Fabelica.Process.Reactors.ReactionScheme.AB_CD or Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_CD then 1 elseif Reaction == Fabelica.Process.Reactors.ReactionScheme.AB_C2D or Reaction == Fabelica.Process.Reactors.ReactionScheme.A2B_C2D then 2 else 0 "D per A";
      // (reactants of one molar mass, products of another: per kg of A, a kg of B; (1 + a)/(c + d) kg per mol share of C and D)
      Vessels.StorageTank tank(redeclare package Medium = Medium, Volume = Volume, ShellLength = Height, Closed = true, PressureStart = PressureStart, NumberOfPorts = NumberOfPorts, PortHeights = PortHeights, NumberOfMeasuringPoints = NumberOfMeasuringPoints, MeasuringPointHeights = MeasuringPointHeights, LevelStart = LevelStart, TemperatureStart = TemperatureStart, XStart = {xA_Start, xB_Start, xC_Start, xD_Start, xI_Start}, FreeboardPercent = FreeboardPercent, HeelPercent = HeelPercent,
        mXi_source = {-1, -a, c*(1 + a)/(c + d), d*(1 + a)/(c + d), 0}*r*tank.V_liquid, Q_inner = Q_reaction) "Its vessel";
    equation
      for i in 1:NumberOfPorts loop
        connect(N[i], tank.N[i]);
      end for;
      for i in 1:NumberOfMeasuringPoints loop
        connect(tank.M[i], M[i]);
      end for;
      connect(Q, tank.Q);
      %s;
    end StirredTankReactor;
''' % icon(rect("DynamicSelect({{-80, -80}, {80, -40}}, {{-80, -80}, {80, -80 + 150*min(1, max(0, level/Height))}})", fill=CONTENT, line=CONTENT),
           line([(-80, 70), (-80, -80), (80, -80), (80, 70)], thick="0.3"), line(dome(0, 70, 80, 25), thick="0.3"), line([(0, 95), (0, -50)]),
           poly([(-45, -42), (-3, -42), (-3, -58), (-45, -50), (-45, -42)], fill=W), poly([(45, -42), (3, -42), (3, -58), (45, -50), (45, -42)], fill=W),
           text("{{-78, 40}, {-6, 14}}", None, VALUE, 'String(T, format = ".1f") + " °C"'), name("{{-150, 150}, {150, 110}}")),
])


parts["Separators"][1].append(
'''    model Column "Distillation column, shortcut: the feed F (LiquidMixture: A, B, C, D, I) split into distillate D and bottoms B, each component by its boiling point: A the light key (BoilingPointLight), B the heavy key (BoilingPointHeavy), C, D and I at theirs (BoilingPointsOther) between or beyond them; the keys' separation factor from the operating point (DesignDistillateFraction, DesignBottomsFraction) after Fenske, sharper with more reflux, each other component's the keys' to the power of where its boiling point lies; its boil-up from the reboiler's duty (steam HeatingIn to HeatingOut), condensed (cooling water CoolingIn to CoolingOut) into the reflux vessel as far as its condenser can: a component boiling below its cooling water + MinTemperatureDifference is not, nor what its area cannot take; that leaves at I and, where I takes nothing, stays in the reflux vessel; reflux by its pump (RefluxSpeed) and valve (RefluxPosition); temperatures from the composition and the boiling points"
      replaceable package Medium = Fabelica.Media.LiquidMixture constrainedby Modelica.Media.Interfaces.PartialMixtureMedium "Medium of the column: a mixture, A its light boiler (set by the net's NetMedium)";
      replaceable package Medium_CW = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Cooling water of its condenser (set by its net)";
      replaceable package Medium_ST = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Heating medium of its reboiler (set by its net; constant-property water by default: hot water up to 130 degC)";
''' + par("Real", "Diameter", "2", "m", "Diameter of the column") + par("Integer", "Trays", "10", "", "Number of trays") + par("Integer", "FeedTray", "5", "", "Feed tray")
+ par("Real", "CondenserArea", "300", "m2", "Area of its condenser") + par("Real", "CondenserK", "1000", "W/(m2.K)", "Heat transfer coefficient of its condenser")
+ par("Real", "RefluxZeroFlowHead", "5", "bar", "Reflux pump: pressure rise at zero flow") + par("Real", "RefluxNominalPressure", "4", "bar", "Reflux pump: pressure rise at its nominal flow") + par("Real", "RefluxNominalMassflow", "5", "kg/s", "Reflux pump: nominal flow")
+ par("Real", "RefluxVesselDiameter", "1", "m", "Diameter of the reflux vessel") + par("Real", "RefluxVesselVolume", "1", "m3", "Volume of the reflux vessel")
+ par("Real", "DesignFeed", "6", "kg/s", "Feed at the operating point") + par("Real", "DesignFeedFraction", "0.4", "kg/kg", "Feed's light boiler at the operating point") + par("Real", "DesignDistillateFraction", "0.9", "kg/kg", "Distillate's light boiler at the operating point") + par("Real", "DesignBottomsFraction", "0.1", "kg/kg", "Bottoms' light boiler at the operating point")
+ par("Real", "DesignReflux", "4.5", "kg/s", "Reflux at the operating point") + par("Real", "DesignBoilup", "6.75", "kg/s", "Boil-up at the operating point") + par("Real", "DesignReboilerDuty", "14100", "kW", "Reboiler duty at the operating point")
+ par("Real", "ReboilerArea", "400", "m2", "Area of its reboiler") + par("Real", "ReboilerK", "1000", "W/(m2.K)", "Heat transfer coefficient of its reboiler")
+ par("Integer", "NumberOfMeasuringPoints", "1", "", "Number of measuring points at the column") + par("Integer", "MeasuringPointTrays[NumberOfMeasuringPoints]", "fill(Trays, NumberOfMeasuringPoints)", "", "Tray of each measuring point (1 the top)")
+ par("Real", "TrayLevel", "50", "mm", "Liquid level on a tray") + par("Real", "VaporizationHeatLight", "1100", "kJ/kg", "Heat of vaporization of the light boiler") + par("Real", "VaporizationHeatHeavy", "2200", "kJ/kg", "Heat of vaporization of the heavy boiler")
+ par("Real", "BoilingPointLight", "65", "degC", "Boiling point of the light boiler at the column's pressure") + par("Real", "BoilingPointHeavy", "100", "degC", "Boiling point of the heavy boiler at the column's pressure")
+ par("Real", "BoilingPointsOther[3]", "{BoilingPointHeavy, BoilingPointHeavy, BoilingPointHeavy}", "degC", "Boiling points of C, D and I at the column's pressure (by default the heavy boiler's: they go with it)") + par("Real", "VaporizationHeatsOther[3]", "{VaporizationHeatHeavy, VaporizationHeatHeavy, VaporizationHeatHeavy}", "kJ/kg", "Heats of vaporization of C, D and I") + par("Real", "MaxSplit", "0.9999", "", "Sharpest split of the keys: at most MaxSplit of the light key at the top with 1 - MaxSplit in the sump")
+ par("Real", "RefluxVesselLevelStart", "50", "%", "Initial level of the reflux vessel") + par("Real", "SumpLevelStart", "50", "%", "Initial level of the column's sump")
+ par("Real", "MinTemperatureDifference", "5", "K", "Smallest temperature difference in its condenser: a component boiling below the cooling water + MinTemperatureDifference is not condensed")
+ par("Real", "CoolingKvs", "100", "m3/h", "Flow coefficient of the condenser's cooling water") + par("Real", "RefluxKvs", "20", "m3/h", "Flow coefficient of the reflux valve") + par("Real", "HeatingKvs", "100", "m3/h", "Flow coefficient of the reboiler's heating side") + par("Real", "TopPressure", "1.0", "bar", "Pressure of the column")
+ port("F", "{{-110, -10}, {-90, 10}}") + port("D", "{{90, 50}, {110, 70}}", b=True, desc="Distillate") + port("B", "{{90, -110}, {110, -90}}", b=True, desc="Bottoms") + port("I", "{{10, 110}, {30, 130}}", b=True, desc="Not condensed at its top")
+ '''      Modelica.Fluid.Interfaces.FluidPort_a CoolingIn(redeclare package Medium = Medium_CW) "Cooling water in" annotation(Placement(transformation(extent = {{50, 110}, {70, 130}})));
      Modelica.Fluid.Interfaces.FluidPort_b CoolingOut(redeclare package Medium = Medium_CW) "Cooling water out" annotation(Placement(transformation(extent = {{90, 110}, {110, 130}})));
      Modelica.Fluid.Interfaces.FluidPort_a HeatingIn(redeclare package Medium = Medium_ST) "Heating medium in" annotation(Placement(transformation(extent = {{-70, -130}, {-50, -110}})));
      Modelica.Fluid.Interfaces.FluidPort_b HeatingOut(redeclare package Medium = Medium_ST) "Heating medium out" annotation(Placement(transformation(extent = {{-30, -130}, {-10, -110}})));
''' + rin("RefluxSpeed", "{{-120, 70}, {-100, 90}}", "%", "Speed of the reflux pump 0..100 %", start="100") + rin("RefluxPosition", "{{-120, 40}, {-100, 60}}", "%", "Position of the reflux valve 0..100 %", start="100")
+ '''      Interfaces.MeasureOut RefluxVessel "The reflux vessel's level, pressure, temperature" annotation(Placement(transformation(extent = {{90, 80}, {110, 100}})));
      Interfaces.MeasureOut RefluxFlow "The reflux's flow" annotation(Placement(transformation(extent = {{90, 20}, {110, 40}})));
      Interfaces.MeasureOut Bottom "The sump's level, pressure, temperature" annotation(Placement(transformation(extent = {{90, -80}, {110, -60}})));
      Interfaces.MeasureOut Measurement[NumberOfMeasuringPoints] "Pressure and temperature on its trays (MeasuringPointTrays)" annotation(Placement(transformation(extent = {{90, -50}, {110, 10}})));
      Real m_flow_F(unit = "kg/s") = F.m_flow "Feed";
      Real R(unit = "kg/s") = reflux.ports[1].m_flow "Reflux";
      Real V(unit = "kg/s") = DesignBoilup*Q_Reb/DesignReboilerDuty "Boil-up, from the reboiler's duty";
      Real Q_Reb(unit = "kW") = ReboilerK*ReboilerArea*max(0, Medium_ST.temperature(steam.medium.state) - 273.15 - sump.T)/1000 "Reboiler duty";
      Real T_CW(unit = "degC") = Medium_CW.temperature(cooling.medium.state) - 273.15 "Cooling water in its condenser";
      Real kappa[Medium.nX] "Each component: 1 condensable, 0 not (boiling below T_CW + MinTemperatureDifference), a ramp over MinTemperatureDifference";
      Real m_flow_condensable(unit = "kg/s") = V*sum(Y .* kappa) "What its condenser could condense";
      Real hV_cond(unit = "kJ/kg") = sum(Y .* kappa .* hV)/max(1e-9, sum(Y .* kappa)) "Heat of vaporization of that";
      Real Q_CondMax(unit = "kW") = CondenserK*CondenserArea*max(0, T_top - T_CW)/1000 "What its condenser's area takes";
      Real m_flow_condensed(unit = "kg/s") = min(m_flow_condensable, Q_CondMax/max(1e-9, hV_cond)) "Condensed into the reflux vessel";
      Real m_flow_gas(unit = "kg/s") = V - m_flow_condensed "Not condensed: out at I";
      Real m_flow_I(unit = "kg/s") = -I.m_flow "Out at I";
      Real Q_Cond(unit = "kW") = m_flow_condensed*hV_cond "Condenser duty";
      Boolean CondenserOverloaded = m_flow_condensed < m_flow_condensable - 1e-6 "More to condense than its area takes";
      Real Y[Medium.nX](each unit = "kg/kg") "Composition of the vapour at its top";
      Real X_L[Medium.nX](each unit = "kg/kg") "Composition of the liquid down to its sump";
      Real y(unit = "kg/kg") = Y[1] "Light boiler in the vapour at its top";
      Real x_L(unit = "kg/kg") = X_L[1] "Light boiler in the liquid down to its sump";
      Real T_top(unit = "degC") = sum(Y .* TS) "Temperature at its top";
      Real T_down(unit = "degC") = sum(X_L .* TS) "Temperature of the liquid down";
      Real xD(unit = "kg/kg") = refluxVessel.X[1] "Distillate's light boiler";
      Real xB(unit = "kg/kg") = sump.X[1] "Bottoms' light boiler";
      Real X_D[Medium.nX](each unit = "kg/kg") = refluxVessel.X "Distillate's composition";
      Real X_B[Medium.nX](each unit = "kg/kg") = sump.X "Bottoms' composition";
    protected
      parameter Real DesignSeparationFactor = DesignDistillateFraction/(1 - DesignDistillateFraction)*(1 - DesignBottomsFraction)/DesignBottomsFraction "Separation factor at the operating point";
      parameter Real RefluxVesselHeight = 4*RefluxVesselVolume/(Modelica.Constants.pi*RefluxVesselDiameter^2) "Height of the reflux vessel";
      // ponytail: LiquidMixture's five components (A, B, C, D, I) spelled out
      parameter Real TS[Medium.nX] = {BoilingPointLight, BoilingPointHeavy, BoilingPointsOther[1], BoilingPointsOther[2], BoilingPointsOther[3]} "Boiling points";
      parameter Real hV[Medium.nX] = {VaporizationHeatLight, VaporizationHeatHeavy, VaporizationHeatsOther[1], VaporizationHeatsOther[2], VaporizationHeatsOther[3]} "Heats of vaporization";
      parameter Real theta[Medium.nX] = (fill(BoilingPointHeavy, Medium.nX) - TS)/(BoilingPointHeavy - BoilingPointLight) "Where each boiling point lies: 1 the light key's, 0 the heavy key's";
      Real S = min((MaxSplit/(1 - MaxSplit))^2, DesignSeparationFactor^(0.3 + 0.7*min(1.5, max(0, R)/DesignReflux))) "The keys' separation factor now: sharper with more reflux";
      Real Sv[Medium.nX] = {S^theta[1], S^theta[2], S^theta[3], S^theta[4], S^theta[5]} "Each component's separation factor against the heavy key";
      Real L = max(1e-6, m_flow_F + max(0, R)) "Liquid down (constant molar overflow)";
      Real XF[Medium.nX] = noEvent(if F.m_flow > 0 then inStream(F.Xi_outflow) else {DesignFeedFraction, 1 - DesignFeedFraction, 0, 0, 0}) "Feed's composition";
      Real cIn[Medium.nX] = max(0, m_flow_F)*XF + max(0, R)*refluxVessel.X + V*sump.X "Each component into the column";
      Medium.MassFraction Xtop[Medium.nX] = (Y .* kappa + 1e-9*Y)/(sum(Y .* kappa) + 1e-9) "Condensate's composition";
      Medium.MassFraction Xgas[Medium.nX] = (V*Y - m_flow_condensed*Xtop + 1e-9*Y)/(m_flow_gas + 1e-9) "Composition of what is not condensed";
      Medium.MassFraction Xdown[Medium.nX] = X_L/max(1e-9, sum(X_L)) "Liquid down's composition";
      Modelica.Fluid.Sources.Boundary_pT feed(redeclare package Medium = Medium, p = TopPressure*1e5, T = 293.15, nPorts = 1) "The column takes the feed at its pressure";
      Modelica.Fluid.Sources.Boundary_pT reflux(redeclare package Medium = Medium, p = TopPressure*1e5, T = 293.15, nPorts = 1) "The column takes the reflux at its top";
      Vessels.StorageTank refluxVessel(redeclare package Medium = Medium, Volume = RefluxVesselVolume, ShellLength = RefluxVesselHeight, NumberOfPorts = 4, PortHeights = {0, 0, 0, 0}, AmbientPressure = TopPressure, LevelStart = RefluxVesselLevelStart, TemperatureStart = DesignDistillateFraction*BoilingPointLight + (1 - DesignDistillateFraction)*BoilingPointHeavy, XStart = {DesignDistillateFraction, 1 - DesignDistillateFraction, 0, 0, 0}, Q = 0) "Its reflux vessel";
      Vessels.StorageTank sump(redeclare package Medium = Medium, Volume = Modelica.Constants.pi/4*Diameter^2*2, ShellLength = 2, NumberOfPorts = 3, PortHeights = {0, 0, 0}, AmbientPressure = TopPressure, LevelStart = SumpLevelStart, TemperatureStart = DesignBottomsFraction*BoilingPointLight + (1 - DesignBottomsFraction)*BoilingPointHeavy, XStart = {DesignBottomsFraction, 1 - DesignBottomsFraction, 0, 0, 0}, Q = 0) "Its sump";
      Modelica.Fluid.Sources.MassFlowSource_T condensate(redeclare package Medium = Medium, nPorts = 1, use_m_flow_in = true, use_T_in = true, use_X_in = true) "Its condensed boil-up";
      Modelica.Fluid.Sources.MassFlowSource_T gas(redeclare package Medium = Medium, nPorts = 1, use_m_flow_in = true, use_T_in = true, use_X_in = true) "What is not condensed: out at I, else back into the reflux vessel";
      Internal.KvResistance toI(redeclare package Medium = Medium, Kv = 1000) "Its line to I (MSL's sources take one connection)";
      Internal.KvResistance back(redeclare package Medium = Medium, Kv = 1e-6 + 100*Modelica.Fluid.Utilities.regStep(back.dp, 1, 0, 100)) "A check valve: what I does not take into the reflux vessel";
      Modelica.Fluid.Sources.MassFlowSource_T down(redeclare package Medium = Medium, nPorts = 1, use_m_flow_in = true, use_T_in = true, use_X_in = true) "Its liquid down";
      Modelica.Fluid.Sources.MassFlowSource_T boilUp(redeclare package Medium = Medium, nPorts = 1, use_m_flow_in = true) "What its reboiler evaporates";
      Internal.PumpCurve pump(redeclare package Medium = Medium, n = Fabelica.Internal.lim(RefluxSpeed/100, 0, 1), dp0 = RefluxZeroFlowHead*1e5, k = (RefluxZeroFlowHead - RefluxNominalPressure)*1e5/RefluxNominalMassflow^2, k0 = 1e12) "Its reflux pump";
      Internal.KvResistance valve(redeclare package Medium = Medium, Kv = max(1e-6, RefluxKvs*Fabelica.Internal.lim(RefluxPosition/100, 0, 1))) "Its reflux valve";
      Internal.KvResistance cwIn(redeclare package Medium = Medium_CW, Kv = CoolingKvs);
      Modelica.Fluid.Vessels.ClosedVolume cooling(redeclare package Medium = Medium_CW, V = 0.5, nPorts = 2, use_portsData = false, use_HeatTransfer = true, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial) "Its condenser's cooling side";
      Modelica.Thermal.HeatTransfer.Sources.PrescribedHeatFlow toCooling;
      Internal.KvResistance stIn(redeclare package Medium = Medium_ST, Kv = HeatingKvs);
      Modelica.Fluid.Vessels.ClosedVolume steam(redeclare package Medium = Medium_ST, V = 0.5, nPorts = 2, use_portsData = false, use_HeatTransfer = true, T_start = 373.15, p_start = 3e5, energyDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial, massDynamics = Modelica.Fluid.Types.Dynamics.DynamicFreeInitial) "Its reboiler's heating side";
      Modelica.Thermal.HeatTransfer.Sources.PrescribedHeatFlow fromSteam;
    equation
      // (the column: each component in = in its vapour up + in its liquid down; its vapour as its liquid by its Sv, normalized)
      (Y, X_L) = Internal.columnSplit(cIn, Sv, V, L);
      connect(F, feed.ports[1]);
      connect(refluxVessel.N[1], D);
      connect(refluxVessel.N[2], pump.port_a);
      connect(pump.port_b, valve.port_a);
      connect(valve.port_b, reflux.ports[1]);
      connect(condensate.ports[1], refluxVessel.N[3]);
      condensate.m_flow_in = m_flow_condensed;
      condensate.T_in = T_top + 273.15;
      condensate.X_in = abs(Xtop)/sum(abs(Xtop));
      for i in 1:Medium.nX loop
        kappa[i] = min(1, max(0, (TS[i] - T_CW - MinTemperatureDifference)/max(1e-6, MinTemperatureDifference)));
      end for;
      gas.m_flow_in = m_flow_gas;
      gas.T_in = T_top + 273.15;
      gas.X_in = abs(Xgas)/sum(abs(Xgas));
      connect(gas.ports[1], toI.port_a);
      connect(toI.port_b, I);
      connect(toI.port_b, back.port_a);
      connect(back.port_b, refluxVessel.N[4]);
      connect(sump.N[1], B);
      connect(down.ports[1], sump.N[2]);
      down.m_flow_in = L;
      down.T_in = T_down + 273.15;
      down.X_in = abs(Xdown)/sum(abs(Xdown));
      connect(boilUp.ports[1], sump.N[3]);
      boilUp.m_flow_in = -V;
      connect(CoolingIn, cwIn.port_a);
      connect(cwIn.port_b, cooling.ports[1]);
      connect(cooling.ports[2], CoolingOut);
      toCooling.Q_flow = Q_Cond*1000;
      connect(toCooling.port, cooling.heatPort);
      connect(HeatingIn, stIn.port_a);
      connect(stIn.port_b, steam.ports[1]);
      connect(steam.ports[2], HeatingOut);
      fromSteam.Q_flow = -Q_Reb*1000;
      connect(fromSteam.port, steam.heatPort);
      connect(refluxVessel.M[1], RefluxVessel);
      connect(sump.M[1], Bottom);
      RefluxFlow.L = 0;
      RefluxFlow.p = TopPressure;
      RefluxFlow.T = refluxVessel.T;
      RefluxFlow.F = abs(R);
      RefluxFlow.D = Medium.density(Medium.setState_pTX(TopPressure*1e5, refluxVessel.T + 273.15, refluxVessel.X));
      RefluxFlow.H = 0;
      for i in 1:NumberOfMeasuringPoints loop
        Measurement[i].L = TrayLevel/1000;
        Measurement[i].p = TopPressure;
        Measurement[i].T = T_top + (T_down - T_top)*(MeasuringPointTrays[i] - 1)/max(1, Trays - 1);
        Measurement[i].F = 0;
        Measurement[i].D = Medium.density(Medium.setState_pTX(TopPressure*1e5, Measurement[i].T + 273.15, Xdown));
        Measurement[i].H = 0;
      end for;
      %s;
    end Column;
''' % icon(rect("{{-40, 100}, {40, -100}}", fill=W), line(dome(0, 100, 40, 15)), line([(-40, 70), (25, 70)]), line([(-25, 45), (40, 45)]), line([(-40, 20), (25, 20)]), line([(-25, -5), (40, -5)]), line([(-40, -30), (25, -30)]), line([(-25, -55), (40, -55)]),
           line([(-100, 0), (-40, 0)]), line([(40, 60), (100, 60)]), line([(40, -100), (100, -100)]), line([(60, 120), (60, 100), (100, 100), (100, 120)]), line([(0, 115), (0, 120), (10, 120)]), line([(-60, -120), (-60, -90), (-20, -90), (-20, -120)]),
           text("{{-40, -60}, {40, -90}}", None, VALUE, 'String(xD, format = ".2f")'), name("{{-150, 165}, {150, 130}}")))

# ---- the package -----------------------------------------------------------------------------
HEAD = '''package Fabelica "Library for virtual commissioning in seven fields: the plant\'s process parts (Process), heat losses, walls, radiators and rooms (Thermal), drives, controllers, interlocks and measurement chains (Automation), a station\'s moving parts in 3D (Handling), what sits at a microcontroller\'s pins (Electronics), the media of its nets (Media), signal connectors (Interfaces); units: bar, degC, %, m3/h, mm, kW, kg/s; on Modelica.Fluid and Modelica.Media, the medium of a net set by its NetMedium"
  package Interfaces "Signal connectors (the fluid and heat ones are Modelica.Fluid's and Modelica.Thermal's)"
    connector RealInput = input Real "Analog signal in" annotation(Icon(graphics = {Polygon(points = {{-75, 75}, {75, 0}, {-75, -75}, {-75, 75}}, lineColor = {37, 99, 235}, fillColor = {37, 99, 235}, fillPattern = FillPattern.Solid)}), __fabelica(placedWith = "start = 0, min = 0, max = 100"));
    connector RealOutput = output Real "Analog signal out" annotation(Icon(graphics = {Polygon(points = {{-75, 75}, {75, 0}, {-75, -75}, {-75, 75}}, lineColor = {37, 99, 235}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
    connector BooleanInput = input Boolean "Binary signal in" annotation(Icon(graphics = {Polygon(points = {{-75, 75}, {75, 0}, {-75, -75}, {-75, 75}}, lineColor = {124, 58, 237}, fillColor = {124, 58, 237}, fillPattern = FillPattern.Solid)}));
    connector BooleanOutput = output Boolean "Binary signal out" annotation(Icon(graphics = {Polygon(points = {{-75, 75}, {75, 0}, {-75, -75}, {-75, 75}}, lineColor = {124, 58, 237}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
    connector IntegerOutput = output Integer "Integer signal out (a step's number)" annotation(Icon(graphics = {Polygon(points = {{-75, 75}, {75, 0}, {-75, -75}, {-75, 75}}, lineColor = {14, 116, 144}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
    connector MeasureOut "A measuring point's values: level in m, pressure in bar, temperature in degC, mass flow in kg/s"
      output Real L(unit = "m") "Level";
      output Real p(unit = "bar") "Pressure";
      output Real T(unit = "degC") "Temperature";
      output Real F(unit = "kg/s") "Mass flow";
      output Real D(unit = "kg/m3") "Density";
      output Real H(unit = "m") "Height of its vessel (a pipe's: 0)";
      annotation(Icon(graphics = {Ellipse(extent = {{-100, 100}, {100, -100}}, lineColor = {37, 99, 235}, fillColor = {255, 255, 255}, fillPattern = FillPattern.Solid)}));
    end MeasureOut;
    connector MeasureIn "A measuring point's values, read"
      input Real L(unit = "m") "Level";
      input Real p(unit = "bar") "Pressure";
      input Real T(unit = "degC") "Temperature";
      input Real F(unit = "kg/s") "Mass flow";
      input Real D(unit = "kg/m3") "Density";
      input Real H(unit = "m") "Height of its vessel (a pipe's: 0)";
      annotation(Icon(graphics = {Ellipse(extent = {{-100, 100}, {100, -100}}, lineColor = {37, 99, 235}, fillColor = {37, 99, 235}, fillPattern = FillPattern.Solid)}));
    end MeasureIn;
  end Interfaces;

  package Internal "What the components are made of"
    constant Boolean CutDeadTimes = false "fabelica sets it for a linearization's compile: every DeadTime is cut open there (it gives what leaves one, lin__w, and reads what enters it, lin__z)";
    model KvResistance "A flow coefficient Kv in m3/h between two ports (VDI/VDE 2173): m_flow = Kv/3600*sqrt(rho*dp/100), regularized below 100 Pa; rho upstream"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater);
      input Real Kv(unit = "m3/h") "Flow coefficient";
    protected
      Real d = Modelica.Fluid.Utilities.regStep(dp, Medium.density(state_a), Medium.density(state_b), 100) "Density upstream (smooth through 0, as Modelica.Fluid's valves)";
    equation
      m_flow = Kv/3600*sqrt(d/100)*Modelica.Fluid.Utilities.regRoot(dp, 100);
      port_a.h_outflow = inStream(port_b.h_outflow);
      port_b.h_outflow = inStream(port_a.h_outflow);
    end KvResistance;

    function columnSplit "A column's steady split of each component between its vapour up and its liquid down: c = V*y + L*x, y = Sv*x/sigma with sigma = sum(Sv*x); sigma by bisection (h(sigma) = sum(Sv*c/(L*sigma + V*Sv)) - 1 falls), then Newton"
      input Real c[5] "Each component in";
      input Real Sv[5] "Each component's separation factor";
      input Real V "Vapour up";
      input Real L "Liquid down, above 0";
      output Real y[5] "The vapour's composition";
      output Real x[5] "The liquid's composition";
    protected
      Real lo = 0;
      Real hi = 2*max(Sv) + 1 "sigma lies between the smallest and the largest Sv";
      Real s = 0;
      Real h;
      Real dh;
    algorithm
      // ponytail: 50 halvings (sigma to 1e-15 of hi), unrolled; a few Newton steps for its derivatives
      for k in 1:50 loop
        s := (lo + hi)/2;
        h := sum(Sv[i]*c[i]/(L*s + V*Sv[i]) for i in 1:5) - 1;
        if h > 0 then
          lo := s;
        else
          hi := s;
        end if;
      end for;
      for k in 1:2 loop
        h := sum(Sv[i]*c[i]/(L*s + V*Sv[i]) for i in 1:5) - 1;
        dh := -sum(L*Sv[i]*c[i]/(L*s + V*Sv[i])^2 for i in 1:5);
        s := if dh < -1e-300 then s - h/dh else s;
      end for;
      y := {Sv[i]*c[i]/(L*s + V*Sv[i]) for i in 1:5};
      x := {c[i]*s/(L*s + V*Sv[i]) for i in 1:5};
    end columnSplit;

    function lim "x held between lo and hi; at a limit itself, or a solver's rounding past it (a drive settled at 100.00002 %), its slope from inside: a valve fully open can only close, a drive at full speed only slow down, as a linearization there should see it (min and max would give it none)"
      input Real x;
      input Real lo;
      input Real hi;
      output Real y;
    protected
      Real tol = 1e-4*(hi - lo) "Past a limit by less: still inside (y as far past it, harmless)";
    algorithm
      y := if x > hi + tol then hi elseif x < lo - tol then lo else x;
    end lim;

    function ramp "x held between 0 and 1, its corners rounded inside: 0 up to x = 0, 1 from x = 1, (x - 0.02)/0.96 from 0.04 to 0.96, a parabola between (once differentiable, without events: a function's relations make none). A self-acting valve's opening from what it feels: shut where it is to be shut, and it neither jumps nor chatters"
      input Real x;
      output Real y;
    algorithm
      y := if x <= 0 then 0 elseif x < 0.04 then x^2/0.0768 elseif x < 0.96 then (x - 0.02)/0.96 elseif x < 1 then 1 - (1 - x)^2/0.0768 else 1;
    end ramp;

    function segment "The segment of the rising points x that u lies in, x[i] to x[i + 1]: before the first point the first, after the last the last"
      input Real x[:];
      input Real u;
      output Integer i;
    algorithm
      i := 1;
      for k in 2:size(x, 1) - 1 loop
        if u >= x[k] then
          i := k;
        end if;
      end for;
    end segment;

    function shifted "A dead time's buffer one cycle on: u first, the oldest dropped; restart: all u"
      input Real b[:] "The buffer, newest first";
      input Real u "The newest";
      input Boolean restart "Fill it with u";
      output Real y[size(b, 1)];
    algorithm
      y[1] := u;
      for i in 2:size(b, 1) loop
        y[i] := if restart then u else b[i - 1];
      end for;
    end shifted;

    function last "An array's last element"
      input Real b[:];
      output Real y;
    algorithm
      y := b[size(b, 1)];
    end last;

    function stepAfter "A step chain's step after a cycle: k the step now (0: idle), t its transitions; a start enters step 1 from idle, a reset goes back to idle, the last step's transition to idle (done)"
      input Integer k;
      input Boolean t[:];
      input Boolean go "A start";
      input Boolean reset;
      output Integer next;
    algorithm
      next := k;
      if reset then
        next := 0;
      elseif go and k == 0 then
        next := 1;
      elseif k > 0 and k <= size(t, 1) then
        if t[k] then
          next := if k == size(t, 1) then 0 else k + 1;
        end if;
      end if;
    end stepAfter;

    function oneHot "n flags, the k-th set (none for k outside 1..n)"
      input Integer k;
      input Integer n;
      output Boolean y[n];
    algorithm
      for i in 1:n loop
        y[i] := i == k;
      end for;
    end oneHot;

    function rising "Whether a table's points rise (two alike: a step)"
      input Real x[:];
      output Boolean ok;
    algorithm
      ok := true;
      for i in 1:size(x, 1) - 1 loop
        ok := ok and x[i + 1] >= x[i];
      end for;
    end rising;
    function interpolate "A table's value at u: y over the rising points x; between two points linear, the point before (steps) or the nearer point; beyond the ends the end's value, or the end segment's line on"
      input Real x[:] "Points, rising";
      input Real y[:] "The value at each";
      input Real u;
      input Automation.Control.TableInterpolation interpolation;
      input Automation.Control.TableExtrapolation extrapolation;
      output Real v;
    protected
      Integer i "Its segment's start";
      Integer j "and end (a single point: the same)";
      Real w "Where u lies in it: 0 at its start, 1 at its end";
    algorithm
      i := segment(x, u);
      j := min(i + 1, size(x, 1));
      w := if x[j] - x[i] > 1e-12 then (u - x[i])/(x[j] - x[i]) elseif u >= x[i] then 1.0 else 0.0; // (a doubled point, a step: its value before it, its next value from it on)
      if w < 0 or w > 1 then
        w := if extrapolation == Automation.Control.TableExtrapolation.Linear then w else min(1.0, max(0.0, w));
        v := y[i] + w*(y[j] - y[i]);
      elseif interpolation == Automation.Control.TableInterpolation.Linear then
        v := y[i] + w*(y[j] - y[i]);
      elseif interpolation == Automation.Control.TableInterpolation.Previous then
        v := if w >= 1 then y[j] else y[i];
      else
        v := if w >= 0.5 then y[j] else y[i];
      end if;
    end interpolate;

    function interpolate2 "A table's value at (u1, u2): bilinear in its cell of the rising points x1 (its rows) and x2 (its columns); beyond its edges the edge's value, or the edge cell's surface on"
      input Real x1[:] "Points of its rows, rising";
      input Real x2[:] "Points of its columns, rising";
      input Real table[:, :] "The value at each pair";
      input Real u1;
      input Real u2;
      input Automation.Control.TableExtrapolation extrapolation;
      output Real v;
    protected
      Integer i1;
      Integer j1;
      Integer i2;
      Integer j2;
      Real w1;
      Real w2;
    algorithm
      i1 := segment(x1, u1);
      j1 := min(i1 + 1, size(x1, 1));
      i2 := segment(x2, u2);
      j2 := min(i2 + 1, size(x2, 1));
      w1 := if x1[j1] - x1[i1] > 1e-12 then (u1 - x1[i1])/(x1[j1] - x1[i1]) elseif u1 >= x1[i1] then 1.0 else 0.0;
      w2 := if x2[j2] - x2[i2] > 1e-12 then (u2 - x2[i2])/(x2[j2] - x2[i2]) elseif u2 >= x2[i2] then 1.0 else 0.0;
      if extrapolation == Automation.Control.TableExtrapolation.Hold then
        w1 := min(1.0, max(0.0, w1));
        w2 := min(1.0, max(0.0, w2));
      end if;
      v := (1 - w1)*((1 - w2)*table[i1, i2] + w2*table[i1, j2]) + w1*((1 - w2)*table[j1, i2] + w2*table[j1, j2]);
    end interpolate2;

    function kv "A valve's flow coefficient: Kvs by its characteristic at the position, Kv0 at least"
      input Process.Valves.ValveCharacteristic c;
      input Real position "0..100 %";
      input Real Kvs;
      input Real Kv0;
      input Real polygon[:, 2] "Points (position %, Kv % of Kvs): with Polygon";
      output Real Kv;
    protected
      Real x = lim(position/100, 0, 1);
      Real y "Polygon: its Kv at x, linear between its points, its ends' beyond them";
    algorithm
      y := interpolate(polygon[:, 1], polygon[:, 2], position, Automation.Control.TableInterpolation.Linear, Automation.Control.TableExtrapolation.Hold)/100;
      Kv := max(Kv0, Kvs*(if c == Process.Valves.ValveCharacteristic.Linear then x elseif c == Process.Valves.ValveCharacteristic.Quadratic then x*x elseif c == Process.Valves.ValveCharacteristic.Polygon then max(0, y) elseif x > 0.02 then 50^(x - 1) else x/0.02*50^(0.02 - 1)));
    end kv;

    model Vessel "Modelica.Fluid's OpenTank, standing or lying (a horizontal cylinder: its level from its volume), open to the ambient or closed over a gas cushion (a fixed amount of gas, isothermal: p*V constant)"
      import Modelica.Constants.pi;
      parameter Boolean horizontal = false "Lying: a horizontal cylinder";
      parameter Boolean closed = false "Closed: a gas cushion above the liquid";
      parameter Modelica.Units.SI.Volume V_total "Its volume";
      parameter Modelica.Units.SI.Length len "Its height (standing) or length (lying)";
      parameter Modelica.Units.SI.AbsolutePressure p_ambient "Ambient pressure (open)";
      parameter Modelica.Units.SI.AbsolutePressure p_gas_start = p_ambient "The cushion's pressure at the start (closed)";
      parameter Modelica.Units.SI.Height level_start "Its level at the start";
      final parameter Modelica.Units.SI.Length R = sqrt(V_total/(pi*len)) "Lying: its radius";
      final parameter Modelica.Units.SI.Height height = if horizontal then 2*R else len "Its inner height";
      Modelica.Units.SI.Height level(stateSelect = StateSelect.never, start = max(level_start, Modelica.Constants.eps)) "Level (from its volume: a lying one's solved for)";
      Modelica.Units.SI.Volume V(stateSelect = StateSelect.prefer, start = V_start) "Volume of the liquid";
      Modelica.Units.SI.AbsolutePressure p_gas "Pressure above the liquid: the cushion's, or the ambient";
      extends PartialReactingVessel(final fluidVolume = V, final fluidLevel = level, final fluidLevel_max = height, final vesselArea = if horizontal then 2*R*len else V_total/len, heatTransfer(surfaceAreas = {if horizontal then 2*R*len else V_total/len + 2*sqrt(V_total/len*pi)*level}), final initialize_p = false, final p_start = p_gas_start);
    protected
      parameter Real l0 = max(level_start, Modelica.Constants.eps);
      parameter Modelica.Units.SI.Volume V_start = if horizontal then len*(R^2*acos(1 - l0/R) - (R - l0)*sqrt(2*R*l0 - l0^2)) else V_total/len*l0;
      parameter Real pV = p_gas_start*(V_total - V_start) "Closed: its cushion's p*V";
    equation
      V = if horizontal then len*(R^2*acos(1 - level/R) - (R - level)*sqrt(2*R*level - level^2)) else V_total/len*level;
      p_gas = if closed then pV/max(V_total - V, 1e-3*V_total) else p_ambient;
      medium.p = p_gas;
      if Medium.singleState or energyDynamics == Modelica.Fluid.Types.Dynamics.SteadyState then
        Wb_flow = 0;
      else
        Wb_flow = -p_gas*der(V);
      end if;
      for i in 1:nPorts loop
        vessel_ps_static[i] = max(0, level - portsData_height[i])*system.g*medium.d + p_gas;
      end for;
    end Vessel;

    model CompressorCurve "A compressor's curve between two ports: the pump's (n^2*dp0 - k*m_flow^2, against the flow k0); the gas leaves at T_in*(p_b/p_a)^((kappa - 1)/kappa), polytropic"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Air.DryAirNasa);
      input Real n "Speed 0..1";
      parameter Real dp0 "Pressure rise at zero flow and full speed in Pa";
      input Real k "Fall of the pressure rise with the flow squared in Pa/(kg/s)^2";
      input Real k0 "Against the flow in Pa/(kg/s)^2";
      parameter Real kappa = 1.4 "Polytropic exponent";
      Real T_out(unit = "K") = Medium.temperature(state_a)*(max(port_b.p, 100)/max(port_a.p, 100))^((kappa - 1)/kappa) "Temperature it leaves at";
      Medium.ThermodynamicState state_out "Where it leaves (rumoca: a state of its own, not a call in a call)";
    equation
      -dp = n^2*dp0 - noEvent(if m_flow >= 0 then k else k0)*m_flow*abs(m_flow);
      port_a.h_outflow = inStream(port_b.h_outflow);
      state_out = Medium.setState_pTX(port_b.p, T_out, Medium.reference_X) "(ponytail: a mixture's composition its reference one here)";
      port_b.h_outflow = Medium.specificEnthalpy(state_out);
    end CompressorCurve;

    model TurbineCurve "A turbine between two ports: m_flow = C*sqrt(d_in*dp), its gas expanded polytropic, both from its operating point; against the flow kv0"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Air.DryAirNasa);
      parameter Real m_op "kg/h";
      parameter Real P_op "kW";
      parameter Real p_in_op "bar";
      parameter Real p_out_op "bar";
      parameter Real T_in_op "degC";
      parameter Real eta "%";
      parameter Real kv0 "m3/h";
      // (its operating point's values, an ideal gas's from its inlet's: rumoca works out no
      // medium's function of constants; its cp at the inlet's temperature)
      Real d_op = Medium.density(state_a)*p_in_op*1e5/max(port_a.p, 1)*Medium.temperature(state_a)/(T_in_op + 273.15) "Density at the operating point's inlet";
      Real e0 = 1 - P_op*1000/(m_op/3600*Medium.specificHeatCapacityCp(state_a)*(T_in_op + 273.15)) "1 - (T_out/T_in) at the operating point";
      Real e = noEvent(if e0 > 0 and e0 < 1 then log(max(e0, 1e-9))/log(p_out_op/p_in_op) else 0.4/1.4) "(n - 1)/n of its expansion (isentropic, air's, where the operating point says none)";
      Real C = m_op/3600/sqrt(d_op*(p_in_op - p_out_op)*1e5) "m_flow = C*sqrt(d_in*dp)";
      Medium.ThermodynamicState state_poly "Where a polytropic expansion ends (rumoca: a state of its own, not a call in a call)";
      Real h_poly = Medium.specificEnthalpy(state_poly);
      Real h_out = inStream(port_a.h_outflow) - eta/100*max(0, inStream(port_a.h_outflow) - h_poly) "Where it ends, its power taken";
      Real P = max(0, m_flow)*(inStream(port_a.h_outflow) - h_out)/1000 "Its power in kW";
      Medium.ThermodynamicState state_out "Where it leaves (rumoca: a state of its own, not a call in a call)";
      Real T_out = Medium.temperature(state_out) "Temperature it leaves at";
    equation
      m_flow = noEvent(if dp >= 0 then C*sqrt(Medium.density(state_a)) else kv0/3600*sqrt(1000/1e5))*Modelica.Fluid.Utilities.regRoot(dp, 100);
      port_a.h_outflow = inStream(port_b.h_outflow);
      port_b.h_outflow = h_out;
      state_out = Medium.setState_phX(port_b.p, h_out, Medium.reference_X);
      state_poly = Medium.setState_pTX(port_b.p, Medium.temperature(state_a)*(max(port_b.p, 100)/max(port_a.p, 100))^e, Medium.reference_X);
    end TurbineCurve;

    model PumpCurve "A pump's curve between two ports: pressure rise n^2*dp0 - k*m_flow^2; against the flow k0 (a Kv0 at 1000 kg/m3)"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater);
      input Real n "Speed 0..1";
      parameter Real dp0 "Pressure rise at zero flow and full speed in Pa";
      parameter Real k "Fall of the pressure rise with the flow squared in Pa/(kg/s)^2";
      parameter Real k0 "Against the flow in Pa/(kg/s)^2";
    equation
      -dp = n^2*dp0 - noEvent(if m_flow >= 0 then k else k0)*m_flow*abs(m_flow);
      port_a.h_outflow = inStream(port_b.h_outflow);
      port_b.h_outflow = inStream(port_a.h_outflow);
    end PumpCurve;

    model DisplacementCurve "A positive displacement pump between two ports: the mass flow n*m0, less its slip, the pressure rise over r"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater);
      input Real n "Speed -1..1";
      parameter Real m0 "Mass flow at full speed against no pressure in kg/s";
      parameter Real r "Slip: pressure rise per mass flow it takes, in Pa/(kg/s)";
    equation
      m_flow = n*m0 + dp/r;
      port_a.h_outflow = inStream(port_b.h_outflow);
      port_b.h_outflow = inStream(port_a.h_outflow);
    end DisplacementCurve;

    model DryOutlet "A tank's port: fluid in freely, out only as far as open says (0..1)"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater);
      parameter Real k = 0.1 "Mass flow per pressure difference, fully open, in kg/(s.Pa)";
      input Real open "How far out: 0..1";
    equation
      // (a: outside, b: the vessel; dp > 0 is fluid going in)
      m_flow = k*dp*noEvent(if dp > 0 then 1 else open);
      port_a.h_outflow = inStream(port_b.h_outflow);
      port_b.h_outflow = inStream(port_a.h_outflow);
    end DryOutlet;
    model HeatExchangerChannel "One side of a discretized heat exchanger: N ideally mixed cells in a row from port_a to port_b, each a share V/N of its holdup, upwind either way; the flow by a flow coefficient Kv (as KvResistance); heat Q_flow[i] into cell i, as its exchange with the other side reckons it from Tm[i], the mean of what flows in and out (second order along the plate)"
      extends Modelica.Fluid.Interfaces.PartialTwoPortTransport(redeclare replaceable package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater);
      parameter Integer N(min = 1) = 20 "Number of cells";
      parameter Modelica.Units.SI.Volume V "Its holdup";
      parameter Modelica.Units.SI.Temperature T_start "Temperature at the start";
      input Real Kv(unit = "m3/h") "Flow coefficient";
      input Modelica.Units.SI.HeatFlowRate Q_flow[N] "Heat into each cell";
      input Real G(unit = "W/K") "A cell's heat conductance to the other side";
      Modelica.Units.SI.SpecificEnthalpy h[N](each start = h_start) "Specific enthalpy of each cell, what leaves it (the states, free: a snapshot restores them)";
      Modelica.Units.SI.Temperature Tn[N + 1] "Temperatures from port_a to port_b: what comes in at port_a, then what leaves each cell";
      Modelica.Units.SI.Temperature Tm[N] "Mean temperature of each cell: of what flows in and what flows out";
      Real inflow = (m_flow*cp)^2/sqrt((m_flow*cp)^4 + G^4 + 1e-12) "How much of what flows in counts in a cell's mean temperature: 1 where its heat capacity flow is well above G (second order along the plate), falling with the square of m_flow cp/G where it is not, 0 at a standstill. The outlets of a cell and of the one beside it then never cross, in counter or parallel flow (with the plain mean a cell's does from G = 2 m_flow cp on: 8 degC from water of 80 against 20 degC), and what stands before an inlet does not come in; for a slow flow, what flows in counts from the side it comes from only (blended within a tenth of the flow whose m_flow cp is G)";
    protected
      parameter Modelica.Units.SI.SpecificEnthalpy h_start = Medium.specificEnthalpy_pTX(Medium.p_default, T_start, Medium.X_default);
      parameter Modelica.Units.SI.Mass m = V/N*Medium.density_pTX(Medium.p_default, T_start, Medium.X_default) "Mass in a cell";
      Real d = Modelica.Fluid.Utilities.regStep(dp, Medium.density(state_a), Medium.density(state_b), 100) "Density upstream";
      Modelica.Units.SI.SpecificHeatCapacity cp = Medium.specificHeatCapacityCp(state_a) "Its heat capacity (steam's is half of water's)";
      Modelica.Units.SI.SpecificEnthalpy ha[N] "What flows into each cell from the port_a side";
      Modelica.Units.SI.SpecificEnthalpy hb[N] "What flows into each cell from the port_b side";
    equation
      m_flow = Kv/3600*sqrt(d/100)*Modelica.Fluid.Utilities.regRoot(dp, 100);
      port_a.h_outflow = h[1];
      port_b.h_outflow = h[N];
      ha[1] = inStream(port_a.h_outflow);
      hb[N] = inStream(port_b.h_outflow);
      for i in 2:N loop
        ha[i] = h[i - 1];
        hb[i - 1] = h[i];
      end for;
      Tn[1] = Medium.temperature_phX(port_a.p, ha[1], Medium.X_default);
      for i in 1:N loop
        Tn[i + 1] = Medium.temperature_phX(port_a.p, h[i], Medium.X_default);
        Tm[i] = Medium.temperature_phX(port_a.p, h[i] + inflow*(Modelica.Fluid.Utilities.regStep(m_flow, ha[i], hb[i], 0.1*max(G, 1e-3)/cp) - h[i])/2, Medium.X_default);
        m*der(h[i]) = noEvent(max(m_flow, 0))*(ha[i] - h[i]) + noEvent(max(-m_flow, 0))*(hb[i] - h[i]) + Q_flow[i];
      end for;
    end HeatExchangerChannel;
  end Internal;
'''
MEDIA = '\n  package Media "Media of the library\'s nets beside the MSL\'s: a liquid mixture, a thermal oil, refrigerants (R134a, R410A)"\n    package LiquidMixture "Liquid mixture of the components A, B, C, D and I (inert), for the reactor and the column: one density and one heat capacity for all (LiquidDensity, CpLiquid); its mass fractions X in the order A, B, C, D, I"\n      extends Modelica.Media.Interfaces.PartialMixtureMedium(mediumName = "LiquidMixture", substanceNames = {"A", "B", "C", "D", "I"}, singleState = true, reducedX = false, fixedX = false,\n        reference_X = {0, 0, 0, 0, 1}, ThermoStates = Modelica.Media.Interfaces.Choices.IndependentVariables.pTX,\n        Temperature(min = 200, max = 600, start = 293.15, nominal = 300), AbsolutePressure(start = 1e5, nominal = 1e5));\n      constant Real LiquidDensity(unit = "kg/m3") = 997.337 "Density of the liquid";\n      constant Real CpLiquid(unit = "J/(kg.K)") = 4180 "Specific heat capacity of the liquid (4.18 kJ/(kg.K))";\n      constant Real T0(unit = "K") = 273.15 "Where its enthalpy is 0";\n      redeclare record extends ThermodynamicState "Pressure, temperature, mass fractions"\n        AbsolutePressure p;\n        Temperature T;\n        MassFraction X[nX];\n      end ThermodynamicState;\n      redeclare model extends BaseProperties(final standardOrderComponents = true, p(stateSelect = if preferredMediumStates then StateSelect.prefer else StateSelect.default), T(stateSelect = if preferredMediumStates then StateSelect.prefer else StateSelect.default), Xi(each stateSelect = if preferredMediumStates then StateSelect.prefer else StateSelect.default)) "(its states p, T, Xi, as the MSL asks of a medium: else the start values of a volume are lost)"\n      equation\n        d = LiquidDensity;\n        h = CpLiquid*(T - T0);\n        u = h;\n        R_s = 0;\n        MM = 0.018;\n        state.p = p;\n        state.T = T;\n        state.X = X;\n      end BaseProperties;\n      redeclare function extends setState_pTX\n      algorithm\n        state := ThermodynamicState(p = p, T = T, X = X);\n      end setState_pTX;\n      redeclare function extends setState_phX\n      algorithm\n        state := ThermodynamicState(p = p, T = T0 + h/CpLiquid, X = X);\n      end setState_phX;\n      redeclare function extends setState_psX\n      algorithm\n        state := ThermodynamicState(p = p, T = T0*exp(s/CpLiquid), X = X);\n      end setState_psX;\n      redeclare function extends setState_dTX\n      algorithm\n        state := ThermodynamicState(p = 1e5, T = T, X = X);\n      end setState_dTX;\n      redeclare function extends density\n      algorithm\n        d := LiquidDensity;\n      end density;\n      redeclare function extends temperature\n      algorithm\n        T := state.T;\n      end temperature;\n      redeclare function extends pressure\n      algorithm\n        p := state.p;\n      end pressure;\n      redeclare function extends specificEnthalpy\n      algorithm\n        h := CpLiquid*(state.T - T0);\n      end specificEnthalpy;\n      redeclare function extends specificInternalEnergy\n      algorithm\n        u := CpLiquid*(state.T - T0);\n      end specificInternalEnergy;\n      redeclare function extends specificHeatCapacityCp\n      algorithm\n        cp := CpLiquid;\n      end specificHeatCapacityCp;\n      redeclare function extends specificHeatCapacityCv\n      algorithm\n        cv := CpLiquid;\n      end specificHeatCapacityCv;\n      redeclare function extends dynamicViscosity\n      algorithm\n        eta := 1e-3;\n      end dynamicViscosity;\n      redeclare function extends thermalConductivity\n      algorithm\n        lambda := 0.6;\n      end thermalConductivity;\n    end LiquidMixture;\n    package ThermalOil "Thermal oil, incompressible, of constant properties (a mineral heat transfer oil near 50 degC)"\n      constant Real CpOil(unit = "J/(kg.K)") = 2200 "Specific heat capacity";\n      constant Real DensityOil(unit = "kg/m3") = 870 "Density";\n      constant Real ViscosityOil(unit = "Pa.s") = 0.02 "Dynamic viscosity";\n      final constant Modelica.Media.Interfaces.Types.Basic.FluidConstants[1] oilConstants(each chemicalFormula = "", each structureFormula = "", each casRegistryNumber = "", each iupacName = "thermal oil", each molarMass = 0.3);\n      extends Modelica.Media.Interfaces.PartialSimpleMedium(mediumName = "ThermalOil", cp_const = CpOil, cv_const = CpOil, d_const = DensityOil, eta_const = ViscosityOil, lambda_const = 0.13, a_const = 1400, T_min = 253.15, T_max = 593.15, T0 = 273.15, MM_const = 0.3, fluidConstants = oilConstants);\n    end ThermalOil;\n  end Media;\n'
def reacting_vessel():
    """Modelica.Fluid.Vessels.BaseClasses.PartialLumpedVessel (MSL 4.1.0, BSD-3-Clause) with a source
    term in its substance balances: what a reaction makes of its components (mXi_source)."""
    import os, re
    msl = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src-tauri", "msl", "Modelica 4.1.0", "Fluid", "Vessels.mo")
    src = open(msl).read()
    i = src.index("      partial model PartialLumpedVessel"); j = src.index("      end PartialLumpedVessel;", i)
    body = src[i:j]
    body = body[:body.rindex("       annotation (")]  # (its documentation)
    body = body.replace("partial model PartialLumpedVessel", "partial model PartialReactingVessel", 1)
    body = body.replace('"Lumped volume with a vector of fluid ports and replaceable heat transfer model"', '"Modelica.Fluid\'s PartialLumpedVessel (MSL 4.1.0, BSD-3-Clause, copied by scripts/library.py) with a source in its substance balances: a reaction\'s (mXi_source)"', 1)
    body = re.sub(r"(?<![.\w])VesselFluidPorts_b\b", "Modelica.Fluid.Vessels.BaseClasses.VesselFluidPorts_b", body)
    body = re.sub(r"(?<![.\w])Utilities\.", "Modelica.Fluid.Utilities.", body)
    body = re.sub(r"(?<![.\w])SI\.", "Modelica.Units.SI.", body)
    body = body.replace("        mbXi_flow = sum_ports_mXi_flow;", "        mbXi_flow = sum_ports_mXi_flow + mXi_source;", 1)
    body = body.replace("        Medium.MassFlowRate[Medium.nXi] sum_ports_mXi_flow", "        input Medium.MassFlowRate[Medium.nXi] mXi_source \"Substance sources: a reaction\'s\";\n        Medium.MassFlowRate[Medium.nXi] sum_ports_mXi_flow", 1)
    # A port above the level takes in only from system.dp_small over its static pressure. With none
    # across it (a feed at the tank's ambient), the MSL's s is the solver's noise, of the sign each
    # branch turns: blocked, s > 0 (in); in, s = m_flow < 0 (blocked), no event iteration settles.
    old = "            s[i] = (ports[i].p - vessel_ps_static[i])/Medium.p_default*(portsData_height[i] - fluidLevel);"
    assert old in body
    body = body.replace(old, old.replace("vessel_ps_static[i])", "vessel_ps_static[i] - system.dp_small)"), 1)
    # A port at the tank's top takes in whatever its s is. There the relation s > 0 decides nothing,
    # but a resting flow's noise (1e-13 kg/s through a shut valve) turns it at every step, a state
    # event each (rumoca takes any change of sign): an equation of its own keeps it out of that
    # port's, so only a port between the level and the top watches it.
    old = "          inFlow[i]      = not regularFlow[i] and (s[i] > 0 or portsData_height[i] >= fluidLevel_max);"
    assert old in body
    body = body.replace(old, "          if portsData_height[i] >= fluidLevel_max then\n            inFlow[i] = not regularFlow[i];\n          else\n            inFlow[i] = not regularFlow[i] and s[i] > 0;\n          end if;", 1)
    # A blocked port (above the level, nothing coming in) of the MSL lets nothing through: behind it
    # a line that ends at a shut valve has no pressure then, and s, of it, turns at every step while
    # the level moves (a tank filling with such a line above its level stood still). A conductance
    # holds that line at the port's pressure: 1e-10 kg/(s.Pa) in (a shut valve's 1e-13 kg/s of noise
    # a thousandth of a pascal, far below dp_small: s stays below 0), 1e-14 out (where a pump pulls
    # at the port, a bar lets out milligrams an hour).
    old = "            ports[i].m_flow = 0;"
    assert body.count(old) == 1
    body = body.replace(old, "            ports[i].m_flow = noEvent(if ports[i].p > vessel_ps_static[i] then 1e-10 else 1e-14)*(ports[i].p - vessel_ps_static[i]);", 1)
    # (indented as Internal's classes)
    return "\n".join(l[2:] if l.startswith("  ") else l for l in body.splitlines()) + "\n    end PartialReactingVessel;\n\n"
# Refrigeration ----------------------------------------------------------------------------------
# Refrigerants (Fabelica.Media.R134a, R410A) and the parts of a heat pump's or chiller's cycle: an evaporator
# and a condenser in cells, a displacement compressor, superheat and subcooling indicators; its
# expansion valve a Valves.ControlValve.
# The medium's fits (scripts/r134a_fit.py, to CoolProp's R134a; t in degC, p in bar, kJ/kg, kJ/(kg.K)):
# psat = exp(A - B/(T + C)); saturated liquid and vapour cubic in t; superheated vapour: T - Tsat,
# s - s'', ln(d/d'') over dh = h - h'' and L = ln p, sum of c[4i + j]*dh^(i + 1)*L^j (i < 3, j < 4);
# h - h'' over ds = s - s'' alike.
R134A = {'A': 9.97386756998, 'B': 2185.31574521, 'C': -27.6251173628,
    'hl': [200.0183368, 1.340865691, 0.001282383969, 1.117044642e-05],
    'hv': [398.5756987, 0.5872413143, -0.0009852784454, -1.679186767e-05],
    'sl': [1.000038203, 0.0048836721, -4.588920278e-06, 3.830540899e-08],
    'sv': [1.727040008, -0.0005523812511, 6.709840513e-06, -7.236193075e-08],
    'dl': [1294.602246, -3.27913549, -0.006521683691, -9.938714009e-05],
    'lndv': [2.66927314, 0.03496464768, -0.0001244760716, 7.007544179e-07],
    'lnmul': [-8.230285777, -0.01277593263, 1.945582674e-05, -3.311166934e-07],
    'muv': [10.73346719, 0.03577230297, 5.880952202e-06, 3.170517215e-06],
    'muvs': [4.069324529e-08],
    'vT': [1.285528498, -0.1770655788, 0.04499853374, -0.01816558794, -0.001329807623, 0.001848704555, -0.0008195238332, 0.0002343852573, 8.538519132e-07, -9.630267461e-06, 5.203961869e-06, -1.320705629e-06],
    'vs': [0.00401875014, -0.0002738533512, -6.831722961e-05, 1.405884325e-05, -9.140095772e-06, 4.876006551e-07, 1.351501674e-06, -3.062702173e-07, 1.950631651e-08, 4.731737341e-09, -9.825202334e-09, 2.245358568e-09],
    'vd': [-0.005479503433, -0.001540915632, 0.001573065282, -0.0004557584185, 1.498650434e-05, 3.794250061e-05, -3.240959387e-05, 8.101198459e-06, -4.84872003e-09, -2.686389197e-07, 2.217196436e-07, -5.286560242e-08],
    'vh': [248.6792797, 15.53686332, 7.089782219, -0.7787616044, 150.4052579, 22.76135922, -17.37517397, 2.776578995, 40.32494055, -0.7934830478, 2.548438089, 0.4122366742],
}
# R410A's (as a pure fluid: CoolProp's pseudo-pure equation of state, Lemmon; its glide is 0.1 K)
R410A = {'A': 10.5930258333, 'B': 2268.03949572, 'C': -6.76725541758,
    'hl': [200.0453753, 1.501389041, 0.002263785209, 4.319569706e-05],
    'hv': [421.3184094, 0.3319126736, -0.003130334152, -6.901208618e-05],
    'sl': [1.000125332, 0.005435557629, -2.731309025e-06, 1.275545966e-07],
    'sv': [1.81037745, -0.001866305936, 4.458993201e-06, -2.252192649e-07],
    'dl': [1169.579816, -3.854205477, -0.01260413021, -0.0003261323942],
    'lndv': [3.421087632, 0.0320116116, -8.643586367e-05, 1.193529841e-06],
    'lnmul': [-8.711835655, -0.01240253045, -1.103105456e-05, -3.001269012e-07],
    'muv': [12.05273586, 0.05158925247, 0.0001206136692, 1.519943771e-05],
    'muvs': [4.030813771e-08],
    'vT': [1.953176227, -1.199359789, 0.506644575, -0.08350299612, -0.01229017125, 0.02013087065, -0.008752127556, 0.00125860392, 7.551736922e-05, -0.000130516119, 5.739751697e-05, -7.937451308e-06],
    'vs': [0.004494526732, -0.0003731029216, -3.621480945e-05, 7.669921169e-06, -1.421809923e-05, 6.029317376e-06, -1.083592119e-06, 9.397938367e-08, 4.348271997e-08, -3.160867303e-08, 6.565470817e-09, -3.872176238e-10],
    'vd': [0.001425624242, -0.01202489231, 0.006099709103, -0.001007121347, -0.0001337403631, 0.0002303008891, -0.0001090646771, 1.648380329e-05, 1.035222259e-06, -1.572914827e-06, 7.313280457e-07, -1.075022132e-07],
    'vh': [220.2653045, 21.20775874, 2.74368599, -0.05147834443, 292.6870796, -240.4218345, 105.1686101, -15.6732064, -409.4163152, 742.2091253, -326.304416, 45.72048202],
}
def horner(cs, x):
    s = g(cs[-1])
    for v in reversed(cs[:-1]):
        s = "%s + %s*(%s)" % (g(v), x, s)
    return s
def poly1(name, desc, cs, scale=""):
    return '''      function %s "%s"
        input Real t "Saturation temperature in degC";
        output Real y;
      algorithm
        y := %s(%s);
      end %s;
''' % (name, desc, scale, horner(cs, "t"), name)
def poly2(name, desc, cs, x, deriv=False, lo=0.5, hi=30):
    """sum c[4i + j]*x^(i + 1)*L^j; past x = 100 straight on (the fits end at 80), L held to lo..hi bar"""
    P = [horner(cs[4*i:4*i + 4], "L") for i in range(3)]
    f = "%s*(%s + %s*(%s + %s*(%s)))" % ("X", P[0], "X", P[1], "X", P[2])
    df = "%s + 2*X*(%s) + 3*X^2*(%s)" % (P[0], P[1], P[2])
    return '''      function %s "%s"
        input Real %s;
        input Real Lp "ln(p/bar)";
        output Real y;
      protected
        Real L = min(max(Lp, %s), %s);
        Real X = min(%s, 100);
      algorithm
        y := %s;
      end %s;
''' % (name, desc, x, g(math.log(lo)), g(math.log(hi)), x, df if deriv else "%s + (%s - X)*(%s)" % (f, x, df), name)
def refrigerant(R, lo=0.5, hi=30, tlo=-40, thi=80):
    """A refrigerant's medium package from its fits (R134a's text: R410A's is R134a's with its own names, see below)"""
    P2 = lambda *a, **k: poly2(*a, lo=lo, hi=hi, **k)
    return ('''    package R134a "R134a (1,1,1,2-tetrafluoroethane), simplified for refrigeration cycles: saturation after Antoine, saturated liquid and vapour cubic in the saturation temperature, the superheated vapour's temperature, entropy and density over its enthalpy above the dew line and ln p; fitted to the reference equation of state (Tillner-Roth and Baehr, CoolProp) from -25 to 65 degC (0.9 to 19 bar) and up to 80 kJ/kg above the dew line, within 0.3 %% in pressure and 0.15 kJ/kg in enthalpy; its viscosity fitted to the reference correlation (Huber, Laesecke and Perkins, as CoolProp has it): at saturation within 0.3 %%, the superheated vapour's within 1 %%, the liquid's subcooled by up to 30 K at up to 18 bar (the saturated liquid's at its temperature) within 2 %%, some 3 %% beyond (scripts/r134a_fit.py --check); the liquid's enthalpy that of the saturated liquid at its temperature; IIR reference (h' = 200 kJ/kg, s' = 1 kJ/(kg.K) at 0 degC); states p and h"
      extends Modelica.Media.Interfaces.PartialTwoPhaseMedium(mediumName = "R134a", substanceNames = {"R134a"}, singleState = false, onePhase = false, smoothModel = true,
        ThermoStates = Modelica.Media.Interfaces.Choices.IndependentVariables.ph, fluidConstants = r134aConstants, h_default = 4e5,
        SpecificEnthalpy(start = 4e5, nominal = 4e5), AbsolutePressure(start = 3e5, nominal = 1e6), Temperature(start = 273.15, nominal = 300), Density(start = 10, nominal = 100));
      constant Modelica.Media.Interfaces.Types.TwoPhase.FluidConstants[1] r134aConstants(each chemicalFormula = "CF3CH2F", each structureFormula = "1,1,1,2-tetrafluoroethane", each iupacName = "tetrafluoroethane", each casRegistryNumber = "811-97-2",
        each molarMass = 0.102032, each criticalMolarVolume = 0.102032/511.9, each criticalTemperature = 374.21, each criticalPressure = 4.0593e6, each triplePointTemperature = 169.85, each triplePointPressure = 389.56,
        each meltingPoint = 172.15, each normalBoilingPoint = 247.076, each acentricFactor = 0.32684, each dipoleMoment = 1.99, each hasCriticalData = true);
      constant Real compressibility(unit = "1/Pa") = 3e-9 "Of the liquid (its density otherwise that of the saturated liquid at its temperature)";
      redeclare record extends ThermodynamicState "Pressure and specific enthalpy"
        AbsolutePressure p "Pressure";
        SpecificEnthalpy h "Specific enthalpy";
      end ThermodynamicState;
      redeclare model extends BaseProperties(p(stateSelect = if preferredMediumStates then StateSelect.prefer else StateSelect.default), h(stateSelect = if preferredMediumStates then StateSelect.prefer else StateSelect.default)) "(what Modelica.Fluid's sources and volumes ask of a medium: a net of R134a may end in a PressureBoundary or FlowBoundary)"
      equation
        T = T_ph(p, h);
        d = d_ph(p, h);
        u = h - p/d;
        MM = 0.102032;
        R_s = Modelica.Constants.R/MM;
        state.p = p;
        state.h = h;
        // (state.phase, which nothing here reads, is left unset: with `state.phase = 0` rumoca does not
        // come back from a model with a pipe on this medium, checked 2026-11-18)
        sat.psat = p;
        sat.Tsat = tsat(p);
      end BaseProperties;
      function tsat "Saturation temperature in K at p in Pa (Antoine)"
        input Real p;
        output Real T;
      algorithm
        T := %s/(%s - log(max(p, 1e3)/1e5)) - (%s);
      end tsat;
''' % (g(R['B']), g(R['A']), g(R['C'])) + poly1("hl", "Saturated liquid's specific enthalpy in J/kg", R['hl'], "1e3*") + poly1("hv", "Saturated vapour's specific enthalpy in J/kg", R['hv'], "1e3*") \
  + poly1("sl", "Saturated liquid's specific entropy in J/(kg.K)", R['sl'], "1e3*") + poly1("sv", "Saturated vapour's specific entropy in J/(kg.K)", R['sv'], "1e3*") \
  + poly1("dl", "Saturated liquid's density in kg/m3", R['dl']) + poly1("dv", "Saturated vapour's density in kg/m3", R['lndv'], "exp") \
  + poly1("mul", "Saturated liquid's dynamic viscosity in Pa.s", R['lnmul'], "exp") + poly1("muv", "Saturated vapour's dynamic viscosity in Pa.s", R['muv'], "1e-6*") \
  + P2("vT", "Superheated vapour: T - Tsat in K", R['vT'], "dh") + P2("vTdh", "Its derivative by dh", R['vT'], "dh", deriv=True) \
  + P2("vs", "Superheated vapour: s - s'' in kJ/(kg.K)", R['vs'], "dh") + P2("vd", "Superheated vapour: ln(d/d'')", R['vd'], "dh") + P2("vh", "Superheated vapour: h - h'' in kJ/kg at s - s'' = ds", R['vh'], "ds") + '''      function tl "The liquid's temperature in degC at its specific enthalpy h (the saturated liquid's at it; Newton, 3 steps)"
        input Real h;
        output Real t;
      algorithm
        t := (h/1e3 - %s)/%s;
        for k in 1:3 loop
          t := t - (hl(t) - h)/(1e3*(%s + t*(%s + t*%s)));
        end for;
      end tl;
      function T_ph "Temperature in K"
        input Real p;
        input Real h;
        output Real T;
      protected
        Real ts = tsat(p) - 273.15;
        Real hv_ = hv(ts);
      algorithm
        T := 273.15 + (if h < hl(ts) then tl(h) elseif h <= hv_ then ts else ts + vT((h - hv_)/1e3, log(p/1e5)));
      end T_ph;
      function d_ph "Density in kg/m3"
        input Real p;
        input Real h;
        output Real d;
      protected
        Real ts = tsat(p) - 273.15;
        Real hl_ = hl(ts);
        Real hv_ = hv(ts);
        Real t;
      algorithm
        if h < hl_ then
          t := tl(h);
          d := dl(t)*(1 + compressibility*(p - 1e5*exp(%s - %s/(t + 273.15 + (%s)))));
        elseif h <= hv_ then
          d := 1/((h - hl_)/(hv_ - hl_)/dv(ts) + (hv_ - h)/(hv_ - hl_)/dl(ts));
        else
          d := dv(ts)*exp(vd((h - hv_)/1e3, log(p/1e5)));
        end if;
      end d_ph;
      function s_ph "Specific entropy in J/(kg.K)"
        input Real p;
        input Real h;
        output Real s;
      protected
        Real ts = tsat(p) - 273.15;
        Real hl_ = hl(ts);
        Real hv_ = hv(ts);
      algorithm
        s := if h < hl_ then sl(tl(h)) elseif h <= hv_ then sl(ts) + (h - hl_)/(hv_ - hl_)*(sv(ts) - sl(ts)) else sv(ts) + 1e3*vs((h - hv_)/1e3, log(p/1e5));
      end s_ph;
      function h_ps "Specific enthalpy in J/kg at p and s (below the bubble line: along the saturation temperature)"
        input Real p;
        input Real s;
        output Real h;
      protected
        Real ts = tsat(p) - 273.15;
        Real sl_ = sl(ts);
        Real sv_ = sv(ts);
      algorithm
        h := if s > sv_ then hv(ts) + 1e3*vh((s - sv_)/1e3, log(p/1e5)) elseif s >= sl_ then hl(ts) + (s - sl_)/(sv_ - sl_)*(hv(ts) - hl(ts)) else hl(ts) + (ts + 273.15)*(s - sl_);
      end h_ps;
      function h_pT "Specific enthalpy in J/kg at p and T: liquid at and below the saturation temperature, vapour above (Newton, 6 steps)"
        input Real p;
        input Real T;
        output Real h;
      protected
        Real ts = tsat(p) - 273.15;
        Real L = log(p/1e5);
        Real dh = T - 273.15 - ts;
      algorithm
        if dh <= 0 then
          h := hl(T - 273.15);
        else
          for k in 1:6 loop
            dh := dh - (vT(dh, L) - (T - 273.15 - ts))/vTdh(dh, L);
          end for;
          h := hv(ts) + 1e3*dh;
        end if;
      end h_pT;
      redeclare function extends setState_phX
      algorithm
        state := ThermodynamicState(phase = phase, p = p, h = h);
      end setState_phX;
      redeclare function extends setState_pTX
      algorithm
        state := ThermodynamicState(phase = phase, p = p, h = h_pT(p, T));
      end setState_pTX;
      redeclare function extends setState_psX
      algorithm
        state := ThermodynamicState(phase = phase, p = p, h = h_ps(p, s));
      end setState_psX;
      redeclare function extends pressure
      algorithm
        p := state.p;
      end pressure;
      redeclare function extends specificEnthalpy
      algorithm
        h := state.h;
      end specificEnthalpy;
      redeclare function extends temperature
      algorithm
        T := T_ph(state.p, state.h);
      end temperature;
      redeclare function extends density
      algorithm
        d := d_ph(state.p, state.h);
      end density;
      redeclare function extends specificEntropy
      algorithm
        s := s_ph(state.p, state.h);
      end specificEntropy;
      redeclare function extends specificInternalEnergy
      algorithm
        u := state.h - state.p/d_ph(state.p, state.h);
      end specificInternalEnergy;
      redeclare function extends isentropicEnthalpy
      algorithm
        h_is := h_ps(p_downstream, s_ph(refState.p, refState.h));
      end isentropicEnthalpy;
      redeclare function extends density_derp_h "(central differences)"
      algorithm
        ddph := (d_ph(1.0001*state.p, state.h) - d_ph(0.9999*state.p, state.h))/(2e-4*state.p);
      end density_derp_h;
      redeclare function extends density_derh_p "(central differences)"
      algorithm
        ddhp := (d_ph(state.p, state.h + 10) - d_ph(state.p, state.h - 10))/20;
      end density_derh_p;
      redeclare function extends dynamicViscosity "(the liquid's: the saturated liquid's at its temperature; the vapour's: the saturated vapour's at its pressure and 0.04 uPa.s more for each K above it; wet vapour by its quality, after McAdams)"
      protected
        Real ts "Saturation temperature in degC";
        Real hl_;
        Real hv_;
        Real x "Quality";
      algorithm
        // (set here, not where they are declared: rumoca reads `state` there as the partial medium's)
        ts := tsat(state.p) - 273.15;
        hl_ := hl(ts);
        hv_ := hv(ts);
        x := min(max((state.h - hl_)/(hv_ - hl_), 0), 1);
        // (within their fits' range: a solver's trial far outside it would find any viscosity)
        eta := 1/(x/(muv(min(max(ts, @tlo), @thi)) + @muvs*min(max(T_ph(state.p, state.h) - 273.15 - ts, 0), 150)) + (1 - x)/mul(min(max(if state.h < hl_ then tl(state.h) else ts, @tlo), @thi)));
      end dynamicViscosity;
      redeclare function extends specificHeatCapacityCp "(central differences; wet vapour, whose temperature its heat does not change: 1e6 J/(kg.K))"
      algorithm
        cp := 1000/max(T_ph(state.p, state.h + 500) - T_ph(state.p, state.h - 500), 1e-3);
      end specificHeatCapacityCp;
      redeclare function extends saturationTemperature
      algorithm
        T := tsat(p);
      end saturationTemperature;
      redeclare function extends saturationPressure
      algorithm
        p := 1e5*exp(%s - %s/(T + (%s)));
      end saturationPressure;
      redeclare function extends bubbleEnthalpy
      algorithm
        hl := Fabelica.Media.R134a.hl(sat.Tsat - 273.15);
      end bubbleEnthalpy;
      redeclare function extends dewEnthalpy
      algorithm
        hv := Fabelica.Media.R134a.hv(sat.Tsat - 273.15);
      end dewEnthalpy;
      redeclare function extends bubbleEntropy
      algorithm
        sl := Fabelica.Media.R134a.sl(sat.Tsat - 273.15);
      end bubbleEntropy;
      redeclare function extends dewEntropy
      algorithm
        sv := Fabelica.Media.R134a.sv(sat.Tsat - 273.15);
      end dewEntropy;
      redeclare function extends bubbleDensity
      algorithm
        dl := Fabelica.Media.R134a.dl(sat.Tsat - 273.15);
      end bubbleDensity;
      redeclare function extends dewDensity
      algorithm
        dv := Fabelica.Media.R134a.dv(sat.Tsat - 273.15);
      end dewDensity;
    end R134a;
''' % (g(R['hl'][0]), g(R['hl'][1]), g(R['hl'][1]), g(2*R['hl'][2]), g(3*R['hl'][3]), g(R['A']), g(R['B']), g(R['C']), g(R['A']), g(R['B']), g(R['C']))).replace("@muvs", g(R['muvs'][0])).replace("@tlo", g(tlo)).replace("@thi", g(thi))
MEDIA_R134A = refrigerant(R134A)
R134A_HEAD = MEDIA_R134A[:MEDIA_R134A.index("      constant Real compressibility")]
MEDIA_R410A = refrigerant(R410A, 2.6, 40, -30, 60).replace(R134A_HEAD, '''    package R410A "R410A (difluoromethane and pentafluoroethane, 50/50 %% by mass) as a pure fluid, its glide being 0.1 K: simplified for heat pumps and air conditioning as R134a is (saturation after Antoine, saturated liquid and vapour cubic in the saturation temperature, the superheated vapour over its enthalpy above the dew line and ln p); fitted to the pseudo-pure equation of state (Lemmon, as CoolProp has it) from -30 to 60 degC (2.7 to 38 bar) and up to 80 kJ/kg above the dew line, within 0.5 %% in pressure and 0.3 kJ/kg in enthalpy; its viscosity at saturation within 2.2 %%, the superheated vapour's and the subcooled liquid's within 15 %% (near the critical point, 71 degC; scripts/r134a_fit.py R410A --check); IIR reference (h' = 200 kJ/kg, s' = 1 kJ/(kg.K) at 0 degC); states p and h"
      extends Modelica.Media.Interfaces.PartialTwoPhaseMedium(mediumName = "R410A", substanceNames = {"R410A"}, singleState = false, onePhase = false, smoothModel = true,
        ThermoStates = Modelica.Media.Interfaces.Choices.IndependentVariables.ph, fluidConstants = r410aConstants, h_default = 4e5,
        SpecificEnthalpy(start = 4e5, nominal = 4e5), AbsolutePressure(start = 8e5, nominal = 2e6), Temperature(start = 273.15, nominal = 300), Density(start = 30, nominal = 100));
      constant Modelica.Media.Interfaces.Types.TwoPhase.FluidConstants[1] r410aConstants(each chemicalFormula = "CH2F2 + CHF2CF3", each structureFormula = "difluoromethane and pentafluoroethane, 50/50 %% by mass", each iupacName = "R410A", each casRegistryNumber = "75-10-5 + 354-33-6",
        each molarMass = 0.0725854, each criticalMolarVolume = 0.0725854/459.03, each criticalTemperature = 344.494, each criticalPressure = 4.9012e6, each triplePointTemperature = 200, each triplePointPressure = 29160,
        each meltingPoint = 200, each normalBoilingPoint = 221.708, each acentricFactor = 0.296, each dipoleMoment = 0, each hasCriticalData = true);
''' % ()).replace("a net of R134a", "a net of R410A").replace("MM = 0.102032;", "MM = 0.0725854;").replace("Fabelica.Media.R134a.", "Fabelica.Media.R410A.").replace("    end R134a;", "    end R410A;")
# (R134a's text made R410A's: none of it left, else Media had two R134a)
assert "package R134a" not in MEDIA_R410A and "end R134a;" not in MEDIA_R410A and "Media.R134a." not in MEDIA_R410A, "R410A: R134a's text not replaced"
MEDIA = MEDIA.replace("  end Media;\n", MEDIA_R134A + MEDIA_R410A + "  end Media;\n")
UPWIND = '''    function upwind "An enthalpy flow through a face: m_flow times the enthalpy upstream, ha (side a) for m_flow > 0, hb against it; smooth within m_small"
      input Real m_flow;
      input Real ha;
      input Real hb;
      input Real m_small = 1e-5;
      output Real H;
    algorithm
      H := m_flow*(ha + hb)/2 + sqrt(m_flow^2 + m_small^2)*(ha - hb)/2;
    end upwind;
'''
HEAD = HEAD.replace("  end Internal;\n", UPWIND + "  end Internal;\n", 1)
RADIATOR_EXCESS = '''    function radiatorExcess "A radiator's reference excess dTr: Cells cells in a row, each giving Qn/Cells*(x/dTr)^n (x its excess over the room), give Qn at 75/65/20 degC at their nominal flow, Qn over 10 K. Back from the return (x = 45 K) to the supply, x[i - 1] = x[i] + 10/Cells*(x[i]/dTr)^n has to reach 55 K: dTr by bisection"
      input Integer Cells "Number of cells";
      input Real n "Radiator exponent";
      output Real dTr "The reference excess in K";
    protected
      Real lo = 30;
      Real hi = 80;
      Real x;
    algorithm
      for k in 1:60 loop
        dTr := (lo + hi)/2;
        x := 45;
        for i in 1:Cells loop
          x := x + 10/Cells*(x/dTr)^n;
        end for;
        if x > 55 then
          lo := dTr;
        else
          hi := dTr;
        end if;
      end for;
    end radiatorExcess;
'''
HEAD = HEAD.replace("  end Internal;\n", RADIATOR_EXCESS + "  end Internal;\n", 1)
REFRIG = '      replaceable package Medium = Fabelica.Media.R134a constrainedby Modelica.Media.Interfaces.PartialTwoPhaseMedium "Refrigerant (set by the net\'s NetMedium)";\n'
NO_X = ''.join('      %s.%s_outflow = inStream(%s.%s_outflow);\n' % (a, k, b, k) for a, b in [("@1", "@2"), ("@2", "@1")] for k in ("Xi", "C"))
def refrigerant_hx(cls, desc, sign, outlet, ports, q_out, graphics, A, K, Ks, p0, h0, T0):
    """Both sides in Nodes cells, in counterflow: refrigerant cell i (from P1) against service cell Nodes + 1 - i (from S1)."""
    return ('''    model %s "%s"
      replaceable package Medium_1 = Fabelica.Media.R134a constrainedby Modelica.Media.Interfaces.PartialTwoPhaseMedium "Refrigerant (set by its net)";
      replaceable package Medium_2 = Modelica.Media.Water.ConstantPropertyLiquidWater constrainedby Modelica.Media.Interfaces.PartialMedium "Medium of the service side: water, brine (set by its net)";
''' % (cls, desc) + par("Integer", "Nodes", "20", "", "Cells of each side") + par("Real", "Area", A, "m2", "Exchange area") + par("Real", "K", K, "W/(m2.K)", "Heat transfer coefficient where the refrigerant boils or condenses") + par("Real", "KSinglePhase", Ks, "W/(m2.K)", "Heat transfer coefficient where it is vapour or liquid")
    + par("Real", "VolumeP", "2", "l", "Volume of the refrigerant side") + par("Real", "VolumeS", "5", "l", "Volume of the service side") + par("Real", "ServiceKvs", "10", "m3/h", "Flow coefficient of the service side")
    + par("Real", "PressureStart", p0, "bar", "Initial pressure of the refrigerant") + par("Real", "EnthalpyStart", h0, "kJ/kg", "Initial specific enthalpy of the refrigerant, all cells: with the pressure, its charge")
    + par("Real", "TemperatureStart", T0, "degC", "Initial temperature of the service side")
    + ''.join('      Modelica.Fluid.Interfaces.FluidPort_%s %s(redeclare package Medium = Medium_%s) "%s" annotation(Placement(transformation(extent = %s)));\n' % (ab, n, m, d, e) for n, ab, m, d, e in ports)
    + rout("Q", q_out[0], "kW", q_out[1], rot=q_out[2]) + '''      Real p(unit = "bar") = pr/1e5 "Pressure of the refrigerant";
      Real TSat(unit = "degC") = Medium_1.saturationTemperature(pr) - 273.15 "Its saturation temperature";
      Real T[Nodes](each unit = "degC") "Temperature of the refrigerant, each cell from P1";
      Real x[Nodes] "Its vapour quality, each cell: below 0 liquid, above 1 vapour";
      Real TS[Nodes](each unit = "degC") "Temperature of the service side, each cell from S1";
      Real %s(unit = "K") = %s "%s";
      Real M(unit = "kg") = VolumeP/1000/Nodes*sum(d) "Refrigerant in it";
      Real m_flow(unit = "kg/s") = P1.m_flow "Refrigerant flow in at P1";
      Real m_flowS(unit = "kg/s") = mS "Flow of the service side, S1 to S2";
    protected
      parameter Real Vc = VolumeP/1000/Nodes "Volume of a refrigerant cell";
      parameter Real Vs = VolumeS/1000/Nodes "Volume of a service cell";
      parameter Real hS0 = Medium_2.specificEnthalpy_pTX(1e5, TemperatureStart + 273.15, Medium_2.reference_X);
      Real pr(start = PressureStart*1e5, stateSelect = StateSelect.prefer) "Pressure of the refrigerant in Pa (one for all cells: no pressure drop)";
      Real h[Nodes](each start = EnthalpyStart*1e3, each stateSelect = StateSelect.prefer) "Specific enthalpy of the refrigerant, each cell";
      Medium_1.ThermodynamicState state[Nodes];
      Medium_1.SaturationProperties sat;
      Real hl = Medium_1.bubbleEnthalpy(sat) "Specific enthalpy of the saturated liquid";
      Real hv = Medium_1.dewEnthalpy(sat) "Of the saturated vapour";
      Real d[Nodes] "Density of each cell";
      Real ddp[Nodes] "Its derivative by the pressure";
      Real ddh[Nodes] "Its derivative by the enthalpy";
      Real m[Nodes + 1] "Mass flow through each face, from P1";
      Real H[Nodes + 1] "Enthalpy flow through each face";
      Real Qc[Nodes] "Heat flow into each refrigerant cell";
      Real hS[Nodes](each start = hS0, each stateSelect = StateSelect.prefer) "Specific enthalpy of the service side, each cell";
      Medium_2.ThermodynamicState stateS[Nodes];
      Real dS = Medium_2.density(stateS[1]) "(ponytail: the service side incompressible, its density that of its first cell)";
      Real mS;
      Real HS[Nodes + 1];
    equation
      sat = Medium_1.setSat_p(pr);
      P1.p = pr;
      P2.p = pr;
      P1.m_flow = m[1];
      P2.m_flow = -m[Nodes + 1];
      P1.h_outflow = h[1];
      P2.h_outflow = h[Nodes];
''' % (outlet[0], outlet[1], outlet[2]) + NO_X.replace("@1", "P1").replace("@2", "P2") + NO_X.replace("@1", "S1").replace("@2", "S2") + '''      H[1] = Internal.upwind(m[1], inStream(P1.h_outflow), h[1]);
      H[Nodes + 1] = Internal.upwind(m[Nodes + 1], h[Nodes], inStream(P2.h_outflow));
      HS[1] = Internal.upwind(mS, inStream(S1.h_outflow), hS[1]);
      HS[Nodes + 1] = Internal.upwind(mS, hS[Nodes], inStream(S2.h_outflow));
      for i in 1:Nodes - 1 loop
        H[i + 1] = Internal.upwind(m[i + 1], h[i], h[i + 1]);
        HS[i + 1] = Internal.upwind(mS, hS[i], hS[i + 1]);
      end for;
      for i in 1:Nodes loop
        state[i] = Medium_1.setState_phX(pr, h[i]);
        d[i] = Medium_1.density(state[i]);
        ddp[i] = Medium_1.density_derp_h(state[i]);
        ddh[i] = Medium_1.density_derh_p(state[i]);
        T[i] = Medium_1.temperature(state[i]) - 273.15;
        stateS[i] = Medium_2.setState_phX(S1.p, hS[i], Medium_2.reference_X);
        TS[i] = Medium_2.temperature(stateS[i]) - 273.15;
        x[i] = (h[i] - hl)/(hv - hl);
        Qc[i] = Area/Nodes*Modelica.Fluid.Utilities.regStep(x[i] - 1, KSinglePhase, Modelica.Fluid.Utilities.regStep(x[i], K, KSinglePhase, 0.1), 0.1)*(TS[Nodes + 1 - i] - T[i]);
        // mass and energy of a refrigerant cell (U = M*h - V*p), of a service cell
        Vc*(ddp[i]*der(pr) + ddh[i]*der(h[i])) = m[i] - m[i + 1];
        Vc*(d[i]*der(h[i]) - der(pr)) = H[i] - H[i + 1] - h[i]*(m[i] - m[i + 1]) + Qc[i];
        Vs*dS*der(hS[i]) = HS[i] - HS[i + 1] - Qc[Nodes + 1 - i];
      end for;
      mS = ServiceKvs/3600*sqrt(dS/100)*Modelica.Fluid.Utilities.regRoot(S1.p - S2.p, 100);
      S1.m_flow = mS;
      S2.m_flow = -mS;
      S1.h_outflow = hS[1];
      S2.h_outflow = hS[Nodes];
      Q = %ssum(Qc)/1000;
      %s;
    end %s;
''' % (sign, icon(*graphics), cls))
Q_TXT = 'String(Q, format = ".2f") + " kW"'
FINS = [line([(-15, y), (15, y)]) for y in (-40, -20, 0, 20, 40)]
PLATES = [line([(x, 80), (x, -80)]) for x in (-30, -10, 10, 30)]
def sh_indicator(cls, what, expr):
    return ('''    model %s "%s indicator of a refrigerant (TDI): %s, from its measuring point's (Measure) temperature and pressure; PV in K"
''' % (cls, what.capitalize(), expr[1]) + REFRIG.replace("Refrigerant (set by the net's NetMedium)", "Refrigerant: R134a unless set here (its measuring point's net does not set it: an indicator has no fluid port)") + par("String", "FunctionCode", '"TDI"', "", "Its PCE task (DIN EN 62424)")
    + '''      Interfaces.MeasureIn Measure "Its measuring point" annotation(Placement(transformation(origin = {0, -100}, extent = {{-10, -10}, {10, 10}}, rotation = 90)));
''' + rout("PV", "{{100, 30}, {120, 50}}", "K", "%s in K" % what.capitalize()) + '''      Real TSat(unit = "degC") = Medium.saturationTemperature(Measure.p*1e5) - 273.15 "Saturation temperature at its pressure";
    equation
      PV = %s;
      %s;
    end %s;
''' % (expr[0], bubble("TDI", 'String(PV, format = ".1f") + " K"'), cls))
parts["Refrigeration"] = ('"Refrigeration and heat pump cycles: evaporator, compressor, condenser (their refrigerant Fabelica.Media.R134a or R410A, as the NetMedium sets it; the expansion valve a Valves.ControlValve)"', [
    refrigerant_hx("Evaporator", "Evaporator of a refrigeration cycle: the refrigerant from P1 (below) to P2 (above) boils and is superheated by the service side (water, brine) from S1 to S2, in counterflow; each side in Nodes cells, the heat flow of a pair its heat transfer coefficient (K boiling, KSinglePhase superheated) times Area/Nodes times their temperature difference; the refrigerant at one pressure (no pressure drop), its mass and energy balanced in each cell; Q the heat it takes up",
                   "", ("Superheat", "T[Nodes] - TSat", "Superheat at its outlet"),
                   [("P1", "a", 1, "Refrigerant in", "{{-10, -110}, {10, -90}}"), ("P2", "b", 1, "Refrigerant out", "{{-10, 90}, {10, 110}}"), ("S1", "a", 2, "Service side in", "{{-70, 40}, {-50, 60}}"), ("S2", "b", 2, "Service side out", "{{-70, -60}, {-50, -40}}")],
                   ("{{50, -10}, {70, 10}}", "Heat flow taken up in kW", None),
                   [rect("{{-50, 80}, {50, -80}}"), line([(-50, 60), (50, 60)]), line([(-50, -60), (50, -60)]), line([(0, -60), (0, 60)])] + FINS + [text("{{10, 125}, {150, 95}}", None, VALUE, Q_TXT), name("{{10, -95}, {150, -125}}")],
                   "1", "720", "215", "2.9", "330", "12"),
    refrigerant_hx("Condenser", "Condenser of a refrigeration cycle: the refrigerant from P1 (above) to P2 (below) is cooled, condensed and subcooled by the service side (heating water) from S1 to S2, in counterflow; each side in Nodes cells, the heat flow of a pair its heat transfer coefficient (K condensing, KSinglePhase superheated or subcooled) times Area/Nodes times their temperature difference; the refrigerant at one pressure (no pressure drop), its mass and energy balanced in each cell; Q the heat it gives off",
                   "-", ("Subcooling", "TSat - T[Nodes]", "Subcooling at its outlet"),
                   [("P1", "a", 1, "Refrigerant in", "{{-10, 90}, {10, 110}}"), ("P2", "b", 1, "Refrigerant out", "{{-10, -110}, {10, -90}}"), ("S1", "a", 2, "Service side in", "{{50, -60}, {70, -40}}"), ("S2", "b", 2, "Service side out", "{{50, 40}, {70, 60}}")],
                   ("{{-70, -10}, {-50, 10}}", "Heat flow given off in kW", 180),
                   [rect("{{-50, 80}, {50, -80}}"), line([(-50, 80), (50, -80)]), line([(-50, -80), (50, 80)])] + PLATES + [text("{{10, 125}, {150, 95}}", None, VALUE, Q_TXT), name("{{10, -95}, {150, -125}}")],
                   "1", "740", "220", "11.6", "273.6", "30"),
'''    model Compressor "Refrigerant compressor, of displacement type (reciprocating, scroll): it takes in at A its swept volume flow (NominalVolumeFlow at Speed 100 %%) times its volumetric efficiency (from its clearance volume and the pressure ratio) at the density at A, and compresses it to the pressure at B with its isentropic efficiency (Efficiency); P its shaft power"
''' % () + REFRIG + par("Real", "NominalVolumeFlow", "10", "m3/h", "Swept volume flow at 100 % speed") + par("Real", "Efficiency", "80", "%", "Isentropic efficiency") + par("Real", "Clearance", "4", "%", "Clearance volume, in % of the swept volume (re-expanding polytropic, n = 1.1)")
    + rin("Speed", "{{-10, 90}, {10, 110}}", "%", "Speed 0..100 %", start="100", rot=-90) + port("A", "{{-110, -10}, {-90, 10}}", desc="Suction") + port("B", "{{90, -10}, {110, 10}}", b=True, desc="Discharge") + rout("P", "{{-10, -110}, {10, -90}}", "kW", "Shaft power in kW", rot=-90) + '''      Real m_flow(unit = "kg/s") = A.m_flow "Mass flow from A to B";
      Real h_in(unit = "kJ/kg") = inStream(A.h_outflow)/1000 "Specific enthalpy taken in";
      Real h_is(unit = "kJ/kg") "Specific enthalpy at the pressure at B, isentropic";
      Real h_out(unit = "kJ/kg") = B.h_outflow/1000 "Specific enthalpy at its outlet";
      Real T_in(unit = "degC") = Medium.temperature(inlet) - 273.15 "Temperature taken in";
      Real T_out(unit = "degC") = Medium.temperature(outlet) - 273.15 "Temperature at its outlet";
      Real VolumetricEfficiency(unit = "1") = max(0, 1 - Clearance/100*((max(B.p, A.p)/max(A.p, 1e3))^(1/1.1) - 1)) "Of its swept volume, what it takes in";
    protected
      Medium.ThermodynamicState inlet;
      Medium.ThermodynamicState outlet;
    equation
      inlet = Medium.setState_phX(A.p, inStream(A.h_outflow));
      outlet = Medium.setState_phX(B.p, B.h_outflow);
      A.m_flow + B.m_flow = 0;
      A.m_flow = Fabelica.Internal.lim(Speed/100, 0, 1)*NominalVolumeFlow/3600*VolumetricEfficiency*Medium.density(inlet);
      h_is*1000 = Medium.isentropicEnthalpy(B.p, inlet);
      B.h_outflow = inStream(A.h_outflow) + noEvent(max(h_is*1000 - inStream(A.h_outflow), 0))/max(Efficiency/100, 0.01); // (no work back from a lower pressure at B: it is no turbine)
      A.h_outflow = inStream(B.h_outflow);
''' + NO_X.replace("@1", "A").replace("@2", "B") + '''      P = m_flow*(h_out - h_in);
      %s;
    end Compressor;
''' % icon(ell("{{-80, 80}, {80, -80}}", fill=state("abs(Speed) > 1")), line([(-43.8, 67.9), (68.9, 39.4)]), line([(-43.8, -67.9), (68.9, -39.4)]), line([(-100, 0), (-80, 0)]), line([(80, 0), (100, 0)]),
           text("{{15, -82}, {150, -112}}", None, VALUE, 'String(P, format = ".2f") + " kW"'), name("{{-150, -82}, {-15, -112}}")),
    sh_indicator("SuperheatIndicator", "superheat", ("Measure.T - TSat", "its temperature above the saturation temperature at its pressure (negative: subcooled)")),
    sh_indicator("SubcoolingIndicator", "subcooling", ("TSat - Measure.T", "its temperature below the saturation temperature at its pressure (negative: superheated)")),
])

HEAD = HEAD.replace("    model Vessel \"", reacting_vessel() + "    model Vessel \"", 1)
HEAD = HEAD.replace("\n  package Internal \"", MEDIA + "\n  package Internal \"", 1)
MEDIA_X = 'X = %s'


# Previews ---------------------------------------------------------------------------------------
# The component library's short experiments (fabelica's catalog draws them): `Previews.<Class>` for
# a part's class `<Class>`, what it draws in its __fabelica(preview(...)): title, axes, curves as
# "label: x, y" (expressions of its variables, as a plot's traces). Not parts: the library hides them.
W = "Modelica.Media.Water.ConstantPropertyLiquidWater"
def preview(cls, desc, body, eqs, stop, dt, title, x, y, curves):
    return ("    model %s \"%s\"\n      inner Modelica.Fluid.System system;\n%s    equation\n%s"
            "      annotation(experiment(StopTime = %s, Interval = %s), __fabelica(preview(title = \"%s\", x = \"%s\", y = \"%s\", curves = {%s})));\n    end %s;\n"
            % (cls, desc, "".join("      %s;\n" % b for b in body), "".join("      %s;\n" % e for e in eqs), stop, dt, title, x, y, ", ".join('"%s"' % c for c in curves), cls))

def valve_preview(cls):
    kinds = [("lin", "Linear", "Linear"), ("quad", "Quadratic", "Quadratic"), ("eq", "EqualPercentage", "Equal %")]
    body = ['Modelica.Fluid.Sources.Boundary_pT a(redeclare package Medium = %s, p = 2e5, T = 293.15, nPorts = 3)' % W,
            'Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = %s, p = 1e5, T = 293.15, nPorts = 3)' % W,
            'Modelica.Blocks.Sources.Ramp pos(height = 100, duration = 10) "Its position"']
    body += ['Process.Valves.%s %s(Characteristic = Process.Valves.ValveCharacteristic.%s)' % (cls, n, c) for n, c, _ in kinds]
    eqs = []
    for k, (n, _, _) in enumerate(kinds):
        eqs += ['connect(a.ports[%d], %s.A)' % (k + 1, n), 'connect(%s.B, b.ports[%d])' % (n, k + 1), 'connect(pos.y, %s.Position)' % n]
    # (Kv in m3/h: its flow at a pressure drop of 1 bar, of water at 995.6 kg/m3)
    return preview(cls, "Opening characteristic: Kv over the position at 1 bar, each characteristic", body, eqs, 10, 0.05, "Opening characteristic", "Position in %", "Kv in m³/h at Δp 1 bar",
                   ["%s: pos.y, %s.m_flow*3.608" % (l, n) for n, _, l in kinds])

def sweep_preview(cls, desc, parts, title, x, y, curves, medium=W, high=6e5):
    """Parts between a source at 1 bar and a sink whose pressure rises from 1 bar by `high`."""
    body = ['Modelica.Fluid.Sources.Boundary_pT a(redeclare package Medium = %s, p = 1e5, T = 293.15, nPorts = %d)' % (medium, len(parts)),
            'Modelica.Blocks.Sources.Ramp back(height = %g, duration = 10, offset = 1e5) "Its outlet\'s pressure"' % high,
            'Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = %s, use_p_in = true, T = 293.15, nPorts = %d)' % (medium, len(parts))]
    body += [p for p, _ in parts]
    eqs = ['connect(back.y, b.p_in)']
    for k, (_, n) in enumerate(parts):
        eqs += ['connect(a.ports[%d], %s.A)' % (k + 1, n), 'connect(%s.B, b.ports[%d])' % (n, k + 1)]
    return preview(cls, desc, body, eqs, 10, 0.05, title, x, y, curves)

speeds = [(100, "p100"), (75, "p75"), (50, "p50")]
turns = [(100, "p100"), (50, "p50"), (-50, "back50")]
CTL = "Automation.Control."
LOG = "Automation.Logic."
INS = "Automation.Instrumentation."
previews = [valve_preview("Valve"), valve_preview("ControlValve"), valve_preview("AngleValve"),
    sweep_preview("Pump", "Pump curve: pressure rise over mass flow at Speed 100, 75, 50 %", [("Process.Pumps.Pump %s(Speed = %d)" % (n, v), n) for v, n in speeds],
                  "Pump curve", "Mass flow in kg/s", "Pressure rise in bar", ["%d %%: %s.m_flow, (back.y - 1e5)/1e5" % (v, n) for v, n in speeds]),
    sweep_preview("DisplacementPump", "Mass flow over the pressure it works against, at Speed 100, 50 and -50 % (StallPressure 10 bar)", [("Process.Pumps.DisplacementPump %s(Speed = %d)" % (n, v), n) for v, n in turns],
                  "Displacement pump", "Pressure rise in bar", "Mass flow in kg/s", ["%d %%: (back.y - 1e5)/1e5, %s.m_flow" % (v, n) for v, n in turns]),
    sweep_preview("Compressor", "Compressor curve: pressure rise over mass flow of air at Speed 100, 75, 50 %", [("Process.Pumps.Compressor %s(Speed = %d, redeclare package Medium = Modelica.Media.Air.DryAirNasa)" % (n, v), n) for v, n in speeds],
                  "Compressor curve", "Mass flow in kg/s", "Pressure rise in bar", ["%d %%: %s.m_flow, (back.y - 1e5)/1e5" % (v, n) for v, n in speeds], medium="Modelica.Media.Air.DryAirNasa"),
    sweep_preview("Orifice", "Pressure drop over mass flow, for orifices of 40 and 60 mm in a 200 mm pipe", [("Process.Fittings.Orifice o40(OrificeDiameter = 40)", "o40"), ("Process.Fittings.Orifice o60(OrificeDiameter = 60)", "o60")],
                  "Orifice", "Mass flow in kg/s", "Pressure drop in bar", ["40 mm: -o40.A.m_flow, (back.y - 1e5)/1e5", "60 mm: -o60.A.m_flow, (back.y - 1e5)/1e5"], high=1e5),
    preview("StorageTank", "Draining: the level of a standing and of a lying tank of 1 m3, through a valve of Kvs 20", [
        'Process.Vessels.StorageTank standing(Volume = 1, ShellLength = 1, LevelStart = 90, PortHeights = {0}, Q = 0)',
        'Process.Vessels.StorageTank lying(Volume = 1, ShellLength = 1.5, Position = Process.Vessels.TankPosition.Horizontally, LevelStart = 90, PortHeights = {0}, Q = 0)',
        'Process.Valves.Valve vs(Kvs = 20, Position = 100)', 'Process.Valves.Valve vl(Kvs = 20, Position = 100)',
        'Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = %s, p = 1e5, T = 293.15, nPorts = 2)' % W],
        ['connect(standing.N[1], vs.A)', 'connect(vs.B, out.ports[1])', 'connect(lying.N[1], vl.A)', 'connect(vl.B, out.ports[2])'],
        900, 5, "Draining", "Time in s", "Level in m", ["standing: time, standing.level", "lying: time, lying.level"]),
    preview("StirredTankReactor", "A batch: A and B (half each) react to C at 50 degC", [
        'Process.Reactors.StirredTankReactor r(LevelStart = 50, TemperatureStart = 50, xA_Start = 0.5, xB_Start = 0.5, xI_Start = 0, PortHeights = {0, 0}, Q = 0, CatalystActivity = 100)'],
        [], 300, 1, "Batch reaction", "Time in s", "Mass fraction", ["A: time, r.xA", "B: time, r.xB", "C: time, r.xC"]),
    preview("PumpDrive", "A pump drive: run at 1 s, low speed (40 %) at 7 s, stop at 12 s", [
        'Automation.Drives.PumpDrive d(Run = time > 1 and time < 12, Speed = time < 7, LowSpeed = 40, Dir = false, TUp = 2, TDown = 2)'],
        [], 16, 0.05, "Speed", "Time in s", "Y in %", ["Y: time, d.Y"]),
    preview("ValveDrive", "A valve drive: open at 1 s, close at 12 s; 5 s to open, 8 s to close", [
        'Automation.Drives.ValveDrive d(Open = time > 1 and time < 12, TOpen = 5, TClose = 8)'],
        [], 22, 0.05, "Position", "Time in s", "Y in %", ["Y: time, d.Y"]),
    # (the controllers: each on a lag of 10 s whose value is the controller's output)
    preview("PIDController", "A set point step to 50 on a lag of 10 s: a P controller (Kp 2) settles a third below, a PI controller (Tn 10 s) reaches it", [
        'Real sp = if time > 1 then 50 else 0 "Set point"', 'Real pvP(start = 0, fixed = true) "The lag behind the P controller"', 'Real pvPI(start = 0, fixed = true) "The lag behind the PI controller"',
        CTL + 'PIDController p(Kp = 2, Tn = 0, SP = sp, PV = pvP, FF = 0, Manual = false, YManual = 0, Hold = false)', CTL + 'PIDController pi(Kp = 2, Tn = 10, SP = sp, PV = pvPI, FF = 0, Manual = false, YManual = 0, Hold = false)'],
        ['10*der(pvP) = p.Y - pvP', '10*der(pvPI) = pi.Y - pvPI'], 60, 0.1, "Set point step", "Time in s", "PV", ["SP: time, sp", "P: time, pvP", "PI: time, pvPI"]),
    preview("TwoPointController", "PV rising through the band around SP = 5 (Hysteresis 2) and falling back: off above 6, on again below 4", [
        'Real pv = 10 - abs(time - 10) "PV: up to 10, down again"', CTL + 'TwoPointController c(SP = 5, PV = pv, Hysteresis = 2)'],
        [], 20, 0.02, "Switching points", "PV", "Y in %", ["Y: pv, c.Y"]),
    preview("SplitRange", "Both outputs over the input, with a dead band of 20 %", [CTL + 'SplitRange s(U = 10*time, DeadBand = 20)'],
        [], 10, 0.05, "Split range", "U in %", "Y1, Y2 in %", ["Y1: s.U, s.Y1", "Y2: s.U, s.Y2"]),
    preview("Selector", "The smaller of a constant and a falling signal: the second takes over as it passes the first", [CTL + 'Selector s(U1 = 50, U2 = 100 - 10*time)'],
        [], 10, 0.05, "Selector (Min)", "Time in s", "U1, U2, Y", ["U1: time, s.U1", "U2: time, s.U2", "Y: time, s.Y"]),
    preview("RatioStation", "The output over the input for the ratios 0.5 and 2", [CTL + 'RatioStation half(U = time, Ratio = 0.5)', CTL + 'RatioStation twice(U = time, Ratio = 2)'],
        [], 10, 0.1, "Ratio", "U", "Y", ["0.5: half.U, half.Y", "2: twice.U, twice.Y"]),
    preview("LeadLag", "A step through a lead (TLead 10 s, TLag 5 s: it jumps to twice the step) and through a lag (TLead 0)", [
        'Real u = if time > 1 then 1 else 0 "The step"', CTL + 'LeadLag lead(U = u, TLead = 10, TLag = 5)', CTL + 'LeadLag lag(U = u, TLead = 0, TLag = 5)'],
        [], 30, 0.05, "Step response", "Time in s", "Y", ["U: time, u", "lead: time, lead.Y", "lag: time, lag.Y"]),
    preview("DeadTime", "A step and a ramp, 3 s later", ['Real u = if time > 1 then 1 + 0.2*(time - 1) else 0 "The input"', CTL + 'DeadTime d(U = u, T = 3)'],
        [], 10, 0.02, "Dead time 3 s", "Time in s", "U, Y", ["U: time, u", "Y: time, d.Y"]),
    preview("SetpointRamp", "A set point stepping up by 10 and back: followed at 2 a second up, 0.5 a second down", [
        'Real u = if time > 1 and time < 11 then 10 else 0 "The set point"', CTL + 'SetpointRamp r(U = u, RateUp = 2, RateDown = 0.5)'],
        [], 35, 0.05, "Set point ramp", "Time in s", "U, Y", ["U: time, u", "Y: time, r.Y"]),
    preview("LookupTable1D", "A table of four points, read linearly, in steps and by the nearer point; beyond its ends the linear one goes on, the others hold", [
        'Real u = -20 + 14*time "The input: from before its first point to past its last"'] + [CTL + 'LookupTable1D %s(U = u, X = {0, 30, 60, 100}, Table = {0, 60, 80, 100}, Interpolation = %sTableInterpolation.%s, Extrapolation = %sTableExtrapolation.%s)' % (n, CTL, i, CTL, e)
                                                                                    for n, i, e in [("lin", "Linear", "Linear"), ("steps", "Previous", "Hold"), ("near", "Nearest", "Hold")]],
        [], 10, 0.02, "Characteristic curve", "U", "Y", ["linear: u, lin.Y", "steps: u, steps.Y", "nearest: u, near.Y"]),
    preview("LookupTable2D", "A map of three by three points over its first input, for the second at 0, 50 and 100", [
        'Real u = 10*time "The first input"'] + [CTL + 'LookupTable2D m%d(U1 = u, U2 = %d, X1 = {0, 50, 100}, X2 = {0, 50, 100}, Table = [0, 10, 40; 20, 50, 70; 30, 80, 100])' % (v, v) for v in (0, 50, 100)],
        [], 10, 0.05, "Characteristic map", "U1", "Y", ["U2 = %d: u, m%d.Y" % (v, v) for v in (0, 50, 100)]),
    # (the logic blocks: their Boolean signals one above the other, 0 and 1 each, 2 apart)
    preview("LimitSwitch", "U up to 100 and back down: Above on above 80, off again below 75; Below off above 25, on again below 20 (Hysteresis 5)", [
        'Real u = 100 - 10*abs(time - 10) "U: up and down"', LOG + 'LimitSwitch s(U = u, UpperLimit = 80, LowerLimit = 20, Hysteresis = 5)'],
        [], 20, 0.02, "Switching points", "U", "Above, Below", ["Above: u, s.Above", "Below: u, s.Below"]),
    preview("Latch", "Set and Reset, twice both at once: with ResetPriority Reset wins, without it Set", [
        LOG + 'Latch r(Set = time > 1 and time < 4 or time > 6 and time < 8, Reset = time > 3 and time < 5 or time > 7 and time < 9)',
        LOG + 'Latch s(Set = time > 1 and time < 4 or time > 6 and time < 8, Reset = time > 3 and time < 5 or time > 7 and time < 9, ResetPriority = false)'],
        [], 10, 0.02, "Latch", "Time in s", "Signals", ["Set: time, 6 + r.Set", "Reset: time, 4 + r.Reset", "Q, Reset wins: time, 2 + r.Q", "Q, Set wins: time, s.Q"]),
    preview("OnDelay", "A pulse shorter than T (2 s) passes nothing; a longer one passes, its rise 2 s late", [
        LOG + 'OnDelay d(U = time > 1 and time < 2 or time > 4 and time < 9, T = 2)'],
        [], 10, 0.02, "On delay 2 s", "Time in s", "U, Y", ["U: time, 2 + d.U", "Y: time, d.Y"]),
    preview("OffDelay", "A gap shorter than T (2 s) passes nothing; the fall after it 2 s late", [
        LOG + 'OffDelay d(U = time > 1 and time < 4 or time > 5 and time < 6, T = 2)'],
        [], 10, 0.02, "Off delay 2 s", "Time in s", "U, Y", ["U: time, 2 + d.U", "Y: time, d.Y"]),
    preview("Voter2oo3", "Three channels one after the other: Y from the second to the second last; Discrepancy while they disagree", [
        LOG + 'Voter2oo3 v(U1 = time > 1 and time < 9, U2 = time > 3 and time < 7, U3 = time > 5)'],
        [], 12, 0.02, "Two out of three", "Time in s", "Signals", ["U1: time, 8 + v.U1", "U2: time, 6 + v.U2", "U3: time, 4 + v.U3", "Y: time, 2 + v.Y", "Discrepancy: time, v.Discrepancy"]),
    preview("EdgeDetector", "Pulses of 1 s at U's rise and at its fall", [LOG + 'EdgeDetector e(U = time > 2 and time < 6)'],
        [], 10, 0.02, "Edges", "Time in s", "Signals", ["U: time, 4 + e.U", "Rising: time, 2 + e.Rising", "Falling: time, e.Falling"]),
    preview("StepChain", "Three steps: started at 1 s, on at 3 s and 5 s, done at 8 s", [
        LOG + 'StepChain c(N = 3, Start = time > 1 and time < 1.5, Reset = false, Transition = {time > 3, time > 5, time > 8})'],
        [], 10, 0.02, "Step chain", "Time in s", "Step", ["Step: time, c.Step", "Done: time, c.Done"]),
    # (the instrumentation's blocks)
    preview("SensorLag", "A step through one lag of 10 s, and through two of 10 s and 5 s (a sensor in a thermowell): the second starts slowly", [
        'Real u = if time > 1 then 1 else 0 "The step"', INS + 'SensorLag one(U = u, T1 = 10)', INS + 'SensorLag two(U = u, Order = %sLagOrder.Second, T1 = 10, T2 = 5)' % INS],
        [], 60, 0.1, "Step response", "Time in s", "U, Y", ["U: time, u", "first order: time, one.Y", "second order: time, two.Y"]),
    preview("Transmitter", "A measured value rising past both ends of its range 0..20, a wire break from 14 s to 17 s: the current held within 3.8 and 20.5 mA beyond the range, 0 mA in the break, Y holding its last good value", [
        INS + 'Transmitter t(U = time - 2, RangeLow = 0, RangeHigh = 20, WireBreak = time > 14 and time < 17, ShortCircuit = false)'],
        [], 24, 0.02, "4-20 mA, a wire break", "Time in s", "Current in mA, Y", ["U: time, t.U", "Current: time, t.Current", "Y: time, t.Y"]),
    preview("Noise", "Noise of a standard deviation of 1 and a correlation time of 1 s, by two seeds", [INS + 'Noise a(U = 0, Seed = 1)', INS + 'Noise b(U = 0, Seed = 2)'],
        [], 30, 0.05, "Noise", "Time in s", "Y", ["Seed 1: time, a.Y", "Seed 2: time, b.Y"]),
    preview("Quantizer", "The input from 0 to 100 through 3 bits: 8 steps, 100/7 apart", [INS + 'Quantizer q(U = 10*time, Bits = 3)'],
        [], 10, 0.01, "3 bits", "U", "Y", ["U: q.U, q.U", "Y: q.U, q.Y"]),
    preview("LongPipe", "A step of 60 K at the inlet of 100 m of DN 100 at 2 kg/s: its 0.79 m3 of water take 391 s through it; the step arrives then, spread the less, the more cells it is in", [
        'Modelica.Blocks.Sources.Step step(height = 60, offset = 293.15, startTime = 60) "The inlet temperature, 20 to 80 degC"',
        *['Modelica.Fluid.Sources.MassFlowSource_T s%d(redeclare package Medium = %s, use_T_in = true, m_flow = 2, nPorts = 1)' % (n, W) for n in (10, 50, 100)],
        'Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = %s, p = 1e5, T = 293.15, nPorts = 3)' % W,
        *['Process.Fittings.LongPipe c%d(Cells = %d, TAmbient = 20)' % (n, n) for n in (10, 50, 100)]],
        [e for k, n in enumerate((10, 50, 100)) for e in ('connect(step.y, s%d.T_in)' % n, 'connect(s%d.ports[1], c%d.A)' % (n, n), 'connect(c%d.B, out.ports[%d])' % (n, k + 1))],
        900, 2, "A step through it", "Time in s", "Temperature in °C", ["inlet: time, c50.TP[1]", "10 cells: time, c10.T", "50 cells: time, c50.T", "100 cells: time, c100.T"]),
    # (the fittings: a check valve, a pressure reducer, a filter)
    preview("CheckValve", "Flow over the pressure difference A to B, for the opening pressures 0.05 and 0.2 bar: closed against the flow and up to it, opening over its band of 0.05 bar, then by its Kvs", [
        'Modelica.Blocks.Sources.Ramp pa(height = 0.8e5, duration = 10, offset = 0.8e5) "Its inlet\'s pressure: -0.2 to 0.6 bar over its outlet\'s"',
        'Modelica.Fluid.Sources.Boundary_pT a(redeclare package Medium = %s, use_p_in = true, T = 293.15, nPorts = 2)' % W,
        'Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = %s, p = 1e5, T = 293.15, nPorts = 2)' % W,
        'Process.Valves.CheckValve c05', 'Process.Valves.CheckValve c20(OpeningPressure = 0.2)'],
        ['connect(pa.y, a.p_in)', 'connect(a.ports[1], c05.A)', 'connect(c05.B, b.ports[1])', 'connect(a.ports[2], c20.A)', 'connect(c20.B, b.ports[2])'],
        10, 0.01, "Check valve", "Δp in bar", "Mass flow in kg/s", ["0.05 bar: (pa.y - 1e5)/1e5, c05.m_flow", "0.2 bar: (pa.y - 1e5)/1e5, c20.m_flow"]),
    preview("PressureReducer", "Outlet pressure over the flow drawn, from 6 bar, SetPressure 3 bar, ProportionalBand 0.5 bar: within the band while it can, below it once fully open (its Kvs, 10, then limits the flow)", [
        'Modelica.Blocks.Sources.Ramp draw(height = -6, duration = 10, offset = -0.1) "What is drawn behind it, 0.1 to 6.1 kg/s"',
        'Modelica.Fluid.Sources.Boundary_pT a(redeclare package Medium = %s, p = 6e5, T = 293.15, nPorts = 1)' % W,
        'Modelica.Fluid.Sources.MassFlowSource_T b(redeclare package Medium = %s, use_m_flow_in = true, T = 293.15, nPorts = 1)' % W,
        'Process.Valves.PressureReducer r(SetPressure = 3)'],
        ['connect(draw.y, b.m_flow_in)', 'connect(a.ports[1], r.A)', 'connect(r.B, b.ports[1])'],
        10, 0.01, "Pressure reducer", "Mass flow in kg/s", "Outlet pressure in bar", ["outlet: r.m_flow, r.PressureOut", "SetPressure: r.m_flow, r.SetPressure"]),
    preview("Filter", "2 kg/s of water through a filter of Kvs 20 clogging by 1 per m3: its pressure loss e^(2V) times the clean one after V m3; cleaned at 400 s", [
        'Modelica.Fluid.Sources.MassFlowSource_T a(redeclare package Medium = %s, m_flow = 2, T = 293.15, nPorts = 1)' % W,
        'Modelica.Fluid.Sources.Boundary_pT b(redeclare package Medium = %s, p = 1e5, T = 293.15, nPorts = 1)' % W,
        'Process.Fittings.Filter f(CloggingRate = 1, Backwash = 0, Clean = time > 400)'],
        ['connect(a.ports[1], f.A)', 'connect(f.B, b.ports[1])'],
        600, 1, "Clogging and cleaning", "Time in s", "dP in bar, Clogging", ["dP: time, f.dP", "Clogging: time, f.Clogging"]),
    preview("Shaft", "A shaft of 10 kg.m2 at 3000 1/min driven by 100 kW: its load dropped from 100 to 50 kW at 2 s, it speeds up (w^2 grows by 2*50 kW/J each second: 118.5 % at 6 s); the load raised to 120 kW, it slows down (111.5 % at 10 s)", [
        'Process.Pumps.Shaft s(Drive = 100, Driven = 0, Load = if time < 2 then 100 else if time < 6 then 50 else 120)'],
        [], 10, 0.02, "Speed under a changing load", "Time in s", "Speed in %, Surplus in kW", ["Speed: time, s.Speed", "Surplus: time, s.Surplus"]),
    # (the thermal parts)
    preview("HeatLoss", "Two tanks of 90 l at 80 degC cooling to 20 degC through UA 20 and 50 W/K: exponentially, the time constant m*cp/UA 5.2 h and 2.1 h", [
        'Real hours = time/3600 "Time in h"'] + ['Process.Vessels.StorageTank %s(Volume = 0.1, ShellLength = 1, LevelStart = 90, TemperatureStart = 80, PortHeights = {0})' % t for t in ("a", "b")] + [
        'Thermal.HeatLoss l%s(UA = %d, TAmbient = 20, Q_In = 0)' % (t, ua) for t, ua in (("a", 20), ("b", 50))],
        ['connect(a.M[1], la.M)', 'connect(la.Q, a.Q)', 'connect(b.M[1], lb.M)', 'connect(lb.Q, b.Q)'], 86400, 300, "Cooling", "Time in h", "Temperature in °C", ["UA 20 W/K: hours, a.T", "UA 50 W/K: hours, b.T"]),
    preview("WallCapacity", "A jacket's 10 kW for 10 min into a wall of 200 kg of steel, through it into 100 kg of water: the wall warms first, the water later, and on after the heat is off", [
        'Process.Vessels.StorageTank t(Volume = 0.2, ShellLength = 2, LevelStart = 50, TemperatureStart = 20, PortHeights = {0})', 'Thermal.WallCapacity w(Mass = 200, cp = 0.5, UA_inner = 500, Q_In = if time > 60 and time < 660 then 10 else 0)'],
        ['connect(t.M[1], w.M)', 'connect(w.Q, t.Q)'], 1500, 2, "Heating through a wall", "Time in s", "Temperature in °C", ["wall: time, w.T", "contents: time, t.T"]),
    preview("Radiator", "Heat output over the supply temperature at its nominal flow (Qn 2 kW at 75/65/20 degC), the room at 20 degC, for the exponents 1.3 and 1.0: Qn both at 75 degC", [
        *['Modelica.Fluid.Sources.MassFlowSource_T %s(redeclare package Medium = %s, use_T_in = true, m_flow = 0.0478, nPorts = 1)' % (n, W) for n in ("s13", "s10")],
        'Modelica.Blocks.Sources.Ramp ts(height = 60, duration = 7200, offset = 303.15) "The supply temperature, 30 to 90 degC"',
        'Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = %s, p = 1e5, T = 293.15, nPorts = 2)' % W,
        'Thermal.Radiator r13(TRoom = 20, Volume = 0.005, TemperatureStart = 25)', 'Thermal.Radiator r10(n = 1, TRoom = 20, Volume = 0.005, TemperatureStart = 25)'],
        ['connect(ts.y, s13.T_in)', 'connect(ts.y, s10.T_in)', 'connect(s13.ports[1], r13.A)', 'connect(r13.B, out.ports[1])', 'connect(s10.ports[1], r10.A)', 'connect(r10.B, out.ports[2])'],
        7200, 20, "Heat output", "Supply in °C", "Q in kW", ["n 1.3: r13.TSupply, r13.Q", "n 1.0: r10.TSupply, r10.Q"]),
    preview("Room", "A room heated by 2 kW for 12 h, then not: towards 20 K above the outside (UA 100 W/K) and back, with the time constant C/UA = 5.6 h", [
        'Real hours = time/3600 "Time in h"', 'Thermal.Room r(C = 2000, UA = 100, TemperatureStart = 0, Q = if time < 43200 then 2 else 0, QGains = 0, TOutside = 0)'],
        [], 172800, 600, "Heating and cooling", "Time in h", "Temperature in °C", ["room: hours, r.T"]),
    preview("BufferTank", "Charging 500 l at 40 degC from the top with water of 70 degC, 0.1 kg/s (12.5 kW): the warm layer grows downwards, the bottom stays cold until the front reaches it", [
        'Real hours = time/3600 "Time in h"', 'Modelica.Fluid.Sources.MassFlowSource_T src(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, m_flow = 0.1, T = 343.15, nPorts = 1)',
        'Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 1)', 'Thermal.BufferTank t(TemperatureStart = 40, Heater = 0, TAmbient = 20)'],
        ['connect(src.ports[1], t.B)', 'connect(t.A, out.ports[1])'], 7200, 60, "Charging from the top", "Time in h", "Temperature in °C", ["top: hours, t.TTop", "middle: hours, t.T[5]", "bottom: hours, t.TBottom"]),
    preview("CombinedHeatPower", "A start with its return at 50 degC, 0.15 kg/s: the load rises over 10 min, the engine warms to its thermostat first, then its heat reaches the water; stopped after 1 h, the fuel is cut at once", [
        'Real minutes = time/60 "Time in min"', 'Modelica.Fluid.Sources.MassFlowSource_T src(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, m_flow = 0.15, T = 323.15, nPorts = 1)',
        'Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 1)', 'Thermal.CombinedHeatPower c(Run = time > 60 and time < 3660, Load = 100)'],
        ['connect(src.ports[1], c.A)', 'connect(c.B, out.ports[1])'], 4800, 10, "Start and stop", "Time in min", "Power in kW", ["electric: minutes, c.P", "heat to the water: minutes, c.Q", "fuel: minutes, c.Fuel"]),
    preview("WoodStove", "Three hours of fire, its water jacket at 60 degC (0.2 kg/s): the body warms over an hour, the water gets its 6 kW and the room its 4 kW; then the embers", [
        'Real hours = time/3600 "Time in h"', 'Modelica.Fluid.Sources.MassFlowSource_T src(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, m_flow = 0.2, T = 333.15, nPorts = 1)',
        'Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 1)', 'Thermal.WoodStove s(Fire = time < 10800, Power = 100, TRoom = 20)'],
        ['connect(src.ports[1], s.A)', 'connect(s.B, out.ports[1])'], 18000, 60, "A fire and its embers", "Time in h", "Power in kW", ["fire: hours, s.Firepower", "to the water: hours, s.QWater", "to the room: hours, s.QRoom"]),
    preview("HeatPump", "Its heat and power over the air's temperature, -10 to 15 degC, the heating water in at 30 degC, 0.54 kg/s (some 35 degC out): its map, the datasheet's 11.2 kW at 3.05 kW at A2/W35", [
        'Modelica.Fluid.Sources.MassFlowSource_T src(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, m_flow = 0.54, T = 303.15, nPorts = 1)',
        'Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = Modelica.Media.Water.ConstantPropertyLiquidWater, p = 1e5, T = 293.15, nPorts = 1)', 'Thermal.HeatPump hp(Run = true, TAir = -10 + time/100)'],
        ['connect(src.ports[1], hp.A)', 'connect(hp.B, out.ports[1])'], 2500, 5, "Over the air's temperature", "Air temperature in °C", "Power in kW", ["heat: hp.TAir, hp.Q", "electric: hp.TAir, hp.P"]),
    preview("CombustionChamber", "Air of 1 kg/s at 20 degC through it, the burner's heat rising to 1000 kW: its outlet temperature", [
        'Modelica.Fluid.Sources.MassFlowSource_T air(redeclare package Medium = Modelica.Media.Air.DryAirNasa, m_flow = 1, T = 293.15, nPorts = 1)',
        'Modelica.Fluid.Sources.Boundary_pT out(redeclare package Medium = Modelica.Media.Air.DryAirNasa, p = 1e5, T = 293.15, nPorts = 1)',
        'Thermal.CombustionChamber cc(Kvs = 1000, Q = 100*time)'],
        ['connect(air.ports[1], cc.A)', 'connect(cc.B, out.ports[1])'], 10, 0.05, "Outlet temperature", "Q in kW", "T in °C", ["outlet: cc.Q, cc.T"]),
]
# Handling -----------------------------------------------------------------------------------------
# (a station's moving parts in 3D: kinematic on Modelica.Mechanics.MultiBody, each driven where its
# valve or contactor tells it by a Position source; their looks OpenSCAD files of the library's
# Resources, its parameters' names theirs; z up, as OpenSCAD's: a station's world n = {0, 0, -1})
MB = "Modelica.Mechanics.MultiBody."
PI = "Modelica.Constants.pi"
WHITE = "{255, 255, 255}"  # (W is a medium's name by here)
def frame(n, x, desc, b=False):
    """A frame on the icon's bottom edge, at x."""
    return '      %sInterfaces.Frame_%s %s "%s" annotation(Placement(transformation(extent = {{%s, -72}, {%s, -48}})));\n' % (MB, "b" if b else "a", n, desc, fmt(x - 12), fmt(x + 12))
def look(ic, cls, parts=None):
    """The icon's annotation with the class's look: Resources/Handling/<cls>.scad, its parts at their frames,
    each drawn as its Show3D says (block gives the class that parameter)."""
    at = 'file = "modelica://Fabelica/Resources/Handling/%s.scad"' % cls
    parts = [p[:-1] + ", visible = Show3D)" for p in (parts or ['Part(name = "frame_a", frame = "frame_a")'])]
    # (z up, as OpenSCAD's: a look of the class alone stands so)
    return ic[:-1] + ", __fabelica(shape3d(%s%s, up = {0, 0, 1})))" % (at, ", parts = {%s}" % ", ".join(parts) if parts else "")
# (a part whose look may be off: a station's CAD look shows it already, or there is nothing in it to see)
SHOW3D = par("Boolean", "Show3D", "true", "", "Drawn in the 3D view; off: hidden there (a station's CAD look shows it already, or there is nothing in it to see), all else the same")
def part(frame, density=None): return 'Part(name = "%s", frame = "%s"%s)' % (frame, frame, ", density = %s" % density if density else "")
# (a drive's way at a steady speed, held at its ends: x from 0 to `to` while `on`, back while not)
def steady(x, on, to, t_on, t_off):
    return "der(%s) = if %s and %s < %s then %s/max(%s, 0.01) elseif not %s and %s > 0 then -%s/max(%s, 0.01) else 0;\n" % (x, on, x, to, to, t_on, on, x, to, t_off)
SWITCHES = lambda on, off: rout(on[0], pin_r(30), "", on[1], boolean=True) + rout(off[0], pin_r(-30), "", off[1], boolean=True)
KINEMATIC = "Kinematic: it gets where it is told, whatever its load (the force that takes is its drive's)"
K_CYL = "min(1, max(0, Travel/max(Stroke, 1e-9)))"
K_JAW = "min(1, max(0, Opening/max(Stroke, 1e-9)))"
def moving(ext0, ext1, fill=WHITE):
    """A rectangle at ext0 (x1, y1, x2, y2) at the start, at ext1's expressions as the run goes."""
    e = lambda v: "{{%s, %s}, {%s, %s}}" % v
    return "Rectangle(extent = DynamicSelect(%s, %s), lineColor = %s, fillColor = %s, fillPattern = FillPattern.Solid)" % (e(tuple(map(fmt, ext0))), e(ext1), C, fill)
# (a servo's way to its target: at its speed, slowing over its last Speed*TSettle; its target held within its travel)
def servo(x, target, lo, hi):
    return "der(%s) = max(-Speed, min(Speed, (min(%s, max(%s, %s)) - %s)/max(TSettle, 0.001)));\n" % (x, hi, lo, target, x)
# (a mobile robot's share of route leg k it has gone, 0 to 1: its waypoints' places S, the legs' lengths L)
ROUTE_LEG = "min(1, max(0, (Way - S[k])/max(L[k], 1e-9)))"
parts["Handling"] = ('"A station\'s moving parts in 3D, as the PLC sees them: belt conveyor, pneumatic cylinder, swivel drive, parallel gripper, servo linear axis, rotary indexing table; for material flow a workpiece source, a sink, a light barrier, a processing station and a filler, a star wheel and a guide rail, a proximity sensor, an inspection camera and an RFID head, a gripper that carries workpieces and sets one on another (a cap on a bottle), a fixture of one\'s own shape (an STL or STEP file: a CAD part), a frame\'s aluminium slot profiles, workpiece classes (a bottle, a cap) (the workpieces rigid bodies, run beside the model; the machines\' moving parts, a cylinder\'s rod, a table\'s plate, an axis\'s carriage, a swivel\'s arm, move them where the model has them). Kinematic, on Modelica.Mechanics.MultiBody: placed by their frames (world, FixedTranslation, FixedRotation; z up, a station\'s world n = {0, 0, -1}); their looks OpenSCAD files of the library (Resources/Handling), made with their parameters"', [
    block("Conveyor", "Belt conveyor: Run 1 moves its belt along frame_a's x at Speed (its motor's contactor), back along -x with Reverse 1 too (UseReverse: that input there). frame_a at the belt's start, on the floor, z up; its belt's top Height above it. Travel: how far its belt has moved, for what rides on it",
          par("Real", "Length", "1000", "mm", "Length") + par("Real", "Width", "100", "mm", "Belt width") + par("Real", "Height", "300", "mm", "The belt's top above frame_a")
          + par("Real", "Speed", "100", "mm/s", "Belt speed") + par("Real", "RollerRadius", "20", "mm", "Its rollers' radius, at its start and its end (its look; with BeltClearance and BeltThickness its ends' radius to the workpieces: a workpiece comes onto the belt up a curve, goes off it down one)")
          + par("Real", "BeltThickness", "1", "mm", "Its belt's thickness round them (its look, and its ends' radius)")
          + par("Real", "BeltClearance", "0", "mm", "Between its rollers and its belt (its look, and its ends' radius; less than 0: the belt drawn into them)")
          + par("Real", "RollerDrop", "0", "mm", "A second roller at each end, so far below the first, the belt's lower run round it (its look; 0: one roller at each end)")
          + par("Real", "RollerSetback", "0", "mm", "That second roller so far in from the first, along x (its look)")
          + '      parameter Integer Frame = 1 "Its frame (its look): 1 two side profiles on legs beside the belt, its motor at the start; 2 a slot profile 40 x 40 under the belt\'s upper run, its top 9.8 mm under the upper rollers\' axes, at each end two side plates 3 mm thick, a block between them, a countersunk screw and two socket head screws M4 through each plate, drawn for rollers d 20, 21 mm apart, the lower 3 mm in";\n'
          + par("Real", "DriveAt", "0", "mm", "Frame 2: its drive's middle along x, a gearbox under the profile on a plate at its side screwed to it by two M8, its motor beside it (its look; 0: none)")
          + '      parameter Integer DriveSide = 1 "Frame 2: its motor on the side +y, towards the start (1), or turned half round (-1) (its look)";\n'
          + '      parameter Real MotorOffset[2](each unit = "mm") = {0, 0} "Frame 2: its motor and its flange moved so from their place, along x and up (its look)";\n'
          + '      parameter Boolean BracketStart = false "Frame 2: a holder of sheet over the belt\'s end at its start, an M3 through it into each plate (its look)";\n'
          + '      parameter Boolean BracketEnd = false "Frame 2: the same at its end (its look)";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color BeltColor = {38, 38, 38} "Its belt\'s colour";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color ProfileColor = {192, 192, 192} "Its profiles\' colour";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color PartColor = {105, 105, 105} "Its rollers\', end plates\', blocks\' and screws\' colour";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color DriveColor = {70, 130, 180} "Its drive\'s colour";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color BracketColor = {203, 203, 203} "Its end holders\' colour";\n' + SHOW3D
          + rin("Run", pin_l(0), "", "1: runs (its motor's contactor)", boolean=True)
          # (an input of its own only where it is used: a Conveyor of a diagram from before it, or of
          # another tool, leaves none open)
          + '      parameter Boolean UseReverse = false "Reverse as an input: its motor\'s reversing contactor" annotation(Evaluate = true);\n'
          + rin("Reverse", pin_l(-40), "", "1: runs backwards, along -x (its motor's reversing contactor)", boolean=True).replace(' Reverse "', ' Reverse if UseReverse "')
          + frame("frame_a", -60, "The belt's start, on the floor; z up")
          + "      Real Travel(unit = \"mm\", start = 0) \"How far its belt has moved\";\n",
          "      der(Travel) = if Run then (if back then -Speed else Speed) else 0;\n"
          "      connect(Reverse, back);\n"
          "      if not UseReverse then\n        back = false;\n      end if;\n"
          "      // (a look, as Visualizers.FixedShape: no force, no torque)\n"
          "      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(ell("{{-80, 20}, {-40, -20}}"), ell("{{40, 20}, {80, -20}}"), line([(-60, 20), (60, 20)]), line([(-60, -20), (60, -20)]),
                        poly([(-30, 42), (20, 42), (20, 50), (40, 36), (20, 22), (20, 30), (-30, 30), (-30, 42)], fill=state("Run"))), "Conveyor"),
          protected='      Interfaces.BooleanInput back "Reverse where it is used, else false (what the run reads)";\n'),
    # (material flow, fabelica#29: workpieces as rigid bodies of Rapier, run beside the model; these
    # parts set where they come and go and see them, Conveyors carry them; a part's outputs the run
    # sets through its Flow… variable, which prepare.rs binds to the run's input `flow__<inst>__…`)
    'type WiringDuctSize = enumeration(W40x40 "40 wide, 40 high with its lid", W40x60 "40 wide, 60 high with its lid") "A slotted wiring duct\'s size (mm)";\n',
    'type CylinderLook = enumeration(Standard "A housing Bore + 14 mm square, its rod", Slide "A rodless linear drive: a profile 45 x 45, its slide 105 long on top", Compact "A compact cylinder: its body Bore + 18 mm square with T-slots, Length long, its rod out 6 mm at Travel 0", RotaryLinear "Only the rod of a rotary-linear unit, d 12, 278 long, its end 20 mm out at Travel 0: its housing the Swivel\'s Look RotaryLinear") "How a Cylinder looks";\n',
    'type SwivelLook = enumeration(Standard "A column, its drive at the top, an arm", RotaryLinear "A rotary-linear unit\'s housing 69 x 69 x 193 up from frame_a, its fixing plate, its stroke\'s magnetic switches, its turn\'s inductive sensors and the flag they sense") "How a Swivel looks";\n',
    'type GripperLook = enumeration(Standard "A box for its body, a slide and a finger for each jaw", Parallel "A parallel gripper: its body behind frame_a, its centring sleeves, each jaw\'s slide and finger", Cap "A parallel gripper for screw caps: its body round frame_a, its flange 58.65 mm behind it, each jaw\'s finger sitting on a cap d 42") "How a Gripper looks";\n',
    'type RfidLook = enumeration(Box "A box 24 x 40 x 40 behind its face", M18 "A cylindrical head M18 x 1, 63.5 long behind its face, two hex nuts on it, its plug M8 at its back") "How an Rfid head looks";\n',
    'type ProximityLook = enumeration(Cylinder "A cylinder 18 mm across, 60 long", LaserOnPost "A laser sensor 4 mm across, 17 long, through the top of a post 12 mm across", Reflex "A diffuse reflective sensor in a housing 20 x 31.3 x 11 mm, its window side at the face") "How a Proximity sensor looks";\n',
    'type ProfileSection = enumeration(S20x20 "20 x 20, slots 5", S40x20 "40 x 20, slots 8", S40x40 "40 x 40, slots 8", S50x50 "50 x 50, slots 10", S80x40 "80 x 40, slots 8", S160x16 "160 x 16, slots 8") "An aluminium slot profile\'s section (mm): its first number across, its second up";\n',
    'type Distribution = enumeration(Fixed "Always the mean", Exponential "Exponential with the mean (arrivals: a Poisson process)", Uniform "Uniform within the mean +- Spread") "How a time of the material flow is drawn: a WorkpieceSource\'s arrivals, a Station\'s processing (a run\'s seed, --seed, draws them)";\n',
    'type WorkpieceShape = enumeration(Box "A box: Length along x, Width across, Height up", Cylinder "A cylinder standing: Diameter, Height") "What a workpiece class is to the material flow\'s physics: its look may be any";\n',
    'type WorkpieceMaterial = enumeration(Plastic "Plastic: a cube, a class without a Material", Glass "Glass", Metal "Metal: what an inductive Proximity sensor sees") "What a workpiece is made of";\n',
    'type FixtureCollision = enumeration(Mesh "Its triangles as they are: exact, slow where a workpiece has many of them near it", Hulls "Each of its parts (triangles joined at their corners) its convex hull: fastest, a part hollow towards the workpieces filled; for what they do not come near", Convex "In convex pieces: each of its parts (triangles joined at their corners) its convex hull where it is convex, any other cut into prisms between the heights where its outline changes: fast, exact where its faces stand or lie, within 0.2 mm on a slope") "What a Fixture\'s file is to the material flow\'s physics";\n',
    'type SensingPrinciple = enumeration(Optical "A diffuse light sensor: anything within its range", Ultrasonic "An ultrasonic sensor: anything, its Distance as a level or a gap", Inductive "An inductive sensor: metal workpieces only", Capacitive "A capacitive sensor: anything") "How a Proximity sensor senses";\n',
    block("Bottle", "Workpiece class for material flow, not placed: a WorkpieceSource lets bottles of it go (its Workpiece the name Fabelica.Handling.Bottle); a cylinder of Diameter and Height standing, its heel rounded by EdgeRadius, its Mass empty, holding Volume ml, sliding with its Friction (a class without one: 0.8, a cube's). A Filler fills it, a LightBarrier's Content tells what it holds; its look a glass with its content, shown as full as it is: a body up to BodyHeight, a shoulder ShoulderHeight high, a neck of NeckDiameter (to the physics as wide as the body, which only a cap set on it comes near). A class of one's own: a model with these parameters and a look (shape3d) of parts glass and content, its bottom's middle at the look's origin, z up",
          par("WorkpieceShape", "Shape", "WorkpieceShape.Cylinder", "", "Its shape to the physics: a cylinder standing") + par("Real", "Diameter", "60", "mm", "Diameter") + par("Real", "Height", "150", "mm", "Height")
          + par("Real", "Mass", "0.15", "kg", "Its mass, empty") + par("Real", "Volume", "250", "ml", "What it holds")
          + par("WorkpieceMaterial", "Material", "WorkpieceMaterial.Glass", "", "What it is made of: an inductive Proximity sensor does not see glass")
          + par("Real", "Friction", "0.3", "", "Its friction (as glass on steel, on a plastic belt): on what it meets the lower of the two counts; a tall one on a belt of more than its radius over its centre of mass's height tips")
          + par("Real", "EdgeRadius", "4", "mm", "Its heel's rounding to the physics, as a glass bottle's: it rides up onto a belt 1 mm thick on the plate it stands on, as a real one does; a class without one: 1 mm, as a cube's")
          + par("Real", "BodyHeight", "102", "mm", "Its body, Diameter across, up to here (its look)") + par("Real", "ShoulderHeight", "30", "mm", "Its shoulder from there up to its neck (its look)")
          + par("Real", "NeckDiameter", "24", "mm", "Its neck's diameter, up to Height (its look)"),
          "",
          look(block_ic(rect("{{-16, 40}, {16, -40}}"), rect("{{-16, 0}, {16, -40}}", fill="{37, 99, 235}"), rect("{{-6, 52}, {6, 40}}")), "Bottle", ['Part(name = "glass", frame = "", opacity = 0.35)', 'Part(name = "content", frame = "")'])),
    block("Fab21Bottle", "Workpiece class for material flow, not placed: the glass bottle of the Fab21 model factory's bottling station (B1), as its CAD data has it, 42.1 mm across, 76.6 mm high, holding 70 ml; a WorkpieceSource lets bottles of it go (its Workpiece the name Fabelica.Handling.Fab21Bottle); a cylinder of Diameter and Height standing, its heel rounded by EdgeRadius, its Mass empty, holding Volume ml, sliding with its Friction (a class without one: 0.8, a cube's). A Filler fills it, a LightBarrier's Content tells what it holds; its look a glass with its content, shown as full as it is: a body up to BodyHeight, a shoulder ShoulderHeight high, a neck of NeckDiameter (to the physics as wide as the body, which only a cap set on it comes near). A class of one's own: a model with these parameters and a look (shape3d) of parts glass and content, its bottom's middle at the look's origin, z up",
          par("WorkpieceShape", "Shape", "WorkpieceShape.Cylinder", "", "Its shape to the physics: a cylinder standing") + par("Real", "Diameter", "42.1", "mm", "Diameter") + par("Real", "Height", "76.6", "mm", "Height")
          + par("Real", "Mass", "0.044", "kg", "Its mass, empty: 17.5 cm3 of glass") + par("Real", "Volume", "70", "ml", "What it holds")
          + par("WorkpieceMaterial", "Material", "WorkpieceMaterial.Glass", "", "What it is made of: an inductive Proximity sensor does not see glass")
          + par("Real", "Friction", "0.6", "", "Its friction (glass on a belt's rubber): on what it meets the lower of the two counts (a dead plate's, a guide's)")
          + par("Real", "EdgeRadius", "4", "mm", "Its heel's rounding to the physics, as a glass bottle's: it rides up onto a belt 1 mm thick on the plate it stands on, as a real one does; a class without one: 1 mm, as a cube's")
          + par("Real", "BodyHeight", "56", "mm", "Its body, Diameter across, up to here (its look)") + par("Real", "ShoulderHeight", "4", "mm", "Its shoulder from there up to its neck (its look)")
          + par("Real", "NeckDiameter", "35.2", "mm", "Its neck's diameter, up to Height (its look)"),
          "",
          look(block_ic(rect("{{-16, 40}, {16, -40}}"), rect("{{-16, 0}, {16, -40}}", fill="{37, 99, 235}"), rect("{{-6, 52}, {6, 40}}")), "Bottle", ['Part(name = "glass", frame = "", opacity = 0.35)', 'Part(name = "content", frame = "")'])),
    block("Cap", "Workpiece class for material flow, not placed: a screw cap, a cylinder of Diameter and Height standing; a WorkpieceSource lets caps go (its Workpiece the name Fabelica.Handling.Cap), into a magazine. A Gripper carries one and sets it down on a bottle: let go on another workpiece's top, its middle over that one's axis, it joins it, the two ride as one and the lower one is closed (a Camera's Closed)",
          par("WorkpieceShape", "Shape", "WorkpieceShape.Cylinder", "", "Its shape to the physics: a cylinder standing") + par("Real", "Diameter", "30", "mm", "Diameter") + par("Real", "Height", "15", "mm", "Height")
          + par("Real", "Mass", "0.01", "kg", "Its mass") + par("WorkpieceMaterial", "Material", "WorkpieceMaterial.Plastic", "", "What it is made of")
          + par("Real", "Friction", "0.4", "", "Its friction (plastic)") + par("Real", "EdgeRadius", "1", "mm", "Its edges' rounding to the physics"),
          "",
          look(block_ic(rect("{{-30, 20}, {30, -20}}", fill="{220, 38, 38}"), *[line([(x, 20), (x, -20)]) for x in (-18, -6, 6, 18)]), "Cap", ['Part(name = "cap", frame = "")'])),
    block("Fab21Cap", "Workpiece class for material flow, not placed: the white screw cap of the Fab21 model factory's bottling station (B1), as its CAD data has it, 41.9 mm across, 25 mm high, its skirt 7.7 mm down round a Fab21Bottle's neck; to the physics the 17.3 mm of it above the bottle's top, a cylinder of Diameter and Height standing; a WorkpieceSource lets caps of it go (its Workpiece the name Fabelica.Handling.Fab21Cap). As a Cap: a Gripper carries one and sets it on a bottle, where it joins it",
          par("WorkpieceShape", "Shape", "WorkpieceShape.Cylinder", "", "Its shape to the physics: a cylinder standing") + par("Real", "Diameter", "41.9", "mm", "Diameter") + par("Real", "Height", "17.3", "mm", "Its part above the bottle's top")
          + par("Real", "Mass", "0.005", "kg", "Its mass: white plastic") + par("WorkpieceMaterial", "Material", "WorkpieceMaterial.Plastic", "", "What it is made of")
          + par("Real", "Friction", "0.4", "", "Its friction (plastic)") + par("Real", "EdgeRadius", "1", "mm", "Its edges' rounding to the physics"),
          "",
          look(block_ic(rect("{{-30, 20}, {30, -20}}", fill="{255, 255, 255}"), rect("{{-26, -20}, {26, -32}}")), "Fab21Cap", ['Part(name = "cap", frame = "")'])),
    block("WorkpieceSource", "Workpiece source for material flow: lets go a cube of Size and Mass at frame_a, its bottom there, or a workpiece of the class Workpiece names (Fabelica.Handling.Bottle, or one of the folder's: its shape, size, mass and look), every Period s from the start (Period 0: at each rising edge of Release), or at random as Arrivals says (exponential with the mean Period, uniform within Period +- Spread; a run's seed, --seed, makes them), of kind 1 or 2 (Share2), as a magazine: one asked while the last still lies there waits until its place is free; Count: how many so far. The workpieces are rigid bodies (Rapier, run beside the model): Conveyors carry them, LightBarriers see them, Stations process them, a Cylinder's Plate pushes them, a WorkpieceSink takes them away (parts at the diagram's top level, as SPICE and MCU blocks). Release is read at each of the run's steps: a pulse shorter than the Interval may be missed. frame_a above a belt, z up",
          par("Real", "Size", "50", "mm", "The cube's edge") + par("Real", "Mass", "0.2", "kg", "Its mass") + par("Real", "Period", "2", "s", "Every so many seconds from the start (the mean where Arrivals is random); 0: at Release only")
          + par("Distribution", "Arrivals", "Distribution.Fixed", "", "Fixed, or at random: exponential, uniform") + par("Real", "Spread", "0.5", "s", "Uniform arrivals: within Period +- Spread")
          + par("Real", "Share2", "0", "", "The share of workpieces of kind 2, 0 to 1, drawn for each (the others kind 1): a LightBarrier's Kind says which, the 3D view shows them blue")
          + '      parameter String Workpiece = "" "The class of the workpieces it lets go (Fabelica.Handling.Bottle, one of the folder\'s): its shape, size, mass and look; empty: a cube of Size and Mass";\n'
          + SHOW3D
          + rin("Release", pin_l(0), "", "1: lets one go (its rising edge), where Period is 0", boolean=True)
          + rout("Count", pin_r(0), "", "How many it let go")
          + frame("frame_a", -60, "Where it lets go: the workpiece's bottom, z up")
          + '      Real FlowCount = 0 "How many it let go (the run sets it)";\n',
          "      Count = FlowCount;\n      // (a look, as Visualizers.FixedShape: no force, no torque)\n      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(rect("{{-30, 40}, {30, -20}}"), line([(-30, -20), (30, -20)]), text("{{-80, -26}, {80, -50}}", None, VALUE, 'String(Count, format = ".0f")')), "WorkpieceSource")),
    block("WorkpieceSink", "Workpiece sink for material flow: takes away each workpiece that comes into its box, as a bin at a belt's end: Length along frame_a's x, Width across, Height up from frame_a (frame_a at the middle of its bottom); Count: how many. See WorkpieceSource",
          par("Real", "Length", "300", "mm", "Its box along x") + par("Real", "Width", "300", "mm", "Its box across") + par("Real", "Height", "200", "mm", "Its box up from frame_a") + SHOW3D
          + rout("Count", pin_r(0), "", "How many it took away")
          + frame("frame_a", -60, "The middle of its bottom, z up")
          + '      Real FlowCount = 0 "How many it took away (the run sets it)";\n',
          "      Count = FlowCount;\n      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(line([(-40, 30), (-30, -20)]), line([(-30, -20), (30, -20)]), line([(30, -20), (40, 30)]), text("{{-80, -26}, {80, -50}}", None, VALUE, 'String(Count, format = ".0f")')), "WorkpieceSink")),
    block("LightBarrier", "Light barrier for material flow, through-beam: its beam along frame_a's y, Width long, frame_a at its middle (above a belt, at a workpiece's height, z up); Blocked while a workpiece is in the beam, as its receiver's output; over a run's step where one was in it at any time of the step, a pass shorter than the Interval too; Kind: that workpiece's kind (a sensor that tells them apart: colour, RFID), Content: what it holds (a fill level sensor). See WorkpieceSource",
          par("Real", "Width", "200", "mm", "The beam's length, from emitter to receiver")
          + par("String", "Attribute", '""', "", "A parameter of the workpieces' class (Priority, Volume …): Value is it for the workpiece in the beam; empty: none")
          + rout("Blocked", pin_r(20), "", "1: a workpiece in the beam", boolean=True)
          + rout("Value", pin_r(50), "", "Attribute of the workpiece in the beam (its class's parameter); 0: none, or a workpiece of no such parameter")
          + '      Interfaces.IntegerOutput Kind "The kind of the workpiece in the beam, 1 or 2 (WorkpieceSource.Share2); 0: none" annotation(Placement(transformation(extent = %s)));\n' % pin_r(-20)
          + rout("Content", pin_r(-50), "ml", "What the workpiece in the beam holds (a Filler's), in ml; 0: none")
          + frame("frame_a", -60, "The beam's middle; the beam along y, z up")
          + '      Real FlowBlocked = 0 "1 while a workpiece is in the beam (the run sets it)";\n'
          + '      Real FlowKind = 0 "The kind of the workpiece in the beam (the run sets it)";\n      Real FlowContent = 0 "What the workpiece in the beam holds, ml (the run sets it)";\n      Real FlowValue = 0 "Its Attribute (the run sets it)";\n',
          "      Blocked = FlowBlocked > 0.5;\n      Kind = if FlowKind > 1.5 then 2 elseif FlowKind > 0.5 then 1 else 0;\n      Content = FlowContent;\n      Value = FlowValue;\n      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(rect("{{-70, 30}, {-50, -30}}"), rect("{{50, 30}, {70, -30}}"), line([(-50, 0), (50, 0)], color="{220, 38, 38}"), ell("{{52, 8}, {68, -8}}", fill=state("Blocked"))), "LightBarrier")),
    block("Station", "Processing station for material flow, on a belt: the workpiece whose middle reaches frame_a is held there (clamped: those behind it wait on the running belt, a queue) for its processing time, ProcessTime as Times draws it (fixed, exponential with that mean, uniform within ProcessTime +- Spread), then let go; one it let go is not taken again. Failures: after an operating time drawn exponential with the mean MTBF (0: none) it is down for one drawn with the mean MTTR, its processing paused. Setup: it starts set up for kind 1; a workpiece of the other kind (WorkpieceSource.Share2) waits SetupTime first while it sets up for that kind (0: none). Busy while it processes, Setup while it sets up, Down while it is down, Count: how many it finished. A run's statistics give its shares of the time busy, setting up, blocked (the workpiece it let go held up by those ahead), starved (nothing to do) and down. frame_a at the place's middle on the belt's top, x along the belt, z up. See WorkpieceSource",
          par("Real", "ProcessTime", "1", "s", "Its processing time (the mean where Times is random)") + par("Distribution", "Times", "Distribution.Fixed", "", "Fixed, or at random: exponential, uniform")
          + par("Real", "Spread", "0.2", "s", "Uniform times: within ProcessTime +- Spread")
          + par("Real", "MTBF", "0", "s", "Mean operating time between failures; 0: it never fails") + par("Real", "MTTR", "30", "s", "Mean time to repair")
          + par("Real", "SetupTime", "0", "s", "Its setup for a workpiece of another kind than the one before (it starts set up for kind 1); 0: none")
          + par("Integer", "WorkerPool", "0", "", "It needs a worker of the Workers of this Pool for its setup and its processing; 0: none")
          + par("Real", "Length", "120", "mm", "Its place along the belt (its look)") + par("Real", "Width", "200", "mm", "Its frame across the belt (its look)")
          + par("Real", "Clearance", "200", "mm", "Free height under its tool, above the belt: a workpiece taller than it hits the tool")
          + rout("Busy", pin_r(30), "", "1: processing", boolean=True) + rout("Down", pin_r(0), "", "1: failed, being repaired", boolean=True)
          + rout("Count", pin_r(-30), "", "How many it finished") + rout("Setup", pin_r(-50), "", "1: setting up for another kind", boolean=True)
          + frame("frame_a", -60, "The place's middle on the belt's top; x along the belt, z up")
          + '      Real FlowBusy = 0 "1 while it processes (the run sets it)";\n      Real FlowDown = 0 "1 while it is down (the run sets it)";\n      Real FlowCount = 0 "How many it finished (the run sets it)";\n      Real FlowSetup = 0 "1 while it sets up (the run sets it)";\n',
          "      Busy = FlowBusy > 0.5;\n      Down = FlowDown > 0.5;\n      Count = FlowCount;\n      Setup = FlowSetup > 0.5;\n      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(rect("{{-60, 40}, {60, -20}}", fill=state("Busy")), line([(-80, -20), (80, -20)]), text("{{-80, -26}, {80, -50}}", None, VALUE, 'String(Count, format = ".0f")')), "Station")),
    block("Stopper", "Stopper for material flow, on a belt: while Stop is 1 it holds the workpiece whose middle reaches frame_a (those behind it wait on the running belt); Stop 0 lets it go, and while Stop is 0 the workpieces pass. One it let go is not held again. Holding: 1 while it holds one. By the model's own logic it lets the workpieces of two lines onto one belt by turns (a merge), or one at a time into a station. frame_a at its place on the belt's top, x along the belt, z up. See WorkpieceSource",
          par("Real", "Width", "200", "mm", "Across the belt: the workpieces within it are held (its look's post beside it)")
          + rin("Stop", pin_l(0), "", "1: holds the next workpiece that reaches its place; 0: lets it go", boolean=True)
          + rout("Holding", pin_r(0), "", "1: it holds a workpiece", boolean=True)
          + frame("frame_a", -60, "Its place on the belt's top; x along the belt, z up")
          + '      Real FlowHolding = 0 "1 while it holds one (the run sets it)";\n',
          "      Holding = FlowHolding > 0.5;\n      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(rect("{{-10, 40}, {10, -20}}", fill=state("Holding")), line([(-80, -20), (80, -20)]), rect("{{-60, 0}, {-20, -20}}")), "Stopper")),
    block("Workers", "Workers for material flow: Count workers, Pool their number. A Station whose WorkerPool is that number needs one of them for its setup and its processing: it holds its workpiece and waits while none is free, and lets the worker go when it lets the workpiece go. Free workers go to the stations in the order they asked (first come, first served); a worker is at a station as soon as it is free (no walking times). Busy: how many work now. A run's statistics give their utilization (those working, on average, over Count) and each station's share of the time waiting for a worker. Their look: Count figures beside one another along frame_a's y, frame_a at the first one's feet, z up. See Station",
          par("Integer", "Pool", "1", "", "Their number: the Stations whose WorkerPool is this take their workers from them")
          + par("Integer", "Count", "1", "", "How many workers")
          + rout("Busy", pin_r(0), "", "How many work now")
          + frame("frame_a", -60, "Where they stand, z up")
          + '      Real FlowBusy = 0 "How many work (the run sets it)";\n',
          "      Busy = FlowBusy;\n      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(ell("{{-12, 44}, {12, 20}}"), line([(0, 20), (0, -20)]), line([(-24, 8), (24, 8)]), line([(0, -20), (-16, -50)]), line([(0, -20), (16, -50)]), text("{{40, 10}, {96, -14}}", None, VALUE, 'String(Busy, format = ".0f")')), "Workers")),
    block("Buffer", "Buffer for material flow, a stretch of a belt: the workpieces on it, Length along frame_a's x from frame_a (its entry, on the belt's top), within Width across, wait there in the order they came (FIFO) where something ahead holds them up (a Station, a gate further on). Level: how many are on it now (their rear edges past its entry, their middles not past its end). Capacity: at most so many; one more coming while it is full is held at its entry (a gate: those behind it wait on the belt before it) until one leaves; 0: as many as fit on its Length. Full: as many on it as its Capacity; Count: how many left it. A run's statistics give its level on average and at most, its share of the time full and the time a workpiece spent on it. frame_a at its entry on the belt's top, x along the belt, z up. See WorkpieceSource",
          par("Real", "Length", "1000", "mm", "Its stretch along the belt from frame_a") + par("Real", "Width", "200", "mm", "Across the belt: the workpieces within it count")
          + par("Integer", "Capacity", "0", "", "At most so many on it, the next held at its entry; 0: as many as fit on its Length")
          + rout("Level", pin_r(30), "", "How many are on it now") + rout("Full", pin_r(0), "", "1: as many on it as its Capacity", boolean=True)
          + rout("Count", pin_r(-30), "", "How many left it")
          + frame("frame_a", -60, "Its entry on the belt's top; x along the belt, z up")
          + '      Real FlowLevel = 0 "How many are on it (the run sets it)";\n      Real FlowFull = 0 "1 while it is full (the run sets it)";\n      Real FlowCount = 0 "How many left it (the run sets it)";\n',
          "      Level = FlowLevel;\n      Full = FlowFull > 0.5;\n      Count = FlowCount;\n      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(rect("{{-70, 20}, {-40, -10}}", fill=state("Full")), rect("{{-25, 20}, {5, -10}}"), rect("{{20, 20}, {50, -10}}"), line([(-80, -20), (80, -20)]), text("{{-80, -26}, {80, -50}}", None, VALUE, 'String(Level, format = ".0f")')), "Buffer")),
    block("Filler", "Filling station for material flow, on a belt: the workpiece whose middle reaches frame_a is held there (as a Station's: those behind it wait) while the model fills it, Fill ml/s flowing into it (a valve's, a dosing piston's flow, of the model's own process); a rising edge of Release lets it go. Holding while it holds one, Content: what that one holds (ml), Kind: its kind, Count: how many it let go. What is more than the workpiece's Volume spills (the run's statistics say how much); one of no Volume (a cube) holds all it gets. frame_a at the place's middle on the belt's top, x along the belt, z up. See WorkpieceSource",
          par("Real", "Length", "120", "mm", "Its place along the belt (its look)") + par("Real", "Width", "200", "mm", "Its frame across the belt (its look)")
          + par("Boolean", "Hold", "true", "", "true: it holds the workpiece while it fills it (on a belt); false: it fills the one standing under it, which something else holds there (a star wheel's pocket, a stopper), and Release does nothing")
          + rin("Fill", pin_l(30), "ml/s", "What flows into the workpiece it holds, ml/s") + rin("Release", pin_l(-30), "", "1: lets the workpiece go (its rising edge)", boolean=True)
          + rout("Holding", pin_r(40), "", "1: it holds a workpiece", boolean=True) + rout("Content", pin_r(10), "ml", "What the workpiece it holds holds, ml")
          + '      Interfaces.IntegerOutput Kind "The kind of the workpiece it holds, 1 or 2; 0: none" annotation(Placement(transformation(extent = %s)));\n' % pin_r(-20)
          + rout("Count", pin_r(-50), "", "How many it let go")
          + frame("frame_a", -60, "The place's middle on the belt's top; x along the belt, z up")
          + '      Real FlowHolding = 0 "1 while it holds one (the run sets it)";\n      Real FlowContent = 0 "What that one holds, ml (the run sets it)";\n      Real FlowKind = 0 "Its kind (the run sets it)";\n      Real FlowCount = 0 "How many it let go (the run sets it)";\n',
          "      Holding = FlowHolding > 0.5;\n      Content = FlowContent;\n      Kind = if FlowKind > 1.5 then 2 elseif FlowKind > 0.5 then 1 else 0;\n      Count = FlowCount;\n      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(rect("{{-20, 50}, {20, 10}}", fill=state("Holding")), line([(0, 10), (0, -10)]), line([(-80, -20), (80, -20)]), text("{{-80, -26}, {80, -50}}", None, VALUE, 'String(Content, format = ".0f") + " ml"')), "Filler")),
    # (sensors for material flow: a diffuse one by a ray, a camera's and an RFID head's fields; their
    # outputs, as a barrier's, set by the run through their Flow… variables)
    block("Proximity", "Proximity sensor for material flow, diffuse: it looks along frame_a's x from frame_a, its face, up to Range. Present while it sees something there, Distance how far it is (Range where nothing). Principle Optical, Ultrasonic or Capacitive: it sees anything solid, a workpiece, a belt, a machine part, so aim it where only the workpieces come within Range; Inductive: metal workpieces only (their class's Material). As a barrier's, Present over a run's step where it saw something at any time of the step, Distance the last it saw in the step (Range where it saw nothing). frame_a at its face, x its axis, on a frame that does not move: its beam stays where the run starts it; its face clear of other parts (inside one it sees that one, at 0)",
          par("Real", "Range", "100", "mm", "How far it sees") + par("SensingPrinciple", "Principle", "SensingPrinciple.Optical", "", "Optical, Ultrasonic, Capacitive: anything; Inductive: metal workpieces only")
          + '      parameter ProximityLook Look = ProximityLook.Cylinder "How it looks: a cylinder 18 mm across; a laser sensor 4 mm across through the top of a post, its axis 12.9 mm behind the face, the post down along -z; or a diffuse reflective sensor, its window side at the face, z its top";\n'
          + par("Real", "PostLength", "40", "mm", "LaserOnPost: its post's length, its top 5 mm above the sensor's axis")
          + '      parameter Boolean Clamp = false "LaserOnPost: the clamp that holds the post (a block 28 x 16 x 12 mm slit to its bore, a screw across the slit)";\n'
          + par("Real", "ClampAt", "0", "mm", "LaserOnPost: the clamp's underside above the post's foot")
          + par("Real", "ClampTurn", "0", "deg", "LaserOnPost: the clamp turned so about the post (z) from where its slit points along -y")
          + '      parameter Boolean ClampFlip = false "LaserOnPost: the clamp upside down";\n'
          + '      parameter Boolean Bracket = false "Reflex: the angle of sheet it sits on, its leg down";\n'
          + rout("Present", pin_r(30), "", "1: it sees something within Range", boolean=True) + rout("Distance", pin_r(-30), "mm", "How far what it sees is; Range where nothing")
          + frame("frame_a", -60, "Its face; x its axis")
          + '      Real FlowPresent = 0 "1 while it sees something (the run sets it)";\n      Real FlowDistance = 0 "How far, mm (the run sets it)";\n',
          "      Present = FlowPresent > 0.5;\n      Distance = if FlowPresent > 0.5 then FlowDistance else Range;\n      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(rect("{{-70, 20}, {10, -20}}", fill=STEEL), rect("{{10, 14}, {24, -14}}", fill=state("Present")), line([(30, 0), (80, 0)], color="{220, 38, 38}")), "Proximity")),
    block("Camera", "Inspection camera for material flow: it checks the workpiece in its field, a box Length along frame_a's x, Width across, Height up from frame_a (frame_a at the place's middle on the belt's top or a table's, as a Station's). Present while one is in it, Kind its kind (1, 2: WorkpieceSource.Share2, a bad one; 2 too where a part set on it is), Content what it holds (ml, a Filler's): its fill level, Closed whether a part, a cap, is set on it. As a barrier's, over a run's step where one was in it at any time of the step. Its look the camera above the field. frame_a on a frame that does not move: its field stays where the run starts it",
          par("Real", "Length", "80", "mm", "Its field along x") + par("Real", "Width", "80", "mm", "Its field across") + par("Real", "Height", "200", "mm", "Its field up from frame_a")
          + rout("Present", pin_r(40), "", "1: a workpiece in its field", boolean=True)
          + '      Interfaces.IntegerOutput Kind "The kind of the workpiece in its field, 1 or 2, 2 where a part set on it is of kind 2; 0: none" annotation(Placement(transformation(extent = %s)));\n' % pin_r(10)
          + rout("Content", pin_r(-20), "ml", "What the workpiece in its field holds, ml")
          + rout("Closed", pin_r(-50), "", "1: a part (a cap) is set on it", boolean=True)
          + frame("frame_a", -60, "Its field's middle at its bottom; x along the way, z up")
          + '      Real FlowPresent = 0 "1 while one is in its field (the run sets it)";\n      Real FlowKind = 0 "Its kind (the run sets it)";\n      Real FlowContent = 0 "What it holds, ml (the run sets it)";\n      Real FlowClosed = 0 "1 where a part is set on it (the run sets it)";\n',
          "      Present = FlowPresent > 0.5;\n      Kind = if FlowKind > 1.5 then 2 elseif FlowKind > 0.5 then 1 else 0;\n      Content = FlowContent;\n      Closed = FlowClosed > 0.5;\n      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(rect("{{-40, 40}, {30, 0}}", fill=STEEL), rect("{{30, 30}, {50, 10}}", fill=state("Present")), line([(40, 0), (10, -40)], color="{220, 38, 38}"), line([(40, 0), (70, -40)], color="{220, 38, 38}")), "Camera")),
    block("Rfid", "RFID read/write head for material flow: every workpiece carries a tag. It reads the one in its field, a box Range long along frame_a's x from frame_a, its face, Range across and up: Present while one is in it, Uid that workpiece's number (its own, from 1), Data what was last written to its tag (0: nothing yet). A rising edge of Write writes Value to the tag in its field. As a barrier's, over a run's step where one was in it at any time of the step; Write is read at each of the run's steps. frame_a at its face, x towards the workpieces, on a frame that does not move: its field stays where the run starts it",
          par("Real", "Range", "40", "mm", "How far it reaches")
          + '      parameter RfidLook Look = RfidLook.Box "How it looks: a box behind its face, or a cylindrical head M18 along -x from its face";\n'
          + rin("Write", pin_l(30), "", "1: writes Value to the tag in its field (its rising edge)", boolean=True) + rin("Value", pin_l(-30), "", "What Write writes")
          + rout("Present", pin_r(40), "", "1: a tag in its field", boolean=True)
          + rout("Uid", pin_r(0), "", "The number of the workpiece in its field (from 1); 0: none")
          + rout("Data", pin_r(-40), "", "What was last written to its tag; 0: nothing, or none in its field")
          + frame("frame_a", -60, "Its face; x towards the workpieces")
          + '      Real FlowPresent = 0 "1 while a tag is in its field (the run sets it)";\n      Real FlowUid = 0 "Its number (the run sets it)";\n      Real FlowData = 0 "Its data (the run sets it)";\n',
          "      Present = FlowPresent > 0.5;\n      Uid = FlowUid;\n      Data = FlowData;\n      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(rect("{{-50, 40}, {10, -40}}", fill=STEEL), rect("{{10, 30}, {20, -30}}", fill=state("Present")), line([(30, 20), (40, 0), (30, -20)]), line([(45, 30), (60, 0), (45, -30)])), "Rfid")),
    block("Cylinder", "Pneumatic cylinder, double acting, on a 5/2 valve: Extend 1 runs its rod out by Stroke within TExtend, 0 back in within TRetract, each at a steady speed (as its exhaust throttles set it); its end switches. Its axis along frame_a's x: frame_a at its housing's back, frame_b at its rod's end (Look Slide: a rodless linear drive, frame_b on its slide's top, the slide SlideAt from frame_a at Travel 0; Look Compact: a compact cylinder Length long, frame_b at its rod's end). " + KINEMATIC,
          par("Real", "Stroke", "100", "mm", "Stroke") + par("Real", "Bore", "32", "mm", "Bore: the piston's diameter") + par("Real", "RodDiameter", "12", "mm", "Rod diameter")
          + par("Real", "Plate", "0", "mm", "A square plate at the rod's end, its edge (0: none): in a material flow the rod's end, with its plate, pushes the workpieces (a pusher, a diverter)")
          + par("Real", "TExtend", "0.5", "s", "Time to run out") + par("Real", "TRetract", "0.5", "s", "Time to run in")
          + '      parameter CylinderLook Look = CylinderLook.Standard "How it looks: a housing and its rod; or a rodless linear drive (Slide), its profile 45 x 45 along x, its slide on its +z side, the slide\'s leg along +y, frame_b on the slide\'s top, in its middle; or only a rotary-linear unit\'s rod (RotaryLinear), frame_b at its end";\n'
          + par("Real", "Length", "400", "mm", "Look Slide: its profile's length with its two end caps, 25 each; Look Compact: its body's length")
          + par("Real", "SlideAt", "79.1", "mm", "Look Slide: the slide's middle at Travel 0, from frame_a along x (79.1: against its end cap)")
          + '      parameter Real SwitchAt[:](each unit = "mm") = zeros(0) "Look Slide: its magnetic switches, in the slot of its -y face, each so far from frame_a along x (its plug\'s end towards frame_a)";\n'
          + rin("Extend", pin_l(0), "", "1: out, 0: in (its valve's coil)", boolean=True)
          + SWITCHES(("IsExtended", "End switch: out"), ("IsRetracted", "End switch: in"))
          + frame("frame_a", -60, "Its housing's back; its axis along x") + frame("frame_b", 60, "Its rod's end", b=True)
          + "      Real Travel(unit = \"mm\", start = 0) \"The rod's travel: 0 in, Stroke out\";\n"
          + "      %sParts.Body rod(m = 7850*%s/4*(RodDiameter/1000)^2*(Housing + RodOut)/1000, r_CM = {(Housing + RodOut)/2000, 0, 0}) \"Its rod and piston, moving: their mass (steel; the 3D view works it out of its look)\";\n" % (MB, PI),
          "      " + steady("Travel", "Extend", "Stroke", "TExtend", "TRetract")
          + "      drive.s_ref = Travel/1000;\n      IsExtended = Travel >= Stroke - 0.01;\n      IsRetracted = Travel <= 0.01;\n"
          + "      connect(frame_a, slide.frame_a);\n      connect(slide.frame_b, rod.frame_a);\n      connect(slide.frame_b, tip.frame_a);\n      connect(tip.frame_b, frame_b);\n      connect(drive.flange, slide.axis);\n",
          look(block_ic(rect("{{-80, 30}, {20, -30}}"), moving((-74, 30, -68, -30), ("-74 + 60*" + K_CYL, "30", "-68 + 60*" + K_CYL, "-30"), fill=C),
                        moving((-68, 5, 30, -5), ("-68 + 60*" + K_CYL, "5", "30 + 60*" + K_CYL, "-5")),
                        text("{{-80, -34}, {80, -56}}", None, VALUE, 'String(Travel, format = ".0f") + " mm"')), "Cylinder", [part("frame_a"), part("rod.frame_a", 7850)]),
          protected=par("Real", "Housing", "Stroke + 0.5*Bore + 44", "mm", "Housing length") + par("Real", "RodOut", "15", "mm", "Rod out of the housing, in")
          + "      %sJoints.Prismatic slide(useAxisFlange = true, n = {1, 0, 0}) \"The rod's guide\";\n" % MB
          + "      Modelica.Mechanics.Translational.Sources.Position drive(exact = false, f_crit = 50) \"Holds the rod at Travel\";\n"
          + "      %sParts.FixedTranslation tip(r = if Look == CylinderLook.Slide then {SlideAt/1000, 0, 0.046} elseif Look == CylinderLook.Compact then {(Length + 6)/1000, 0, 0} elseif Look == CylinderLook.RotaryLinear then {0.02, 0, 0} else {(Housing + RodOut)/1000, 0, 0}, animation = false) \"To the rod's end (Look Slide: the slide's top)\";\n" % MB),
    block("Swivel", "Pneumatic swivel drive on a column: Turn 1 turns its arm by Angle about frame_a's z within TTurn, 0 back; its end switches. frame_a at the column's foot, z up; the arm Height above it, Reach long; frame_b at its end, its x down: the tool's axis (a Cylinder hangs from it as it is). In a material flow the workpieces meet its arm. " + KINEMATIC,
          par("Real", "Angle", "180", "deg", "Turned by, counterclockwise from above (below 0: clockwise)") + par("Real", "Reach", "200", "mm", "The arm's length: its axis to frame_b")
          + par("Real", "Height", "400", "mm", "The arm above frame_a") + par("Real", "TTurn", "1", "s", "Time to turn, either way")
          + '      parameter SwivelLook Look = SwivelLook.Standard "How it looks: a column and its arm; or a rotary-linear unit (RotaryLinear) up from frame_a on its axis, with Height and Reach 0 frame_b where its rod (a Cylinder, Look RotaryLinear) comes out";\n'
          + rin("Turn", pin_l(0), "", "1: turn by Angle, 0: back (its valve's coil)", boolean=True)
          + SWITCHES(("IsTurned", "End switch: turned by Angle"), ("IsHome", "End switch: back"))
          + frame("frame_a", -60, "The column's foot; z up") + frame("frame_b", 60, "The arm's end, turned with it; its x down", b=True)
          + "      Real Turned(unit = \"deg\", start = 0) \"Its angle: 0 back, Angle turned\";\n"
          + "      %sParts.Body arm(m = 2.4*Reach/1000, r_CM = {Reach/2000, 0, 0.01}) \"Its arm: its mass (aluminium; the 3D view works it out of its look)\";\n" % MB,
          "      " + steady("Turned*sign(Angle)", "Turn", "abs(Angle)", "TTurn", "TTurn").replace("der(Turned*sign(Angle))", "der(Turned)").replace("then abs(Angle)/", "then Angle/").replace("then -abs(Angle)/", "then -Angle/")
          + "      drive.phi_ref = Turned*%s/180;\n      IsTurned = Turned*sign(Angle) >= abs(Angle) - 0.01;\n      IsHome = Turned*sign(Angle) <= 0.01;\n" % PI
          + "      connect(frame_a, column.frame_a);\n      connect(column.frame_b, joint.frame_a);\n      connect(joint.frame_b, arm.frame_a);\n      connect(joint.frame_b, reach.frame_a);\n      connect(reach.frame_b, frame_b);\n      connect(drive.flange, joint.axis);\n",
          look(block_ic(ell("{{-50, 30}, {10, -30}}"), line([(-20, 0), (70, 0)], thick="0.5"), ell("{{62, 8}, {78, -8}}", fill=C),
                        line([(-38, 36), (-20, 44), (0, 36)]), poly([(4, 32), (-8, 34), (-2, 42), (4, 32)], fill=C),
                        text("{{20, 50}, {98, 28}}", None, VALUE, 'String(Turned, format = ".0f") + " deg"')), "Swivel", [part("frame_a"), part("arm.frame_a", 2700)]),
          protected="      %sParts.FixedTranslation column(r = {0, 0, Height/1000}, animation = false) \"Up to its drive\";\n" % MB
          + "      %sJoints.Revolute joint(useAxisFlange = true, n = {0, 0, 1}) \"Its drive's shaft\";\n" % MB
          + "      Modelica.Mechanics.Rotational.Sources.Position drive(exact = false, f_crit = 50) \"Holds the arm at Turned\";\n"
          + "      %sParts.FixedRotation reach(r = {Reach/1000, 0, 0}, n = {0, 1, 0}, angle = 90, animation = false) \"Out to the arm's end, turned so that its x points down\";\n" % MB),
    block("Gripper", "Pneumatic parallel gripper: Close 1 closes its two jaws to Gap within T, 0 opens them, each by Stroke; its end switches. frame_a at its flange, its axis along x: its jaws beyond it, closing along y. " + KINEMATIC + ". In a material flow its jaws do not push: Close's rising edge takes the workpiece whose middle is between its fingers (40 to 100 mm beyond frame_a along x, within its open jaws across, up and down within half its height or width, 20 mm at least), which then goes where the gripper goes; Close falling lets it go. Let go on another workpiece's top, its middle over that one's axis, it joins it (a cap on a bottle): the two ride as one",
          par("Real", "Stroke", "10", "mm", "Each jaw's travel") + par("Real", "Gap", "20", "mm", "The jaws' gap, closed") + par("Real", "T", "0.2", "s", "Time to close, and to open")
          + '      parameter GripperLook Look = GripperLook.Standard "How it looks: a box and its jaws; or a parallel gripper (its body 80 x 48.5 x 42 behind frame_a, the front of its jaws\' guides); or one for screw caps (Cap: its flange, where it hangs from a rod\'s end, 58.65 mm behind frame_a, its fingers\' seat on a cap d 42 61.35 beyond it; Gap 41.9 closes them on the cap)";\n'
          + '      parameter Boolean Fingers = true "Look Parallel: its fingers, each with two round grooves for a bottle d 42; Look Cap: its fingers, each with a seat and a lip for a cap d 42";\n'
          + rin("Close", pin_l(0), "", "1: close, 0: open (its valve's coil)", boolean=True)
          + SWITCHES(("IsClosed", "End switch: closed"), ("IsOpen", "End switch: open"))
          + frame("frame_a", -60, "Its flange; its axis along x")
          + "      Real Opening(unit = \"mm\", start = Stroke) \"Each jaw's way from closed: 0 closed, Stroke open\";\n"
          + "      %sParts.Body jaw1(m = 0.05, r_CM = {0.06, 0.005, 0}) \"Its jaw along +y: its mass\";\n" % MB
          + "      %sParts.Body jaw2(m = 0.05, r_CM = {0.06, -0.005, 0}) \"Its jaw along -y: its mass\";\n" % MB,
          "      der(Opening) = if Close and Opening > 0 then -Stroke/max(T, 0.01) elseif not Close and Opening < Stroke then Stroke/max(T, 0.01) else 0;\n"
          "      drive.s_ref = (Gap/2 + Opening)/1000;\n      IsClosed = Opening <= 0.01;\n      IsOpen = Opening >= Stroke - 0.01;\n"
          "      connect(frame_a, slide1.frame_a);\n      connect(frame_a, slide2.frame_a);\n      connect(slide1.frame_b, jaw1.frame_a);\n      connect(slide2.frame_b, jaw2.frame_a);\n"
          "      connect(drive.flange, slide1.axis);\n      connect(drive.flange, slide2.axis);\n",
          look(block_ic(rect("{{-70, 50}, {-10, -50}}", fill=STEEL),
                        moving((-10, 45, 60, 30), ("-10", "20 + 25*" + K_JAW, "60", "5 + 25*" + K_JAW), fill=state("IsClosed")),
                        moving((-10, -30, 60, -45), ("-10", "-5 - 25*" + K_JAW, "60", "-20 - 25*" + K_JAW), fill=state("IsClosed"))),
               "Gripper", [part("frame_a"), part("jaw1.frame_a"), part("jaw2.frame_a")]),
          protected="      %sJoints.Prismatic slide1(useAxisFlange = true, n = {0, 1, 0}) \"Jaw 1's guide\";\n" % MB
          + "      %sJoints.Prismatic slide2(useAxisFlange = true, n = {0, -1, 0}) \"Jaw 2's guide\";\n" % MB
          + "      Modelica.Mechanics.Translational.Sources.Position drive(exact = false, f_crit = 50) \"Holds both jaws at Opening\";\n"),
    block("LinearAxis", "Servo linear axis: its carriage runs along frame_a's x to Target (0 to Stroke) at up to Speed, slowing over its last Speed*TSettle; InPosition once within 0.5 mm. frame_a at the rail's start, z up; frame_b on the carriage's top, Height above frame_a, moving with it: a tool, a Cylinder or another axis mounts there. In a material flow the workpieces meet its carriage and its rail. " + KINEMATIC,
          par("Real", "Stroke", "500", "mm", "The carriage's travel") + par("Real", "Speed", "250", "mm/s", "Top speed")
          + par("Real", "TSettle", "0.05", "s", "Its approach: over its last Speed*TSettle it slows to its target") + par("Real", "Height", "60", "mm", "The carriage's top above frame_a")
          + rin("Target", pin_l(0), "mm", "Where the carriage goes, 0 to Stroke (its drive's setpoint)")
          + rout("InPosition", pin_r(30), "", "Within 0.5 mm of Target", boolean=True) + rout("Position", pin_r(-30), "mm", "Where the carriage is")
          + frame("frame_a", -60, "The rail's start; its axis along x, z up") + frame("frame_b", 60, "The carriage's top, moving with it", b=True)
          + "      Real Travel(unit = \"mm\", start = 0) \"The carriage's way from the rail's start\";\n"
          + "      %sParts.Body carriage(m = 1, r_CM = {0.04, 0, (Height - 10)/1000}) \"Its carriage: its mass (aluminium; the 3D view works it out of its look)\";\n" % MB,
          "      " + servo("Travel", "Target", "0", "Stroke")
          + "      Position = Travel;\n      drive.s_ref = Travel/1000;\n      InPosition = abs(min(Stroke, max(0, Target)) - Travel) < 0.5;\n"
          + "      connect(frame_a, slide.frame_a);\n      connect(slide.frame_b, carriage.frame_a);\n      connect(slide.frame_b, top.frame_a);\n      connect(top.frame_b, frame_b);\n      connect(drive.flange, slide.axis);\n",
          look(block_ic(rect("{{-90, -10}, {90, -30}}", fill=C), moving((-90, 30, -50, -10), ("-90 + 140*min(1, max(0, Travel/max(Stroke, 1e-9)))", "30", "-50 + 140*min(1, max(0, Travel/max(Stroke, 1e-9)))", "-10"), fill=state("InPosition")),
                        text("{{-80, 56}, {80, 34}}", None, VALUE, 'String(Travel, format = ".0f") + " mm"')), "LinearAxis", [part("frame_a"), part("carriage.frame_a", 2700)]),
          protected="      %sJoints.Prismatic slide(useAxisFlange = true, n = {1, 0, 0}) \"Its carriage's guide\";\n" % MB
          + "      Modelica.Mechanics.Translational.Sources.Position drive(exact = false, f_crit = 50) \"Holds the carriage at Travel\";\n"
          + "      %sParts.FixedTranslation top(r = {0.04, 0, Height/1000}, animation = false) \"Up to the carriage's top, its middle\";\n" % MB),
    block("MobileRobot", "Mobile robot with a belt on top: it drives over the floor along its route of waypoints (X, Y in frame_a's x-y, Heading about its z: each a place it stands at, a station's belt end) to waypoint Target at up to Speed, turning as it goes (omnidirectional, at up to TurnRate), slowing over its last Speed*TSettle; AtTarget once there. It starts at waypoint 1. Its belt on top, DeckLength along its x, runs forward with Run at BeltSpeed, back with Reverse too: docked at a station's belt end it takes a workpiece on or gives one off. frame_a on the floor where its route's coordinates count from, z up; frame_b on its belt's top, its middle, moving with it. In a material flow its belt carries the workpieces on it as it drives, Present while one is on it. " + KINEMATIC,
          par("Real", "X[:]", "{0, 1000}", "mm", "Its waypoints' x in frame_a, at least two") + par("Real", "Y[:]", "{0, 0}", "mm", "Its waypoints' y in frame_a")
          + par("Real", "Heading[:]", "{0, 0}", "deg", "Which way it faces at each waypoint, its belt's x from frame_a's x counterclockwise (as many as X)")
          + par("Real", "Speed", "300", "mm/s", "Top speed along its route") + par("Real", "TurnRate", "90", "deg/s", "Top turning speed")
          + par("Real", "TSettle", "0.2", "s", "Its approach: over its last Speed*TSettle it slows to its target")
          + par("Real", "DeckLength", "400", "mm", "Its belt's length along its x") + par("Real", "DeckWidth", "300", "mm", "Its belt's width")
          + par("Real", "DeckHeight", "400", "mm", "Its belt's top above the floor (a station's belt's, to dock)") + par("Real", "BeltSpeed", "150", "mm/s", "Its belt's speed")
          + rin("Target", pin_l(40), "", "The waypoint it drives to, 1 to size(X, 1)", start="1")
          + rin("Run", pin_l(0), "", "1: its belt runs (its motor's contactor)", boolean=True) + rin("Reverse", pin_l(-40), "", "1: its belt runs backwards, along -x", boolean=True)
          + rout("AtTarget", pin_r(30), "", "Standing at waypoint Target", boolean=True) + rout("Present", pin_r(-30), "", "A workpiece on its belt (material flow)", boolean=True)
          + frame("frame_a", -60, "The floor where its route's coordinates count from; z up") + frame("frame_b", 60, "Its belt's top, its middle, moving with it", b=True)
          + "      Real Way(unit = \"mm\", start = 0, fixed = true) \"How far along its route it is, its turns counted as the way they take\";\n"
          + "      Real PosX(unit = \"mm\") \"Where it is, x in frame_a\";\n      Real PosY(unit = \"mm\") \"Where it is, y in frame_a\";\n      Real Angle(unit = \"deg\") \"Which way it faces\";\n"
          + "      Real FlowPresent = 0 \"1 while a workpiece is on its belt (the run sets it)\";\n"
          + "      %sParts.Body platform(m = 30, r_CM = {0, 0, DeckHeight/2000}) \"Its body, on the floor under its middle: its mass\";\n" % MB,
          "      der(Way) = max(-Speed, min(Speed, (Goal - Way)/max(TSettle, 0.001)));\n"
          + "      PosX = X[1] + sum((X[k + 1] - X[k])*%s for k in 1:n - 1);\n" % ROUTE_LEG
          + "      PosY = Y[1] + sum((Y[k + 1] - Y[k])*%s for k in 1:n - 1);\n" % ROUTE_LEG
          + "      Angle = Heading[1] + sum((Heading[k + 1] - Heading[k])*%s for k in 1:n - 1);\n" % ROUTE_LEG
          + "      driveX.s_ref = PosX/1000;\n      driveY.s_ref = PosY/1000;\n      driveTurn.phi_ref = Angle*%s/180;\n" % PI
          + "      AtTarget = abs(Goal - Way) < 0.5;\n      Present = FlowPresent > 0.5;\n"
          + "      connect(frame_a, alongX.frame_a);\n      connect(alongX.frame_b, alongY.frame_a);\n      connect(alongY.frame_b, turn.frame_a);\n      connect(turn.frame_b, platform.frame_a);\n"
          + "      connect(turn.frame_b, deck.frame_a);\n      connect(deck.frame_b, frame_b);\n"
          + "      connect(driveX.flange, alongX.axis);\n      connect(driveY.flange, alongY.axis);\n      connect(driveTurn.flange, turn.axis);\n",
          look(block_ic(rect("{{-70, 10}, {70, -30}}", fill=C), ell("{{-60, -22}, {-36, -46}}"), ell("{{36, -22}, {60, -46}}"),
                        rect("{{-80, 30}, {80, 14}}", fill=state("Present")), line([(-90, 40), (-60, 50), (60, 50), (90, 40)]),
                        text("{{-90, 56}, {90, 38}}", None, VALUE, '"at " + String(Goal, format = ".0f")')), "MobileRobot", [part("platform.frame_a")]),
          protected="      final parameter Integer n = size(X, 1) \"How many waypoints\";\n"
          + "      final parameter Real L[n - 1] = {max(sqrt((X[k + 1] - X[k])^2 + (Y[k + 1] - Y[k])^2), abs(Heading[k + 1] - Heading[k])*Speed/max(TurnRate, 1e-9)) for k in 1:n - 1} \"Each leg's length: its way, or its turn at TurnRate as the way that takes, the longer\";\n"
          + "      final parameter Real S[n] = {sum(L[j]*(if j < k then 1 else 0) for j in 1:n - 1) for k in 1:n} \"Each waypoint's place along the route\";\n"
          + "      Real Goal(unit = \"mm\") = sum(S[k]*(if min(n, max(1, Target)) - k >= -0.5 and min(n, max(1, Target)) - k < 0.5 then 1 else 0) for k in 1:n) \"Waypoint Target's place along the route (Target rounded: 1.5 is waypoint 2)\";\n"
          + "      %sJoints.Prismatic alongX(useAxisFlange = true, n = {1, 0, 0}) \"Its way along frame_a's x\";\n" % MB
          + "      %sJoints.Prismatic alongY(useAxisFlange = true, n = {0, 1, 0}) \"Its way along frame_a's y\";\n" % MB
          + "      %sJoints.Revolute turn(useAxisFlange = true, n = {0, 0, 1}) \"Its turn about z\";\n" % MB
          + "      Modelica.Mechanics.Translational.Sources.Position driveX(exact = false, f_crit = 50) \"Holds it at PosX\";\n"
          + "      Modelica.Mechanics.Translational.Sources.Position driveY(exact = false, f_crit = 50) \"Holds it at PosY\";\n"
          + "      Modelica.Mechanics.Rotational.Sources.Position driveTurn(exact = false, f_crit = 50) \"Holds it at Angle\";\n"
          + "      %sParts.FixedTranslation deck(r = {0, 0, DeckHeight/1000}, animation = false) \"Up to its belt's top\";\n" % MB),
    block("RotaryTable", "Servo rotary indexing table: its plate turns about frame_a's z to Target at up to Speed, slowing over its last Speed*TSettle; InPosition once within 0.1 deg. frame_a at its foot, z up; frame_b at the plate's top, Height above, turning with it: a fixture, a StarWheel or a station on the plate mounts there. In a material flow the workpieces ride on its plate. " + KINEMATIC,
          par("Real", "Diameter", "300", "mm", "The plate's diameter") + par("Real", "Height", "120", "mm", "The plate's top above frame_a")
          + par("Real", "Speed", "90", "deg/s", "Top speed") + par("Real", "TSettle", "0.05", "s", "Its approach: over its last Speed*TSettle it slows to its target")
          + rin("Target", pin_l(0), "deg", "Where the plate turns to, counterclockwise from above (its drive's setpoint)")
          + rout("InPosition", pin_r(30), "", "Within 0.1 deg of Target", boolean=True) + rout("Angle", pin_r(-30), "deg", "Where the plate is turned")
          + '      Interfaces.BooleanOutput Blocked "A workpiece holds its turn (material flow: a part on its plate, a star wheel, in a workpiece deeper than a tenth of the narrowest workpiece\'s width): it stands, as its drive at its torque limit, until the part is free" annotation(Placement(transformation(extent = {{100, -10}, {120, 10}})));\n'
          + frame("frame_a", -60, "Its foot; z up") + frame("frame_b", 60, "The plate's top, turning with it", b=True)
          + "      Real Turned(unit = \"deg\", start = 0) \"The plate's angle\";\n"
          + "      Real FlowBlocked = 0 \"1 while a part on its plate is held by a workpiece (the run sets it)\";\n"
          + "      %sParts.Body plate(m = 1, r_CM = {0, 0, -0.01}) \"Its plate: its mass (aluminium; the 3D view works it out of its look)\";\n" % MB,
          "      Blocked = FlowBlocked > 0.5;\n      " + servo("Turned", "Target", "-1e9", "1e9").replace("min(1e9, max(-1e9, Target))", "Target").replace("der(Turned) = ", "der(Turned) = if Blocked then 0 else ")
          + "      Angle = Turned;\n      drive.phi_ref = Turned*%s/180;\n      InPosition = abs(Target - Turned) < 0.1;\n" % PI
          + "      connect(frame_a, column.frame_a);\n      connect(column.frame_b, joint.frame_a);\n      connect(joint.frame_b, plate.frame_a);\n      connect(joint.frame_b, frame_b);\n      connect(drive.flange, joint.axis);\n",
          look(block_ic(rect("{{-60, -20}, {60, -50}}", fill=C), ell("{{-80, 20}, {80, -10}}", fill=state("InPosition")),
                        text("{{-80, 56}, {80, 34}}", None, VALUE, 'String(Turned, format = ".0f") + " deg"')), "RotaryTable", [part("frame_a"), part("plate.frame_a", 2700)]),
          protected="      %sParts.FixedTranslation column(r = {0, 0, Height/1000}, animation = false) \"Up to the plate's top\";\n" % MB
          + "      %sJoints.Revolute joint(useAxisFlange = true, n = {0, 0, 1}) \"Its drive's shaft\";\n" % MB
          + "      Modelica.Mechanics.Rotational.Sources.Position drive(exact = false, f_crit = 50) \"Holds the plate at Turned\";\n"),
    # (a machine's shapes the workpieces meet, of no mass: on a frame that stands, or on a moving
    # part's, a RotaryTable's frame_b, moving with it)
    block("StarWheel", "Star wheel for material flow: Sheets sheets Thickness thick, SheetSpacing apart, up from frame_a, Pockets round them, each a circle of PocketDiameter (a bit more than the workpieces') whose middle lies on the pitch circle Diameter, the first on frame_a's x, its flanks parallel MouthWidth apart from there out to the rim (a U; 0: a round pocket), its mouth's edges rounded by EdgeRadius; its rim OuterDiameter (0: Diameter, the pockets' middles on it); hubs, collars and steps on its axis, each a cylinder of HubDiameters[i] from HubBottoms[i] to HubTops[i]; holes, for its look only: on each circle HoleRadii[i] HoleCounts[i] holes (0: as many as Pockets) of HoleDiameters[i], the first HoleAngles[i] from the first pocket's middle, through the sheet HoleSheets[i] (1 the lowest, 0 all). Its look and what the workpieces meet are one drawing (Resources/Handling/StarWheel.scad): the physics without the holes, its gaps narrower than a third of the narrowest workpiece's width closed. On a RotaryTable's frame_b it carries the workpieces round, a pocket at each 360/Pockets deg; a Guide outside it keeps them in their pockets. frame_a at its middle, at the lowest sheet's underside, z its axis. The workpieces meet it where the model has it; it has no mass",
          par("Real", "Diameter", "300", "mm", "The pitch circle: where the pockets' middles, and the workpieces' in them, lie; its rim too where OuterDiameter is 0")
          + '      parameter Integer Pockets = 12 "Pockets round its rim";\n'
          + par("Real", "PocketDiameter", "64", "mm", "A pocket's diameter: a bit more than the workpieces'") + par("Real", "Thickness", "20", "mm", "Each sheet's thickness, the lowest one up from frame_a")
          + par("Real", "OuterDiameter", "0", "mm", "Its rim's diameter; 0: Diameter, the pockets' middles on its rim")
          + par("Real", "MouthWidth", "0", "mm", "A pocket's flanks, parallel, this far apart from its middle out to the rim (a U pocket: as PocketDiameter); 0: a round pocket")
          + par("Real", "EdgeRadius", "0", "mm", "Its pockets' mouths' edges rounded so: under half its teeth's narrowest width, a tooth narrower comes off at its neck (as OpenSCAD's offset rounds)")
          + '      parameter Integer Sheets = 1 "Sheets one above the other, each Thickness thick";\n'
          + par("Real", "SheetSpacing", "50", "mm", "From one sheet's underside to the next one's")
          + '      parameter Real HubDiameters[:] = {0} "Hubs, collars and steps on its axis, each a cylinder of this diameter (mm; 0: none)";\n'
          + '      parameter Real HubBottoms[:] = {0} "Each one\'s bottom above frame_a (mm; below it less than 0)";\n'
          + '      parameter Real HubTops[:] = {0} "Each one\'s top above frame_a (mm)";\n'
          + '      parameter Real HoleRadii[:] = {0} "For its look only: a circle of holes at each of these radii (mm; 0: none)";\n'
          + '      parameter Real HoleAngles[:] = {0} "Where each circle\'s first hole lies, from the first pocket\'s middle (deg, counterclockwise)";\n'
          + '      parameter Real HoleDiameters[:] = {10} "Each circle\'s holes\' diameter (mm)";\n'
          + '      parameter Integer HoleCounts[:] = {0} "Each circle\'s holes (0: as many as Pockets)";\n'
          + '      parameter Integer HoleSheets[:] = {0} "The sheet each circle\'s holes go through (1 the lowest; 0 all)";\n'
          + '      parameter Boolean Mark = true "A mark at its first pocket, to see it turn (its look)";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {105, 105, 105} "Its colour";\n'
          + frame("frame_a", -60, "Its middle, at its underside; z its axis"),
          "      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(ell("{{-50, 50}, {50, -50}}", fill=C), *[ell("{{%s, %s}, {%s, %s}}" % (fmt(50 * math.cos(a) - 12), fmt(50 * math.sin(a) + 12), fmt(50 * math.cos(a) + 12), fmt(50 * math.sin(a) - 12))) for a in [k * math.pi / 4 for k in range(8)]]), "StarWheel")),
    block("Fixture", "A machine's part of one's own shape for material flow: an STL file, File (modelica://Package/Resources/x.stl, file:///…), in metres in frame_a's axes, a STEP file (x.step, x.stp, in mm, meshed within 0.1 mm) or an OpenSCAD file (x.scad, in mm), is its look and what the workpieces meet, as it is: a star wheel from CAD with its pockets, a curved guide, a chute, a dead plate. Collision Convex: in convex pieces to the physics, which takes a run's time from the triangles a workpiece has near it (a CAD part of thousands, a profile's slots, screws and chamfers): each of its parts (its triangles joined at their corners) its convex hull where it is convex, any other cut into prisms between the heights where its outline changes (a channel, a curve, a star wheel's pockets), exact where its faces stand or lie, within 0.2 mm on a slope; a part whose sections do not close (a surface, no body) its hull. Hulls: each part its hull, fastest, what is hollow filled: for what the workpieces do not come near. An OpenSCAD file's shapes go to the physics as they are, its Collision not theirs: a cube a box, a cylinder a cylinder, an extruded outline prisms of its convex pieces, a difference cut in slabs in its own frame. Its colours a binary STL's own, by face, else Color. On frame_a, moving with it where the model moves its frame (on a RotaryTable's frame_b). It has no mass",
          '      parameter String File = "" "The STL file (in metres), STEP or OpenSCAD file (in mm): modelica://Package/Resources/x.stl, file:///…";\n'
          + par("Real", "Friction", "0.3", "", "Its friction: 0.3 steel, 0.1 a guide of smooth plastic; on what it meets the lower of the two counts")
          + par("FixtureCollision", "Collision", "FixtureCollision.Mesh", "", "What the workpieces meet: its triangles (Mesh), convex pieces of them (Convex, fast), or each part's hull (Hulls, fastest, hollows filled)")
          + '      parameter Modelica.Units.SI.Length Detail = -1 "An OpenSCAD file\'s: the narrowest gap a workpiece goes into; holes, slots and grooves narrower are closed for the physics (a bolt hole, a profile\'s groove), its outer faces and wider pockets kept exact, its outlines within a fiftieth of it: far fewer pieces, a faster run. -1: a third of the narrowest workpiece\'s width; 0: all of it exact";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {170, 170, 175} "Its colour, where its file has none of its own (a binary STL may have one by face)";\n'
          + frame("frame_a", -60, "Its file's origin and axes")
          + SHOW3D + '      Modelica.Mechanics.MultiBody.Visualizers.FixedShape look(shapeType = File, length = 0.1, width = 0.1, height = 0.1, color = Color, animation = Show3D) "Its look: its file, as it is";\n',
          "      connect(frame_a, look.frame_a);\n",
          block_ic(poly([(-60, -30), (-60, 30), (-20, 40), (0, 10), (30, 40), (60, 20), (50, -30), (-60, -30)], fill=C))),
    block("Guide", "Guide rail for material flow: workpieces slide along it. Straight (Radius 0): Length along frame_a's x from frame_a, Thickness across its middle; curved: Angle about frame_a's z from its x on (counterclockwise from above; below 0 clockwise), its inner side at Radius from frame_a, Thickness outside it (round a StarWheel: Radius its rim's plus half a workpiece and a little). From Bottom to Top above frame_a. The workpieces meet it where the model has it (it may move, on a table's frame_b); it has no mass",
          par("Real", "Radius", "0", "mm", "0: straight; else its inner side's radius about frame_a") + par("Real", "Length", "300", "mm", "A straight one's length")
          + par("Real", "Angle", "90", "deg", "A curved one's angle, from frame_a's x") + par("Real", "Thickness", "8", "mm", "Its thickness")
          + par("Real", "Bottom", "20", "mm", "Its underside above frame_a") + par("Real", "Top", "60", "mm", "Its top above frame_a")
          + frame("frame_a", -60, "A straight one's start; a curved one's middle; z up"),
          "      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(line([(-70, -30), (-40, 10), (0, 30), (40, 30), (70, 20)], thick="2")), "Guide")),
    block("LeadIn", "Lead-in for material flow: a nose at a belt's side, standing into the workpieces' way: one the belt brings against it slides along its flank and round its tip, away from that side, into a gap beside it (a star wheel's pocket where the belt runs past the wheel). Its tip at frame_a, pointing along frame_a's x; its base Length long across y, Reach behind the tip, a block Back thick behind that; its sides straight from the block to Shoulder before the base, its flanks from there to the tip, arcs of FlankRadius hollow towards the workpieces (0: straight), the tip rounded by TipRadius, where a flank meets its side by BaseRadius. A nose at each of FingerBottoms[i] to FingerTops[i] above frame_a, the block from BlockBottom to BlockTop. Its look and what the workpieces meet are one drawing (Resources/Handling/LeadIn.scad); smooth, as printed plastic. The workpieces meet it where the model has it; it has no mass",
          par("Real", "Length", "40", "mm", "Its base's length, across frame_a's x") + par("Real", "Reach", "25", "mm", "How far its tip stands out before its base")
          + par("Real", "Back", "6", "mm", "The block behind its base") + par("Real", "TipRadius", "2", "mm", "Its tip's rounding")
          + par("Real", "FlankRadius", "0", "mm", "Its flanks' radius, hollow towards the workpieces; 0: straight") + par("Real", "Shoulder", "0", "mm", "How far its sides run straight before the base")
          + par("Real", "BaseRadius", "0", "mm", "Where a flank meets its side, rounded so (arc flanks)")
          + '      parameter Real FingerBottoms[:] = {10} "Each nose\'s underside above frame_a (mm)";\n'
          + '      parameter Real FingerTops[:] = {30} "Each nose\'s top above frame_a (mm)";\n'
          + par("Real", "BlockBottom", "10", "mm", "The block's underside above frame_a") + par("Real", "BlockTop", "30", "mm", "The block's top above frame_a")
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {48, 135, 227} "Its colour";\n'
          + frame("frame_a", -60, "Its tip; x where it points, z up"),
          "      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(poly([(-60, -35), (-30, -35), (40, 0), (-30, 35), (-60, 35)], fill="{48, 135, 227}")), "LeadIn")),
    block("Channel", "Channel for material flow: rails of a slot profile along a belt, ChannelWidth apart between their inner faces, a workpiece's width and a little more: the workpieces ride between them. The left one (+y) from LeftStart LeftLength long, the right one (-y) from RightStart RightLength (one ending sooner, where a wheel or a lead-in takes over); a rail on each side at each of ProfileBottoms above frame_a; each with a cap EndCap thick at its start and its end (CapStart, CapEnd), within its length, its edges rounded by EndCapRadius. The profile: ProfileWidth across, ProfileHeight high, its corners rounded by ProfileRadius; a slot on its outer face, SlotOpening wide between lips SlotLip thick, the hollow behind them SlotWidth high, its bottom SlotDepth in from the face rounded by SlotBottomRadius, its flanks at 45 deg, its corners by SlotRadii (the lips' outer and inner, the hollow's); a groove GrooveWidth wide and GrooveDepth deep along its top. Brackets on the rails' outer face at LeftHolders and RightHolders along it: a plate HolderThickness thick and HolderWidth wide, from the highest rail's top HolderLength down, slotted holes of HolderHole, HolderSlot long, at HolderSlots below its top; at its bottom a foot HolderFoot high reaching HolderReach in under the belt, a tongue TongueWidth by TongueHeight on it, a bore of HolderHole through them. Its look and what the workpieces meet are one drawing (Resources/Handling/Channel.scad): the physics its rails, as boxes, and their caps, not the slots, the grooves and the brackets, which are only seen. frame_a at the channel's start, on its middle line, at the belt's top; x along it, z up. It has no mass",
          par("Real", "Length", "600", "mm", "Its length, the rails' where they are not given") + par("Real", "ChannelWidth", "64", "mm", "Between the rails' inner faces: a workpiece's width and 2 to 4 mm")
          + par("Real", "LeftStart", "0", "mm", "Where the left rail (+y) starts, along x from frame_a") + par("Real", "LeftLength", "Length", "mm", "The left rail's length, its caps in it")
          + par("Real", "RightStart", "0", "mm", "Where the right rail (-y) starts") + par("Real", "RightLength", "Length", "mm", "The right rail's length")
          + '      parameter Real ProfileBottoms[:] = {10} "A rail on each side at each of these heights, its underside above frame_a (mm)";\n'
          + par("Real", "ProfileWidth", "8.5", "mm", "The profile across") + par("Real", "ProfileHeight", "16", "mm", "The profile's height") + par("Real", "ProfileRadius", "1", "mm", "Its corners rounded so")
          + par("Real", "SlotOpening", "5", "mm", "Its slot's opening on its outer face; 0: none") + par("Real", "SlotLip", "1.8", "mm", "The lips' thickness")
          + par("Real", "SlotWidth", "11.5", "mm", "The hollow behind them, its height") + par("Real", "SlotDepth", "6.35", "mm", "Its bottom, in from the face")
          + par("Real", "SlotBottomRadius", "3", "mm", "Its bottom rounded so")
          + '      parameter Real SlotRadii[3] = {0.8, 0.3, 0.832} "The lips\' outer and inner corners, the hollow\'s, rounded so (mm)";\n'
          + par("Real", "GrooveWidth", "6.2", "mm", "A groove along its top; 0: none") + par("Real", "GrooveDepth", "0.5", "mm", "Its depth")
          + par("Real", "EndCap", "4", "mm", "A cap at each rail's ends, within its length; 0: none") + par("Real", "EndCapRadius", "1.5", "mm", "Its edges away from the rail rounded so")
          + '      parameter Boolean CapStart = true "Caps at the rails\' starts";\n'
          + '      parameter Boolean CapEnd = true "Caps at their ends";\n'
          + '      parameter Real LeftHolders[:] = zeros(0) "Brackets on the left rails, where along x (mm)";\n'
          + '      parameter Real RightHolders[:] = zeros(0) "Brackets on the right rails (mm)";\n'
          + par("Real", "HolderLength", "72", "mm", "A bracket's plate, from the highest rail's top down") + par("Real", "HolderThickness", "6", "mm", "Its thickness")
          + par("Real", "HolderWidth", "15", "mm", "Its width, along the rails") + par("Real", "HolderHole", "4.4", "mm", "Its holes' diameter")
          + par("Real", "HolderSlot", "5", "mm", "Its slotted holes' length")
          + '      parameter Real HolderSlots[:] = {5.7, 36} "Its slotted holes, their middles below its top (mm)";\n'
          + par("Real", "HolderFoot", "20", "mm", "Its foot's height, at its bottom") + par("Real", "HolderReach", "16", "mm", "How far it reaches in, under the belt")
          + par("Real", "TongueWidth", "8", "mm", "The tongue on its foot, its width") + par("Real", "TongueHeight", "5", "mm", "Its height")
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color ProfileColor = {192, 192, 192} "Its profiles\' colour";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color CapColor = {38, 38, 38} "Its caps\' colour";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color HolderColor = {128, 128, 128} "Its brackets\' colour";\n'
          + frame("frame_a", -60, "Its start, on its middle line, at the belt's top; x along it, z up"),
          "      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(rect("{{-70, 30}, {70, 20}}", fill="{200, 200, 205}"), rect("{{-70, -20}, {70, -30}}", fill="{200, 200, 205}"), rect("{{-70, 30}, {-62, 20}}", fill=C), rect("{{62, 30}, {70, 20}}", fill=C), rect("{{-70, -20}, {-62, -30}}", fill=C), rect("{{62, -20}, {70, -30}}", fill=C)), "Channel")),
    block("GuideRing", "Guide ring for material flow: a flat ring of sheet round a star wheel, which keeps the workpieces in its pockets as it turns them on: from InnerRadius, where they touch it, Width out, Thickness thick, its underside Bottom above frame_a; cut straight along frame_a's x at Cut from its axis towards -y (0: all round), open there towards a belt running past (its outer part kept out of the way of the workpieces waiting on it); the corners of its ends rounded, tangent to the cut and its edges, by InnerCornerRadii (its left end's, -x, and its right end's) and OuterCornerRadius. Its look and what the workpieces meet are one drawing (Resources/Handling/GuideRing.scad): the physics its sheet, not its slots (SlotWidth wide on SlotRadius, from SlotStarts[i] to SlotEnds[i]), its holes (HoleDiameter on HoleRadius at HoleAngles) and the pillars under them, which are only seen. frame_a at its middle, on the wheel's axis, at the plate's top; z up. It has no mass",
          par("Real", "InnerRadius", "172.5", "mm", "Its inner edge's radius: the pockets' pitch radius, half a workpiece and 1 to 2 mm") + par("Real", "Width", "30", "mm", "From its inner edge out")
          + par("Real", "Thickness", "2", "mm", "The sheet's thickness") + par("Real", "Bottom", "20", "mm", "Its underside above frame_a")
          + par("Real", "Cut", "0", "mm", "Cut straight along frame_a's x this far from its axis towards -y, open there; 0: all round")
          + '      parameter Real InnerCornerRadii[2] = {4, 4} "Its ends\' corners at its inner edge rounded so, its left end\'s (-x) and its right end\'s (mm): the one where the workpieces come in larger, a lead-in";\n'
          + par("Real", "OuterCornerRadius", "8", "mm", "Those at its outer edge")
          + par("Real", "SlotRadius", "0", "mm", "Its slots' middle radius, for its look; 0: none") + par("Real", "SlotWidth", "5", "mm", "Their width")
          + '      parameter Real SlotStarts[:] = {0} "Where each slot starts (deg from frame_a\'s x, counterclockwise)";\n'
          + '      parameter Real SlotEnds[:] = {0} "Where each ends (deg)";\n'
          + par("Real", "HoleRadius", "0", "mm", "Its holes' radius, for its look; 0: none") + par("Real", "HoleDiameter", "6", "mm", "Their diameter")
          + '      parameter Real HoleAngles[:] = {0} "Where they are (deg from frame_a\'s x, counterclockwise)";\n'
          + '      parameter Boolean Pillars = true "A pillar under each hole, for its look";\n'
          + par("Real", "PillarDiameter", "8", "mm", "Their diameter") + par("Real", "PillarHeight", "0", "mm", "Their height up to its underside; 0: from frame_a")
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {192, 192, 192} "Its sheet\'s colour";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color PillarColor = {128, 128, 128} "Its pillars\' colour";\n'
          + frame("frame_a", -60, "Its middle, on the wheel's axis, at the plate's top; z up"),
          "      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(line([(-60, -20), (-30, 20), (10, 35), (50, 30)], thick="2"), line([(-45, -25), (-20, 8), (12, 20), (45, 16)], thick="0.5")), "GuideRing")),
    block("Plate", "Dead plate for material flow: a flat plate the workpieces slide over, where no belt carries them, a star wheel pushes them over it: Length along frame_a's x and Width across, its top's middle at frame_a, Thickness down from there, its corners rounded by CornerRadius; its Friction. Its look and what the workpieces meet are one drawing (Resources/Handling/Plate.scad). It has no mass",
          par("Real", "Length", "400", "mm", "Along frame_a's x") + par("Real", "Width", "400", "mm", "Across it")
          + par("Real", "Thickness", "10", "mm", "Down from its top") + par("Real", "CornerRadius", "0", "mm", "Its corners rounded so")
          + par("Real", "Friction", "0.15", "", "Its friction: 0.15 a smooth steel or plastic plate; on what it meets the lower of the two counts")
          + frame("frame_a", -60, "Its top's middle; z up"),
          "      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(poly([(-70, -10), (40, -10), (70, 15), (-40, 15)], fill="{215, 215, 220}")), "Plate")),
    block("Profile", "Aluminium slot profile of a frame, its look: Length along frame_a's x from frame_a, its section's middle on that axis, its Section's first number across along y, its second along z; an end cap where CapStart, CapEnd, outside its length. With StartX given a whole frame of them at once: profile i from (StartX[i], StartY[i], StartZ[i]) to (EndX[i], EndY[i], EndZ[i]) in frame_a, of Sections[i], turned Turns[i] about its axis, Caps[i]; with CornerX its corner blocks (20, 40, 80), each at a frame's inner corner, its cap on it; with FastenerKinds its screws, nuts, washers and slot nuts (a frame made from a CAD's, a part for all its profiles: fewer of the run's variables). A machine's frame, a post, a crossbar drawn as they are; no workpiece meets it",
          '      parameter ProfileSection Section = ProfileSection.S40x40 "Its section (mm): its first number across along y, its second along z";\n'
          + par("Real", "Length", "500", "mm", "Along frame_a's x")
          + '      parameter Boolean CapStart = false "An end cap at its start, 4 mm thick: the section\'s box, its corners r 4 mm, its outer edges rounded r 2.5 mm";\n'
          + '      parameter Boolean CapEnd = false "The same at its end";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {217, 214, 219} "Its colour";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color CapColor = {58, 58, 58} "Its caps\' colour";\n'
          + '      parameter Real StartX[:](each unit = "mm") = zeros(0) "A frame: its profiles\' starts in frame_a, x (none: the one profile above)";\n'
          + '      parameter Real StartY[size(StartX, 1)](each unit = "mm") = zeros(size(StartX, 1)) "Their starts, y";\n'
          + '      parameter Real StartZ[size(StartX, 1)](each unit = "mm") = zeros(size(StartX, 1)) "Their starts, z";\n'
          + '      parameter Real EndX[size(StartX, 1)](each unit = "mm") = zeros(size(StartX, 1)) "Their ends, x";\n'
          + '      parameter Real EndY[size(StartX, 1)](each unit = "mm") = zeros(size(StartX, 1)) "Their ends, y";\n'
          + '      parameter Real EndZ[size(StartX, 1)](each unit = "mm") = zeros(size(StartX, 1)) "Their ends, z";\n'
          + '      parameter Integer Sections[size(StartX, 1)] = fill(3, size(StartX, 1)) "Their sections, ProfileSection\'s by number: 1 20 x 20, 2 40 x 20, 3 40 x 40, 4 50 x 50, 5 80 x 40, 6 160 x 16 (a look takes no array of an enumeration)";\n'
          + '      parameter Real Turns[size(StartX, 1)](each unit = "deg") = zeros(size(StartX, 1)) "Each turned so about its axis from where its section\'s first number lies level (across it and z; along y where it stands upright)";\n'
          + '      parameter Integer Caps[size(StartX, 1)] = zeros(size(StartX, 1)) "Their end caps: 1 at its start, 2 at its end, 3 both";\n'
          + '      parameter Real CornerX[:](each unit = "mm") = zeros(0) "Its corner blocks (an angle in a frame\'s inner corner, its legs along the two profiles\' faces): where the two faces meet, x in frame_a";\n'
          + '      parameter Real CornerY[size(CornerX, 1)](each unit = "mm") = zeros(size(CornerX, 1)) "Their corners, y";\n'
          + '      parameter Real CornerZ[size(CornerX, 1)](each unit = "mm") = zeros(size(CornerX, 1)) "Their corners, z";\n'
          + '      parameter Real CornerUX[size(CornerX, 1)] = zeros(size(CornerX, 1)) "Their first legs\' direction, x";\n'
          + '      parameter Real CornerUY[size(CornerX, 1)] = ones(size(CornerX, 1)) "Their first legs\' direction, y";\n'
          + '      parameter Real CornerUZ[size(CornerX, 1)] = zeros(size(CornerX, 1)) "Their first legs\' direction, z";\n'
          + '      parameter Real CornerVX[size(CornerX, 1)] = zeros(size(CornerX, 1)) "Their second legs\' direction, x";\n'
          + '      parameter Real CornerVY[size(CornerX, 1)] = zeros(size(CornerX, 1)) "Their second legs\' direction, y";\n'
          + '      parameter Real CornerVZ[size(CornerX, 1)] = ones(size(CornerX, 1)) "Their second legs\' direction, z";\n'
          + '      parameter Integer CornerSizes[size(CornerX, 1)] = fill(40, size(CornerX, 1)) "Their sizes: 20, 40 or 80 (their legs\' length, mm)";\n'
          + '      parameter Integer CornerCaps[size(CornerX, 1)] = ones(size(CornerX, 1)) "1: its cap on its diagonal face, in CapColor";\n'
          + '      parameter Integer FastenerKinds[:] = zeros(0) "Its fasteners (their looks): 1 slot nut 5 M4, 2 slot nut 8 M4, 3 slot nut 8 M8, 4 rhombic slot nut M4, 5 hex nut M4 2.2 mm thick, 6 hex nut 7 mm 2.5 thick, 7 hex nut M5, 8 hex nut 19 mm 5 thick, 9 thin hex nut M8 x 1, 10 socket head cap screw M5 x 10, 11 tooth lock washer M4, 12 set screw M5 x 5, 13 set screw M3 x 3, 14 set screw M5 x 50, 15 a ring d 22 x 12, 16 a levelling foot d 45, 50 high (its origin on the floor); each its axis along its z, its seat at its origin (a nut, a washer, a set screw from it along z, a screw\'s head below it)";\n'
          + '      parameter Real FastenerX[size(FastenerKinds, 1)](each unit = "mm") = zeros(size(FastenerKinds, 1)) "Where each is, x in frame_a";\n'
          + '      parameter Real FastenerY[size(FastenerKinds, 1)](each unit = "mm") = zeros(size(FastenerKinds, 1)) "Where each is, y";\n'
          + '      parameter Real FastenerZ[size(FastenerKinds, 1)](each unit = "mm") = zeros(size(FastenerKinds, 1)) "Where each is, z";\n'
          + '      parameter Real FastenerUX[size(FastenerKinds, 1)] = ones(size(FastenerKinds, 1)) "Its x, x";\n'
          + '      parameter Real FastenerUY[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Its x, y";\n'
          + '      parameter Real FastenerUZ[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Its x, z";\n'
          + '      parameter Real FastenerVX[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Its y, x";\n'
          + '      parameter Real FastenerVY[size(FastenerKinds, 1)] = ones(size(FastenerKinds, 1)) "Its y, y";\n'
          + '      parameter Real FastenerVZ[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Its y, z";\n'
          + '      parameter Integer FastenerR[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Its colour: red, 0 to 255";\n'
          + '      parameter Integer FastenerG[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Green";\n'
          + '      parameter Integer FastenerB[size(FastenerKinds, 1)] = zeros(size(FastenerKinds, 1)) "Blue";\n'
          + frame("frame_a", -60, "Its start, its section's middle; x along it"),
          "      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(rect("{{-70, 12}, {70, -12}}", fill="{217, 214, 219}"), rect("{{-70, 4}, {70, -4}}", fill="{255, 255, 255}")), "Profile")),
    block("WiringDuct", "Slotted wiring duct of a machine, its look: Length along frame_a's x from frame_a, its base's underside on frame_a's xy plane, its middle on the x axis, open upwards (z); its Size 40 wide and 40 or 60 high with its lid; its fingers every 12.5 mm, slots in its base every 25; its lid on it where Lid. With Kinds given many at once: piece i, Kinds[i] 1 a duct 40 x 40, 2 a duct 40 x 60, 3 a lid, from From[i] to To[i] along (UX[i], UY[i], UZ[i]) from (X[i], Y[i], Z[i]) in frame_a, its open side (a lid's top) towards (VX[i], VY[i], VZ[i]); its fingers where a whole one's are from that point, a duct cut to length (a machine's ducts made from a CAD's, a part for all of them: fewer of the run's variables). Drawn as it is; no workpiece meets it",
          '      parameter WiringDuctSize Size = WiringDuctSize.W40x40 "Its size (mm): 40 wide, 40 or 60 high with its lid";\n'
          + par("Real", "Length", "500", "mm", "Along frame_a's x")
          + '      parameter Boolean Lid = true "Its lid on it";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {191, 191, 191} "Its colour";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color LidColor = {191, 191, 191} "Its lid\'s colour";\n'
          + '      parameter Integer Kinds[:] = zeros(0) "Many at once: piece i\'s kind, 1 a duct 40 x 40, 2 a duct 40 x 60, 3 a lid (none: the one duct above)";\n'
          + '      parameter Real X[size(Kinds, 1)](each unit = "mm") = zeros(size(Kinds, 1)) "Where its pattern starts (a duct\'s base\'s underside, its middle; a lid\'s underside, its middle), x in frame_a";\n'
          + '      parameter Real Y[size(Kinds, 1)](each unit = "mm") = zeros(size(Kinds, 1)) "The same, y";\n'
          + '      parameter Real Z[size(Kinds, 1)](each unit = "mm") = zeros(size(Kinds, 1)) "The same, z";\n'
          + '      parameter Real UX[size(Kinds, 1)] = ones(size(Kinds, 1)) "Along it, x";\n'
          + '      parameter Real UY[size(Kinds, 1)] = zeros(size(Kinds, 1)) "Along it, y";\n'
          + '      parameter Real UZ[size(Kinds, 1)] = zeros(size(Kinds, 1)) "Along it, z";\n'
          + '      parameter Real VX[size(Kinds, 1)] = zeros(size(Kinds, 1)) "Its open side (a lid\'s top), x";\n'
          + '      parameter Real VY[size(Kinds, 1)] = zeros(size(Kinds, 1)) "Its open side, y";\n'
          + '      parameter Real VZ[size(Kinds, 1)] = ones(size(Kinds, 1)) "Its open side, z";\n'
          + '      parameter Real From[size(Kinds, 1)](each unit = "mm") = zeros(size(Kinds, 1)) "It from here along it";\n'
          + '      parameter Real To[size(Kinds, 1)](each unit = "mm") = fill(100, size(Kinds, 1)) "To here";\n'
          + frame("frame_a", -60, "Its start, its base's underside, its middle; x along it, z up"),
          "      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(rect("{{-70, 14}, {70, -14}}", fill="{191, 191, 191}"), rect("{{-62, 8}, {62, -8}}", fill="{255, 255, 255}"), *[rect("{{%d, 14}, {%d, 8}}" % (x, x + 6), fill="{255, 255, 255}") for x in range(-60, 60, 14)]), "WiringDuct")),
    block("Tank", "Plastic tank of a machine, its look: hung by its flange, frame_a at the middle of the flange's top, z up, the tank below it. Its shape a 10 l tank's (its flange 240 x 240, 393 high to its outlet stub's end) scaled to Width x Depth x Height: walls 3 thick drawn in 2 deg, their corners r 25, a bottom sloping at 15 deg to an outlet stub d 40 with a plug in it. Where Lid its lid on half its opening, where Holder the sheet frame it hangs in (two tabs to fasten it by), water Level deep in it. With FittingKinds its fittings (bulkhead connectors, plugs, a screw-in connector, a float level switch), its holder's nuts and its lid's cable ties, each at (FittingX[i], ..) in frame_a, its axis along the cross product of (FittingUX[i], ..) and (FittingVX[i], ..). Drawn as it is, Opacity seen through; no workpiece meets it",
          par("Real", "Width", "240", "mm", "Its flange along x")
          + par("Real", "Depth", "240", "mm", "Its flange along y")
          + par("Real", "Height", "393", "mm", "From its flange's top down to its outlet stub's end")
          + '      parameter Boolean Lid = true "Its lid on half its opening (towards +x)";\n'
          + '      parameter Boolean Holder = true "The sheet frame it hangs in, under its flange, two tabs up along y";\n'
          + par("Real", "Level", "0", "mm", "Water so deep in it (0: none)")
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color Color = {255, 255, 255} "Its colour, its lid\'s, its plug\'s";\n'
          + par("Real", "Opacity", "0.5", "", "Seen through so: 1 opaque, 0 not seen")
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color HolderColor = {191, 191, 191} "Its holder\'s colour";\n'
          + '      parameter Modelica.Mechanics.MultiBody.Types.Color WaterColor = {0, 0, 255} "The water\'s colour";\n'
          + '      parameter Integer FittingKinds[:] = zeros(0) "Its fittings (their looks): 1 bulkhead connector, 2 push-in plug, 3 blanking plug, 4 screw-in connector, 5 hex nut 8 across its flats, 4 thick, 6 cable tie\'s head, 7 float level switch; each from the end of its axis, along its z (a nut from its face, a tie\'s head round its middle, a level switch from its flange, its float along +z)";\n'
          + "".join('      parameter Real %s[size(FittingKinds, 1)]%s = %s "%s";\n' % (nm, '(each unit = "mm")' if nm in ("FittingX", "FittingY", "FittingZ") else "", d, desc) for nm, d, desc in [
              ("FittingX", "zeros(size(FittingKinds, 1))", "Where each is, x in frame_a"), ("FittingY", "zeros(size(FittingKinds, 1))", "Where each is, y"), ("FittingZ", "zeros(size(FittingKinds, 1))", "Where each is, z"),
              ("FittingUX", "ones(size(FittingKinds, 1))", "Its x, x"), ("FittingUY", "zeros(size(FittingKinds, 1))", "Its x, y"), ("FittingUZ", "zeros(size(FittingKinds, 1))", "Its x, z"),
              ("FittingVX", "zeros(size(FittingKinds, 1))", "Its y, x"), ("FittingVY", "ones(size(FittingKinds, 1))", "Its y, y"), ("FittingVZ", "zeros(size(FittingKinds, 1))", "Its y, z")])
          + frame("frame_a", -60, "The middle of its flange's top; z up"),
          "      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(poly([(-40, 50), (40, 50), (34, -40), (-34, -40)], fill="{255, 255, 255}"), poly([(-37, 10), (37, 10), (34, -40), (-34, -40)], fill="{37, 99, 235}"), rect("{{-50, 54}, {50, 48}}", fill="{191, 191, 191}")), "Tank")),
    block("Fittings", "Fittings, valves and tubes of a machine's pneumatics and its fluid lines, their look alone: fitting i of Kinds[i] at (X[i], Y[i], Z[i]) in frame_a, its x along (UX[i], ..), its y along (VX[i], ..), its z their cross product, each in its own frame: 1 a ball valve for tubes d 15, its run along z, its middle at the origin, its lever towards -y; 2 a push-in T for tubes d 15, its run along z, its middle at the origin, its branch along +x, a union nut on each port; 3 an elbow for tubes d 15, its arms along +y and -x from its corner at the origin; 4 a one-way flow control valve, banjo, M5 for a tube d 6, its screw along y (its thread at -y), its body along +z; 5 a smaller one, M5 for a tube d 4, its body along +z from (0, 13.5, 0); 6 a push-in elbow G1/8 for a tube d 8, its thread along -y, its port along +z; 7 a one-way flow control valve G1/4, its body along y, its port along +z from (0, 13.2, 0); 8 a tube d 15/11, Lengths[i] long along z from the origin; 9 a 2/2 solenoid valve for fluids, z up its axis from its body's bottom, its ports G1/4 along +-y, its plug towards +x; 10 a port's seal G1/4 and 11 a seal ring, from a port's face out along z; 12 a blanking cap, hex 24 across its flats, 7 thick; 13 a hose d 5.8, Lengths[i] long along z; 14 an inline connector for a tube d 15 along z from its bottom; 15 a push-in elbow for tubes d 15, its nut along -y from its corner, the other port down along -z; 16 a service unit (filter and regulator, its gauge) on its bracket, the bracket's plate at y 0 behind it, its bottom at z 0. A part for all a machine's: fewer of the run's variables. No workpiece meets them",
          '      parameter Integer Kinds[:] = zeros(0) "Each fitting\'s kind: 1 ball valve, 2 push-in T, 3 elbow, 4 flow control valve M5, 5 a smaller one, 6 push-in elbow G1/8, 7 flow control valve G1/4, 8 tube Lengths[i] long, 9 solenoid valve, 10 port seal, 11 seal ring, 12 blanking cap, 13 hose Lengths[i] long, 14 inline connector, 15 push-in elbow d 15, 16 service unit";\n'
          + "".join('      parameter Real %s[size(Kinds, 1)]%s = %s "%s";\n' % (nm, '(each unit = "mm")' if nm in ("X", "Y", "Z", "Lengths") else "", d, desc) for nm, d, desc in [
              ("X", "zeros(size(Kinds, 1))", "Where each is, x in frame_a"), ("Y", "zeros(size(Kinds, 1))", "Where each is, y"), ("Z", "zeros(size(Kinds, 1))", "Where each is, z"),
              ("UX", "ones(size(Kinds, 1))", "Its x, x"), ("UY", "zeros(size(Kinds, 1))", "Its x, y"), ("UZ", "zeros(size(Kinds, 1))", "Its x, z"),
              ("VX", "zeros(size(Kinds, 1))", "Its y, x"), ("VY", "ones(size(Kinds, 1))", "Its y, y"), ("VZ", "zeros(size(Kinds, 1))", "Its y, z"),
              ("Lengths", "zeros(size(Kinds, 1))", "A tube's or a hose's length (kinds 8, 13)")])
          + frame("frame_a", -60, "Where the fittings' places are counted from"),
          "      frame_a.f = zeros(3);\n      frame_a.t = zeros(3);\n",
          look(block_ic(rect("{{-50, 8}, {50, -8}}", fill="{191, 191, 191}"), rect("{{-14, 22}, {14, -22}}", fill="{255, 255, 255}"), ell("{{-10, 40}, {10, 20}}", fill="{255, 255, 255}")), "Fittings")),
])
# (the Fab21 model factory's station B1, its parts ready made: each the generic class with B1's values, as
# the example B1Station has them; found by name in the library, its look seen there)
FAB21 = [('CapGripper', 'Gripper', 'Look = Fabelica.Handling.GripperLook.Cap, Stroke = 3.6, Gap = 41.9, T = 0.2', "B1's cap gripper (-MM2) at the rotary-linear unit's rod: a Gripper, Look Cap, its fingers closed on a cap d 41.9, 3.6 mm a finger open"), ('BottleHolder', 'Gripper', 'Look = Fabelica.Handling.GripperLook.Parallel, Stroke = 5.85, Gap = 18.3, T = 0.2', "B1's parallel gripper under the table (-MM3), which holds a bottle while its cap is screwed on: a Gripper, Look Parallel, its fingers' grooves round a bottle d 42.1, 5.85 mm open"), ('RotaryLinearUnit', 'Swivel', 'Look = Fabelica.Handling.SwivelLook.RotaryLinear, Angle = -90, Reach = 0, Height = 0, TTurn = 0.5', "B1's rotary-linear unit (-MM1), its turn: a Swivel, Look RotaryLinear, its housing up from frame_a, clockwise by 90 deg; its rod (RotaryLinearRod) hangs from frame_b"), ('RotaryLinearRod', 'Cylinder', 'Look = Fabelica.Handling.CylinderLook.RotaryLinear, Stroke = 50, Bore = 20, TExtend = 0.3, TRetract = 0.3', "B1's rotary-linear unit (-MM1), its stroke: a Cylinder, Look RotaryLinear, the rod out 50 mm; frame_a at RotaryLinearUnit's frame_b, a CapGripper at its frame_b"), ('LinearDrive', 'Cylinder', 'Look = Fabelica.Handling.CylinderLook.Slide, Length = 400, SlideAt = 140.54, SwitchAt = {112.42, 312.67}, Stroke = 80, Bore = 20, TExtend = 2, TRetract = 1', "B1's rodless linear drive of its filling unit (-MM4): a Cylinder, Look Slide, 400 mm long, its slide's stroke 80 mm, its two magnetic switches"), ('CompactCylinder', 'Cylinder', 'Look = Fabelica.Handling.CylinderLook.Compact, Length = 124.5, Bore = 32, Stroke = 80', "B1's compact cylinder over its filling unit (-MM6), the dosing piston's stop: a Cylinder, Look Compact, bore 32, 124.5 mm long"), ('RfidHead', 'Rfid', 'Look = Fabelica.Handling.RfidLook.M18', "B1's RFID head: an Rfid, Look M18, a cylindrical head M18 x 1 with its two hex nuts and its plug"), ('LaserSensor', 'Proximity', 'Range = 40, Look = Fabelica.Handling.ProximityLook.LaserOnPost, Clamp = true', "B1's laser diffuse sensor set (-BG3 to -BG10) on its post and clamp: a Proximity sensor, Look LaserOnPost, its range 40 mm"), ('ReflexSensor', 'Proximity', 'Range = 60, Look = Fabelica.Handling.ProximityLook.Reflex, Bracket = true', "B1's diffuse reflective sensor (-BG1, -BG2) on its bracket: a Proximity sensor, Look Reflex, its range 60 mm"), ('StarWheel', 'StarWheel', 'Diameter = 305, OuterDiameter = 350, Pockets = 12, PocketDiameter = 45, MouthWidth = 45, EdgeRadius = 10, Thickness = 2, Sheets = 2, SheetSpacing = 24.3, HubDiameters = {50, 100, 50, 20}, HubBottoms = {-16.29, 2, 26.3, 27.3}, HubTops = {0, 24.3, 27.3, 28.3}, HoleRadii = {109.5, 120.75, 30}, HoleAngles = {0, 14.82, 0}, HoleDiameters = {15, 15, 6}, HoleCounts = {12, 12, 6}, HoleSheets = {0, 0, 2}, Mark = false, Color = {170, 170, 175}', "B1's star wheel: a StarWheel of two sheets 24.3 mm apart, 12 pockets d 45 on a pitch circle of 305 mm, its hub and holes"), ('GuideRing', 'GuideRing', 'InnerRadius = 175, Width = 30, Thickness = 2, Bottom = 0, Cut = 69.687, InnerCornerRadii = {10, 4}, OuterCornerRadius = 8, SlotRadius = 197.5, SlotWidth = 5, SlotStarts = {-177.820, 172.020, 152.390, 142.230, 122.530, 110.920, 92.180, 82.020, 61.820, 51.660, 31.960, 21.800, 2.180, -8.000}, SlotEnds = {-172.020, 177.820, 158.200, 148.040, 128.330, 118.180, 97.980, 87.820, 67.630, 57.470, 37.770, 27.610, 7.990, -2.180}, HoleRadius = 182.74, HoleDiameter = 6, HoleAngles = {-16.571, 13.858, 44.286, 74.715, 105.143, 135.572, 166.000, 196.429}, Pillars = true, PillarHeight = 51, Color = {77, 77, 77}, PillarColor = {77, 77, 77}', "B1's guide ring round its star wheel: a GuideRing, inner radius 175 mm, cut open towards the belt, its slots, holes and pillars"), ('LeadIn', 'LeadIn', 'Length = 40, Reach = 27.179, Back = 6, TipRadius = 1.974, FlankRadius = 30.885, Shoulder = 13.88, BaseRadius = 3.655, FingerBottoms = {9.41, 39.00}, FingerTops = {19.00, 50.00}, BlockBottom = 0, BlockTop = 50, Color = {48, 135, 227}', "B1's lead-in at its star wheel's entry: a LeadIn, its two fingers and its block"), ('Conveyor', 'Conveyor', 'Length = 476.3, Width = 30, Height = 948.50, Speed = 100, BeltThickness = 0.77, BeltClearance = -0.2, DriveAt = 174.7, DriveSide = 1, MotorOffset = {2.23, 3.07}, BracketStart = true, Frame = 2, RollerRadius = 10, RollerDrop = 21, RollerSetback = 3, BeltColor = {47, 47, 47}, ProfileColor = {217, 214, 219}, PartColor = {191, 191, 191}, DriveColor = {191, 191, 191}, BracketColor = {203, 203, 203}', "B1's belt conveyor, its infeed: a Conveyor, Frame 2 (its 40 x 40 slot profile, its end units and rollers, its drive), 476.3 mm long, its belt 30 mm wide"), ('Tank', 'Tank', 'Level = 11, FittingKinds = {3, 3, 6, 6, 4, 4, 5, 5, 2, 2, 2, 2, 2, 5, 5, 5, 5, 1, 1, 1, 1, 1, 7}, FittingX = {-52.105, -52.052, 19.465, 19.402, 0.039, -0.032, -0.012, 110.949, 39.954, 40.023, 40.019, 39.962, 40.007, -111.071, -110.960, -0.053, 110.974, 39.982, 40.013, 40.021, 39.995, 40.015, 39.707}, FittingY = {-51.536, 51.964, 79.953, -79.984, 0.106, -0.044, 110.957, 74.936, -142.574, 142.620, 138.826, 148.437, -138.698, 74.978, -74.794, -111.089, -75.054, 83.357, 77.537, 73.742, -77.466, -73.576, -92.786}, FittingZ = {-6.670, -6.587, -6.255, -6.346, -412.124, 33.915, -9.561, -9.571, -199.911, -199.817, -309.838, -31.092, -309.911, -9.561, -9.683, -9.671, -9.624, -28.813, -197.567, -307.578, -197.631, -307.632, -48.127}, FittingUX = {-0.000000, 0.000000, 0.001773, 0.023387, 0.000000, 0.000000, 0.868195, 0.863218, 0.999999, -1.000000, -1.000000, -0.999994, 1.000000, 0.022926, -0.004388, 0.878816, 0.876653, 1.000000, 1.000000, 1.000000, -1.000000, -1.000000, 1}, FittingUY = {1.000000, 1.000000, -0.999945, 0.999542, 0.999998, -1.000000, -0.496080, 0.504707, -0.001098, -0.000161, -0.000358, -0.003447, 0.000482, 0.999737, 0.999990, 0.477144, -0.481119, -0.000406, -0.000261, -0.000379, 0.000194, 0.000454, 0.00008}, FittingUZ = {0.000392, -0.000494, -0.010357, -0.019182, -0.001779, 0.000368, 0.011926, -0.011250, 0.000000, 0.000000, 0.000000, 0.000000, -0.000000, -0.000108, 0.000392, 0.004130, 0.001815, 0.000000, 0.000000, 0.000000, 0.000000, 0.000000, 0.00019}, FittingVX = {-1.000000, -1.000000, -0.999944, 0.999711, -1.000000, -1.000000, 0.496155, -0.504726, 0.000038, 0.000006, 0.000012, 0.000133, -0.000016, -0.999658, -0.999990, -0.477139, 0.481087, -0.000014, -0.000009, -0.000013, 0.000007, 0.000016, 0.00019}, FittingVY = {0.000000, -0.000000, -0.001665, -0.023488, -0.000001, -0.000000, 0.868224, 0.863279, 0.034832, -0.034655, -0.034870, -0.038694, 0.034147, 0.022926, -0.004388, 0.878825, 0.876629, -0.034403, -0.034686, -0.034516, 0.035398, 0.035528, 0.00044}, FittingVZ = {-0.000074, -0.000051, -0.010418, -0.005092, -0.000482, -0.000743, -0.004278, 0.001205, -0.999393, -0.999399, -0.999392, -0.999251, -0.999417, 0.012574, -0.000075, -0.002178, 0.008795, -0.999408, -0.999398, -0.999404, -0.999373, -0.999369, -1}', "B1's supply tank of 10 l with its fittings: a Tank, its lid's and holder's fittings, its outlet's valve and tubes, its float level switch; its water 11 cm high")]
parts["Handling"][1].append("    package Fab21 \"The Fab21 model factory's bottling station B1, its parts ready made: each a class of this library with B1's values, as the example B1Station has them (its bottle and cap: Fabelica.Handling.Fab21Bottle and Fab21Cap)\"\n"
    + "".join("      model %s \"%s\"\n        extends Fabelica.Handling.%s(%s);\n      end %s;\n" % (n, d, b, m, n) for n, b, m, d in FAB21)
    + "    end Fab21;\n")
# Electronics -------------------------------------------------------------------------------------
# What sits at a microcontroller's pins (an MCU block's, fabelica's emulated Raspberry Pi Pico 2):
# each part's Pin in volts, the pin's side, and the plant's side in its units. A pin as the MCU
# block has it: an input the voltage held on it over a model step, an output its mean voltage over
# the step (a PWM's duty times VDD). An output pin is a 3.3 V push-pull stage, a switched constant
# voltage source with the source resistance of its drive strength (ROut); a part takes the pin's
# mean as the duty of that source and works out its own load from it (a LED's current at a PWM's
# duty is not the LED's at the mean voltage). Sensors give their circuit's voltage into the pin,
# which takes no current (an ADC's input, a Schmitt trigger's).
# ponytail: means over a model step; edges in microseconds (a servo's single pulses, a button's
# bounce, an HC-SR04's echo) are the SPICE coupling's (ARCHITECTURE.md, phase 8)
# (WHITE: Handling's, above)
def dynw(cond): return "DynamicSelect(%s, %s)" % (WHITE, cond)
PIN_OUT = rout("Pin", pin_r(0), "V", "Voltage into the microcontroller's pin, in V (an MCU block's GPn)")
PIN_IN = rin("Pin", pin_l(0), "V", "The microcontroller's pin, in V: its mean voltage over a model step (an MCU block's GPn)", start="0")
VDD_PAR = par("Real", "VDD", "3.3", "V", "Supply voltage of the microcontroller and its circuit (the Pico's 3V3)")
M_SENSE = '''      Interfaces.MeasureIn Measure "Measuring point the sensor is at (a tank's, a room's, a line's)" annotation(Placement(transformation(origin = {0, 100}, extent = {{-10, -10}, {10, 10}}, rotation = -90)));
'''
LAG = par("Real", "T1", "2.0", "s", "Time constant of the sensor's lag (in water some seconds, in air a minute), above 0") + par("Real", "TemperatureStart", "20.0", "degC", "Its temperature at the start: as the plant's")
def chip_ic(*gs): return icon(rect("{{-80, 60}, {80, -60}}"), *gs, name("{{-150, 105}, {150, 70}}"))
def resistor(x0, y0, x1, y1): return rect("{{%s, %s}, {%s, %s}}" % (fmt(x0), fmt(y0), fmt(x1), fmt(y1)))
def volts(ext): return live(ext, 'String(Pin, format = ".2f") + " V"')
def epin(n, ext, desc, neg=False):
    """An electrical pin of the MSL's analog library (a circuit's node at a pin of the chip's)."""
    return '      Modelica.Electrical.Analog.Interfaces.%s %s "%s" annotation(Placement(transformation(extent = %s)));\n' % ("NegativePin" if neg else "PositivePin", n, desc, ext)
# (the electrical side of a pin: its circuit built of Modelica.Electrical.Analog's parts, a 24 V
# world's too; with a model step short against the circuit's time constants, Simulate's Interval
# 1 us say, each edge of a PWM, of a bouncing contact, is there: fabelica#25)
GPIO_OUT_EQ = """      connect(Pin, source.v);
      connect(source.p, r.p);
      connect(r.n, p);
      connect(source.n, n);
"""
GPIO_IN_EQ = """      assert(RPull > 0 and CHum >= 0 and FMains > 0, "GPIOPin: RPull and FMains above 0, CHum 0 or more");
      Pin = p.v - n.v;
      // (its pull resistor as the program sets it, the leakage of a pin, the mains it picks up while
      // no pull and no output holds it, the clamp diodes to VDD and ground, and its output stage over
      // the share of the step the chip drives it, high or low, behind the output resistance of its
      // drive strength; one equation whatever the pad, so that none of it is a structural choice)
      p.i = up*(Pin - VDD)/RPull + down*Pin/RPull + Pin*1e-9 + (1 - up)*(1 - down)*(1 - min(1, ChipHigh + ChipLow))*(Pin - Mains)*YHum
        + noEvent(max(Pin - VDD - 0.3, 0) + min(Pin + 0.3, 0))/10 - e9*Leak + ((ChipHigh + ChipLow)*Pin - ChipHigh*VDD)/ROut;
      p.i + n.i = 0;
"""
# (an output's drive, fabelica#28: the share of the model's step the chip drives its pin high and low,
# and its drive strength, as a run gives them where Pin is an MCU block's input pin)
CHIP_DRIVE = ('      Real ChipHigh = 0 "Share of the model\'s step its chip drives the pin high (Pin.OUT and 1): 0 to 1 (a run gives it where Pin is an MCU block\'s input pin); 0 elsewhere";\n'
              + '      Real ChipLow = 0 "Share of the step its chip drives it low (Pin.OUT and 0, an open drain\'s 0): 0 to 1 (a run gives it); 0 elsewhere";\n'
              + '      Real ChipDrive = 1 "Its drive strength as its program sets it (drive = Pin.DRIVE_0 to Pin.DRIVE_3: 0 to 3, 2, 4, 8, 12 mA; a run gives it); 1 elsewhere, 4 mA, MicroPython\'s";\n')
# (the RP2350's output resistance, about 50 Ohm at 4 mA, a quarter at four times the drive)
DRIVE_PROT = '      Real ROut(unit = "Ohm") = 200/(if ChipDrive < 0.5 then 2 elseif ChipDrive < 1.5 then 4 elseif ChipDrive < 2.5 then 8 else 12) "Its output resistance at its drive strength";\n'
# (an RP2350 A2's erratum E9, fabelica#28: with its input buffer on, a pin leaks up to 120 uA towards
# 2.2 V once it was above about 1 V, which holds it there, at 2.16 V against its pull-down as measured
# on a board; one that never was stays low; an outside pull-down of 8.2 kOhm or less takes it below
# 1 V, where the chip reads 0. Whether it holds is the chip's bridge's to say, from the pin's voltage
# at each step (ChipPull 4 more): the leak's two solutions as one equation, or a latch on a relation
# of the pin's, left a solver's step from 3.3 V at the low one, or a floating pin's crossing unseen)
E9_PROT = '      Real Leak(unit = "A") = noEvent(min(120e-6, max(0, 2.2 - Pin)/1e3)) "The A2 stepping\'s leakage (erratum E9)";\n'
# (the pull of a pin at an MCU block's input, fabelica#28: what its program sets, Pin.PULL_UP, given by
# a run to the part at that pin; and the mains a floating pin picks up, as a wire or a hand couples it in)
CHIP_PULL = '      Real ChipPull = -1 "The pull resistor the chip\'s program sets on its pin: 0 none, 1 up, 2 down, 4 more where an RP2350 A2\'s erratum E9 is on it (a run gives it where Pin is an MCU block\'s input pin); -1 elsewhere";\n'
HUM_PARS = (par("Real", "CHum", "1e-12", "F", "Its coupling to the mains (a wire's, a hand's): a pin no pull resistor holds picks up the mains through it, and reads its frequency; 0: none")
            + par("Real", "FMains", "50", "Hz", "Frequency of the mains (230 V)"))
# (the mains through CHum as a resistance of its impedance at FMains: the amplitude right, the phase not)
HUM_PROT = '      Real Mains(unit = "V") = 230*sqrt(2)*sin(2*Modelica.Constants.pi*FMains*time);\n      final parameter Real YHum(unit = "S") = 2*Modelica.Constants.pi*FMains*CHum;\n'
def chip_pull(up, down):
    """A pin's pull, up and down (1 or 0): the chip's where a run gives it, else `up` and `down`; e9 1
    where the chip's erratum E9 is on the pin."""
    return ('      Real e9 = if ChipPull > 3.5 then 1 else 0;\n'
            + '      Real up = if ChipPull < -0.5 then (%s) else if abs(ChipPull - 4*e9 - 1) < 0.5 then 1 else 0;\n' % up
            + '      Real down = if ChipPull < -0.5 then (%s) else if ChipPull - 4*e9 > 1.5 then 1 else 0;\n' % down)
SENSOR3_EQ = """      assert(Ron > 0 and RSupply > 0 and GOff >= 0, "Sensor3Wire: Ron and RSupply above 0, GOff 0 or more");
      // (the output transistor's voltage and current: PNP from Plus to Out, NPN from Out to Minus)
      vT = pnp*(Plus.v - Out.v) + npn*(Out.v - Minus.v);
      // (as the MSL's ideal switches: a curve parameter s, its current on and its voltage off)
      vT = if Detected then sT*Ron else sT;
      iT = if Detected then sT else sT*GOff;
      Plus.i = (Plus.v - Minus.v)/RSupply + pnp*iT;
      Out.i = npn*iT - pnp*iT;
      Plus.i + Out.i + Minus.i = 0;
      Switched = Detected;
"""
INPUT24_EQ = """      assert(R > 0, "Input24V: R is to be above 0");
      V = p.v - n.v;
      p.i = V/R;
      p.i + n.i = 0;
      // (IEC 61131-2: on from VOn, off at 5 V and below, between them as it was; at the start as
      // its voltage is then, off between them)
      when initial() then
        On = V >= VOn;
      elsewhen V >= VOn then
        On = true;
      elsewhen V <= 5 then
        On = false;
      end when;
      Pin = if On then VDD else 0;
"""
HIGHSIDE_EQ = """      assert(Ron > 0 and VClamp > 0 and RClamp > 0 and GOff >= 0, "HighSideSwitch: Ron, VClamp, RClamp above 0, GOff 0 or more");
      On = Pin > VDD/2;
      v = Plus.v - Out.v;
      // (as the MSL's ideal switches: a curve parameter s, its current on and its voltage off, so
      // that a coil alone behind it starts and switches off well conditioned; off, its active clamp
      // conducts once the voltage across it reaches VClamp, so that an inductive load's current dies
      // out there, at Out L+ minus VClamp: by max, not a branch, which the solver cannot cross in s)
      v = if On then s*Ron else s;
      Plus.i = if On then s else s*GOff + max(s - VClamp, 0)/RClamp;
      Plus.i + Out.i = 0;
      I = Plus.i;
"""
SOLENOID_EQ = """      assert(R > 0 and L > 0 and RLoss > 0 and IPullIn > IDropOut and IDropOut >= 0, "Solenoid: R, L and RLoss above 0, IPullIn above IDropOut, IDropOut 0 or more");
      p.i + n.i = 0;
      // (RLoss across the coil: its eddy currents' losses, and a way for its current once nothing
      // outside it conducts, without which the run's solver cannot go on)
      p.i = I + (p.v - n.v)/RLoss;
      L*der(I) = p.v - n.v - R*I;
      when I >= IPullIn then
        Open = true;
      elsewhen I <= IDropOut then
        Open = false;
      end when;
"""
BOUNCE_EQ = """      assert(Bounces >= 0 and BounceTime > 0 and Ron > 0 and Goff >= 0, "BouncingSwitch: Bounces 0 or more, BounceTime and Ron above 0, Goff 0 or more");
      // (its edges after a change, each an event at its time: the k-th of the 2*Bounces at
      // BounceTime*(1 - (1 - k/(2*Bounces))^2) after it, ever closer as a contact's bounces die away)
      when {change(Closed), time >= pre(next)} then
        since = if change(Closed) then time else pre(since);
        edges = if change(Closed) then 0 else pre(edges) + 1;
        next = if edges < 2*Bounces then since + BounceTime*(1 - (1 - (edges + 1)/(2*Bounces))^2) else 1e60;
      end when;
      Contact = if edges - 2*div(edges, 2) == 0 then Closed else not Closed;
      v = p.v - n.v;
      p.i + n.i = 0;
      p.i = if Contact then v/Ron else v*Goff;
"""
LED_COLOURS = [("Red", "{239, 68, 68}", "{254, 202, 202}"), ("Green", "{34, 197, 94}", "{187, 247, 208}"), ("Yellow", "{234, 179, 8}", "{254, 240, 138}"),
               ("Blue", "{59, 130, 246}", "{191, 219, 254}"), ("White", "{250, 250, 250}", "{244, 244, 245}")]
def led_lens(c, full, dim):
    return vis(ell("{{-30, 40}, {30, -20}}", fill=dynw("if Brightness > 50 then %s elseif Brightness > 5 then %s else %s" % (full, dim, WHITE))), "visible = DynamicSelect(%s, Colour == LEDColour.%s)" % ("true" if c == "Red" else "false", c))
PT1000_EQ = '''      assert(T1 > 0, "PT1000: T1 is to be above 0");
      T1*der(T) = Measure.T - T;
      R = R0*(1 + 3.9083e-3*T - 5.775e-7*T^2 + noEvent(if T < 0 then -4.183e-12*(T - 100)*T^3 else 0));
      Pin = VDD*R/(R + RRef);
'''
NTC_EQ = '''      assert(T1 > 0, "NTC: T1 is to be above 0");
      T1*der(T) = Measure.T - T;
      R = R25*exp(Beta*(1/(T + 273.15) - 1/298.15));
      Pin = VDD*R/(R + RRef);
'''
SENSOR_VARS = '''      Real T(unit = "degC", start = TemperatureStart) "The sensor's temperature, lagged";
      Real R(unit = "Ohm") "Its resistance";
'''
ULTRASONIC_EQ = '''      assert(SoundSpeed > 0 and EchoDelay >= 0 and MaxRange > MinRange, "UltrasonicSensor: SoundSpeed above 0, EchoDelay not below 0, MaxRange above MinRange");
      // (its pulses: the chip's count where it gives one, else Trig's own, at their ends)
      when Trig < VDD/2 then
        counted = pre(counted) + 1;
      end when;
      pulses = if ChipRises >= 0 then ChipRises else counted;
      // (each new pulse a measurement: its echo EchoDelay on, as long as the sound's way there and back)
      when pulses > pre(taken) + 0.5 then
        taken = pulses;
        start = time + EchoDelay;
        width = if Distance >= MinRange and Distance <= MaxRange then 2*Distance/SoundSpeed else 0.038;
      // (its chip started anew, a program saved during a run: its count from 0, a new base)
      elsewhen pulses < pre(taken) - 0.5 then
        taken = pulses;
        start = pre(start);
        width = pre(width);
      end when;
      Echo = if time >= start and time < start + width then VDD else 0;
'''
STEPPER_EQ = '''      assert(StepsPerRev > 0 and HoldingTorque > 0 and J > 0 and Damping >= 0, "Stepper: StepsPerRev, HoldingTorque and J above 0, Damping not below 0");
      // (its edges: the chip's count where it gives one, else Step's own rising through VDD/2)
      when Step > VDD/2 then
        counted = pre(counted) + 1;
      end when;
      rises = if ChipRises >= 0 then ChipRises else counted;
      // (each new edge a step, signed by Dir as it is then)
      when rises > pre(taken) + 0.5 then
        target = pre(target) + (if Dir > VDD/2 then 1 else -1)*(rises - pre(taken));
        taken = rises;
      // (its chip started anew, a program saved during a run: its count from 0, its edges since then steps)
      elsewhen rises < pre(taken) - 0.5 then
        target = pre(target) + (if Dir > VDD/2 then 1 else -1)*rises;
        taken = rises;
      end when;
      Steps = target;
      // (the rotor pulled towards its field's position, StepsPerRev/4 teeth: its stable points a step apart)
      J*der(w) = -HoldingTorque*sin(StepsPerRev/4*(phi - 2*Modelica.Constants.pi*target/StepsPerRev)) - Damping*w + flange.tau;
      der(phi) = w;
      flange.phi = phi;
      Angle = phi*180/Modelica.Constants.pi;
    initial equation
      // (its field where its rotor is, to the step: 0 at its start; a run from a snapshot's rotor where it was)
      target = floor(phi*StepsPerRev/(2*Modelica.Constants.pi) + 0.5);
'''
SERVO_EQ = '''      assert(Period > 0 and PulseMax > PulseMin and Range > 0 and Speed > 0, "Servo: Period, Range, Speed above 0, PulseMax above PulseMin");
      der(integral) = Pin;
      past.u = integral;
      assert(VDD > 0, "Servo: VDD is to be above 0");
      // (the chip's last pulse, fabelica#27; else the pin's mean over the last Period times Period,
      // over VDD: before a first Period has passed, the mean is not yet one: it stays at AngleStart)
      Pulse = if ChipPulse > -0.5 then ChipPulse else noEvent(max(integral - past.y, 0))/VDD;
      Target = Range*noEvent(min(max((Pulse - PulseMin)/(PulseMax - PulseMin), 0), 1));
      der(Angle) = noEvent(if (ChipPulse < -0.5 and time < past.delayTime) or Pulse < 0.9*PulseMin then 0 else max(-Speed, min(Speed, (Target - Angle)/0.01)));
      Position = 100*Angle/Range;
'''
parts["Electronics"] = ('"What sits at a microcontroller\'s pins (an MCU block\'s, the emulated Raspberry Pi Pico 2): sensors in their circuits into an input pin (PT1000, NTC, potentiometer, push button, pressure sensor, a 4-20 mA loop\'s shunt) and what an output pin drives (LED, seven-segment digit, relay module, hobby servo, MOSFET power stage); sensors and displays on the chip\'s I2C, SPI and one-wire lines (BMP280, MAX31865, MPU6050, DS18B20, DHT22, SSD1306, LCD1602, WS2812), which its program talks to as to the real ones, a display\'s picture on its symbol. Pin in V; an output pin\'s mean voltage over a model step taken as the duty of a 3.3 V push-pull source"', [
    'type PullResistor = enumeration(None "None: the pin floats unless its circuit drives it", Up "Pin.PULL_UP: to VDD", Down "Pin.PULL_DOWN: to ground") "A GPIO\'s pull resistor, as its program sets it";\n',
    block("GPIOOutput", "Output pin as its circuit sees it: the push-pull stage of an MCU block's output pin, its voltage Pin (GPn, in V) behind its output resistance R, between p and n (n the circuit's ground, the Pico's GND). A circuit of Modelica.Electrical.Analog's parts behind it; with a model step short against its time constants (Simulate, Interval 1 us) each edge of a PWM is there, with a long one the step's mean",
          par("Real", "R", "50.0", "Ohm", "Output resistance: the RP2350's at its drive strength of 4 mA (MicroPython's default) about 50 Ohm, at 12 mA about 17 Ohm")
          + PIN_IN + epin("p", pin_r(0), "The pin, to its circuit") + epin("n", pin_b(0), "Ground, the Pico's GND", neg=True)
          + '      Real V(unit = "V") = p.v - n.v "The pin\'s voltage, loaded";\n      Real I(unit = "mA") = -1000*p.i "Current out of the pin, mA";\n',
          GPIO_OUT_EQ,
          chip_ic(rect("{{-40, 30}, {0, -30}}"), line([(0, 0), (100, 0)]), resistor(20, 8, 60, -8), live("{{-75, -10}, {75, -32}}", 'String(V, format = ".2f") + " V"'), live("{{-75, -34}, {75, -56}}", 'String(I, format = ".1f") + " mA"')),
          protected="      Modelica.Electrical.Analog.Sources.SignalVoltage source;\n      Modelica.Electrical.Analog.Basic.Resistor r(R = R);\n"),
    block("GPIOPin", "Pin of an MCU block as its circuit sees it, its pad as its program sets it: the voltage between p and n (n the circuit's ground) goes to Pin, an MCU block's input pin (GPn, in V; above VDD/2 the chip reads high); its pull resistor to VDD or ground (Pin.PULL_UP, Pin.PULL_DOWN); while the program drives it (Pin.OUT, an open drain's 0) its push-pull stage, behind the output resistance of its drive strength (2, 4, 8, 12 mA: 100, 50, 25, 17 Ohm); its clamp diodes; on an RP2350 A2 its leakage (erratum E9: once high, a pin with its pull-down stays at 2.2 V). At an MCU block's input pin the pad is the chip's, no wire needed; elsewhere Pull says the pull, and it drives nothing. A circuit of Modelica.Electrical.Analog's parts at it: a button, a LED without a resistor, a line two pins share",
          par("PullResistor", "Pull", "PullResistor.Up", "", "Its pull resistor where no MCU block's program sets it: Up (Pin.PULL_UP), Down (Pin.PULL_DOWN) or None. At an MCU block's input pin the program's own counts (ChipPull)") + par("Real", "RPull", "50e3", "Ohm", "The pull resistor: the RP2350's about 50 kOhm") + VDD_PAR + HUM_PARS + CHIP_PULL + CHIP_DRIVE
          + '      Boolean Held = ChipPull > 3.5 "Its pin held at about 2.2 V by an RP2350 A2\'s leakage (erratum E9): once it was high, with the block\'s stepping A2";\n'
          + '      Real I(unit = "mA") = -1000*p.i "Current out of the pin into its circuit, mA";\n'
          + epin("p", pin_l(0), "The pin, to and from its circuit") + epin("n", pin_b(0), "Ground, the Pico's GND", neg=True) + PIN_OUT,
          GPIO_IN_EQ,
          chip_ic(rect("{{0, 30}, {40, -30}}"), line([(-100, 0), (0, 0)]), live("{{-75, -10}, {75, -32}}", 'if ChipHigh + ChipLow > 0.5 then (if ChipHigh > ChipLow then "drives 1" else "drives 0") elseif Pin > VDD/2 then "high" else "low"'), volts("{{-75, -34}, {75, -56}}")),
          protected=chip_pull("if Pull == PullResistor.Up then 1 else 0", "if Pull == PullResistor.Down then 1 else 0") + HUM_PROT + E9_PROT + DRIVE_PROT),
    block("GPIOInput", "Input pin as its circuit sees it: a GPIOPin by its earlier name, the same pad (its pull as the program sets it, its output while the program drives it)",
          "      extends GPIOPin;\n", "", "annotation()"),
    block("BouncingSwitch", "Switch or push button whose contact bounces, as a mechanical one does: after each change of Closed it opens and closes again Bounces times within BounceTime, ever faster as the bounces die away, then holds; between p and n, Ron closed, Goff open. At a GPIOInput an interrupt on its edges counts each bounce (debouncing, exercises with Pin.irq)",
          par("Integer", "Bounces", "3", "", "Bounces after each change (0: a clean contact)") + par("Real", "BounceTime", "2e-3", "s", "Time its bouncing lasts after a change, a push button's some 1 to 5 ms")
          + par("Real", "Ron", "0.05", "Ohm", "Its resistance closed") + par("Real", "Goff", "1e-9", "S", "Its conductance open")
          + rin("Closed", pin_l(40), "", "It is operated: closed (a push button pressed)", boolean=True)
          + epin("p", pin_l(-20), "One side of its contact") + epin("n", pin_r(-20), "The other side", neg=True)
          + '      Boolean Contact "Its contact now: closed, or open in a bounce";\n      Real v(unit = "V") "Voltage across it";\n',
          BOUNCE_EQ,
          chip_ic(line([(-100, -20), (-30, -20)]), line([(30, -20), (100, -20)]), line([(-30, -20), (30, 0)], thick="0.5"), rect("{{-30, 40}, {30, 25}}", fill=state("Contact")),
                  live("{{-75, -34}, {75, -56}}", 'if Contact then "closed" else "open"')),
          protected='      discrete Real since(start = -1e9) "Its last change";\n      discrete Real next(start = 1e60) "Its next edge";\n      discrete Integer edges(start = 2*Bounces) "Its bouncing\'s edges since";\n'),
    'type SensorOutput = enumeration(PNP "PNP: switches its output to Plus (+24 V), sourcing", NPN "NPN: switches its output to Minus (0 V), sinking") "A three-wire sensor\'s switching output";\n',
    'type InputType = enumeration(Type1 "Type 1: on from 15 V", Type3 "Type 3: on from 11 V, for two-wire sensors too") "A 24 V digital input\'s type after IEC 61131-2";\n',
    block("Sensor3Wire", "Three-wire sensor with a switching output, as a light barrier or an inductive proximity switch at a conveyor: supplied between Plus (+24 V, brown) and Minus (0 V, blue), its output Out (black) switched while Detected (the object is there): PNP to Plus, NPN to Minus, through Ron; open, its leakage GOff. It draws RSupply's current itself",
          par("SensorOutput", "Output", "SensorOutput.PNP", "", "PNP (to +24 V, the usual one) or NPN (to 0 V)") + par("Real", "Ron", "10.0", "Ohm", "Its output transistor on: a drop of a volt or two at its rated current")
          + par("Real", "RSupply", "2400.0", "Ohm", "Its own consumption: 10 mA at 24 V") + par("Real", "GOff", "1e-7", "S", "Its output's leakage open")
          + rin("Detected", pin_l(0), "", "The object is there: its output switched", boolean=True)
          + epin("Plus", pin_r(40), "+24 V (brown)") + epin("Out", pin_r(0), "Its switching output (black)") + epin("Minus", pin_r(-40), "0 V (blue)", neg=True)
          + rout("Switched", pin_b(0), "", "Its output switched", boolean=True, rot=-90)
          + '      Real vT(unit = "V") "Voltage across its output transistor";\n      Real iT(unit = "A") "Current through it";\n      Real sT(start = 0) "Its curve parameter: its current on, its voltage off";\n',
          SENSOR3_EQ,
          chip_ic(line([(80, 40), (100, 40)]), line([(80, 0), (100, 0)]), line([(80, -40), (100, -40)]), ell("{{-55, 25}, {-5, -25}}", fill=state("Detected")),
                  text("{{0, 50}, {78, 20}}", "%Output"), live("{{0, -20}, {78, -45}}", 'if Detected then "on" else "off"')),
          protected='      final parameter Real pnp = if Output == SensorOutput.PNP then 1 else 0;\n      final parameter Real npn = 1 - pnp;\n'),
    block("Input24V", "Digital input for 24 V in front of a 3.3 V pin, as a PLC's after IEC 61131-2: its input resistance R between In and Minus; on from VOn (type 1: 15 V, type 3: 11 V), off at 5 V and below, between them as it was; Pin (to an MCU block's input pin) VDD while on, 0 while off, as an optocoupler's output gives it",
          par("InputType", "Type", "InputType.Type3", "", "Type 1 (on from 15 V) or type 3 (on from 11 V)") + par("Real", "R", "4700.0", "Ohm", "Input resistance: 5 mA at 24 V (IEC 61131-2: 2 mA at least, on)") + VDD_PAR
          + epin("p", pin_l(20), "Its terminal In, the signal of 0 to 24 V") + epin("n", pin_l(-20), "Its terminal Minus, 0 V", neg=True) + PIN_OUT
          + '      Real V(unit = "V") "The input\'s voltage";\n      Boolean On(start = false) "It reads on";\n',
          INPUT24_EQ,
          chip_ic(line([(-100, 20), (-80, 20)]), line([(-100, -20), (-80, -20)]), text("{{-75, 50}, {75, 22}}", "24 V IN"), rect("{{-20, 15}, {20, -15}}", fill=state("On")),
                  live("{{-75, -25}, {75, -50}}", 'String(V, format = ".1f") + " V"')),
          protected='      final parameter Real VOn(unit = "V") = if Type == InputType.Type1 then 15 else 11 "On from it";\n'),
    block("HighSideSwitch", "Digital output for 24 V, as a PLC's: a high-side switch that connects Out to Plus (+24 V) through Ron while Pin (an MCU block's output pin, in V) is above VDD/2. Off, its active clamp limits the voltage across it to VClamp, so that an inductive load's current dies out without a freewheeling diode, at Out L+ minus VClamp",
          par("Real", "Ron", "0.2", "Ohm", "Its resistance on") + par("Real", "VClamp", "48.0", "V", "Its clamp off: the voltage across it at most (at Out L+ minus 48 V, -24 V)")
          + par("Real", "RClamp", "1.0", "Ohm", "Its clamp's resistance") + par("Real", "GOff", "1e-8", "S", "Its leakage off") + VDD_PAR
          + PIN_IN + epin("Plus", pin_r(30), "+24 V (L+)") + epin("Out", pin_r(-30), "Its output, to the load")
          + '      Boolean On "It is on";\n      Real v(unit = "V") "Voltage across it";\n      Real I(unit = "A") "Current out of Out";\n      Real s(start = 0) "Its curve parameter: its current on, its voltage off";\n',
          HIGHSIDE_EQ,
          chip_ic(line([(80, 30), (100, 30)]), line([(80, -30), (100, -30)]), text("{{-75, 50}, {75, 22}}", "24 V OUT"), rect("{{-20, 15}, {20, -15}}", fill=state("On")),
                  live("{{-75, -25}, {75, -50}}", 'String(1000*I, format = ".0f") + " mA"'))),
    block("Solenoid", "Solenoid valve's coil, an inductive load on 24 V: R and L in series between p and n, RLoss across them; its armature pulls in (Open) once the current reaches IPullIn and drops out below IDropOut. Switched off, the coil's current needs a way: a freewheeling diode across it (slow, a few L/R), or an output's clamp (fast, at a high voltage)",
          par("Real", "R", "100.0", "Ohm", "Its resistance: 0.24 A and 5.8 W at 24 V") + par("Real", "L", "0.2", "H", "Its inductance")
          + par("Real", "RLoss", "1e4", "Ohm", "Across its coil: its eddy currents' losses")
          + par("Real", "IPullIn", "0.15", "A", "Current that pulls the armature in") + par("Real", "IDropOut", "0.05", "A", "Current below which it drops out")
          + epin("p", pin_l(0), "One end of its coil") + epin("n", pin_r(0), "The other end", neg=True)
          + rout("Open", pin_b(0), "", "Its valve open: the armature pulled in", boolean=True, rot=-90)
          + '      Real I(unit = "A", start = 0, fixed = true) "Current through its coil";\n',
          SOLENOID_EQ,
          chip_ic(line([(-100, 0), (-60, 0)]), line([(60, 0), (100, 0)]), rect("{{-60, 18}, {60, -18}}", fill=state("Open")),
                  *[line([(x, 18), (x, -18)]) for x in range(-40, 41, 20)], live("{{-75, -25}, {75, -50}}", 'String(1000*I, format = ".0f") + " mA"'))),
    'type LEDColour = enumeration(Red "Red, Vf about 2.0 V", Green "Green, about 2.1 V (a pure green 3 V)", Yellow "Yellow, about 2.1 V", Blue "Blue, about 3.0 V", White "White, about 3.0 V") "A LED\'s colour, for its symbol";\n',
    block("PT1000", "PT1000 temperature sensor in a voltage divider at an ADC pin: RRef from VDD to Pin, the PT1000 from Pin to ground; Pin = VDD*R/(R + RRef), R after IEC 60751 (Callendar-Van Dusen: R0*(1 + A*T + B*T^2), below 0 degC with C*(T - 100)*T^3 too). With RRef 1 kOhm: 1.65 V at 0 degC, 1.92 V at 100 degC, some 2.6 mV/K, 0.3 K a step of the Pico's 12-bit ADC; the program works T out of the voltage. Its self-heating left out (1.6 mA, 2.7 mW); the sensor follows its measuring point's temperature through a lag of T1",
          par("Real", "R0", "1000.0", "Ohm", "Its resistance at 0 degC: 1000 (PT1000), 100 (PT100)") + par("Real", "RRef", "1000.0", "Ohm", "Resistor from VDD to the pin: about R0 for the most voltage per kelvin") + VDD_PAR + LAG
          + M_SENSE + PIN_OUT + SENSOR_VARS, PT1000_EQ,
          chip_ic(resistor(-60, 12, 0, -12), line([(-75, 0), (-60, 0)]), line([(0, 0), (80, 0)]), line([(-60, -12), (0, 12)]), text("{{-70, 50}, {70, 22}}", "PT1000"),
                  live("{{-75, -20}, {75, -38}}", 'String(T, format = ".1f") + " °C"'), volts("{{-75, -40}, {75, -58}}"))),
    block("NTC", "NTC thermistor in a voltage divider at an ADC pin, as the common 10 kOhm modules: RRef from VDD to Pin, the NTC from Pin to ground; R = R25*exp(Beta*(1/T - 1/298.15 K)), Pin = VDD*R/(R + RRef): VDD/2 at 25 degC, falling as it warms, steeply nonlinear. The sensor follows its measuring point's temperature through a lag of T1",
          par("Real", "R25", "10000.0", "Ohm", "Its resistance at 25 degC") + par("Real", "Beta", "3950.0", "K", "Its B value (B25/85)") + par("Real", "RRef", "10000.0", "Ohm", "Resistor from VDD to the pin") + VDD_PAR + LAG
          + M_SENSE + PIN_OUT + SENSOR_VARS, NTC_EQ,
          chip_ic(resistor(-60, 12, 0, -12), line([(-75, 0), (-60, 0)]), line([(0, 0), (80, 0)]), line([(-68, -18), (8, 18), (18, 18)]), text("{{-70, 50}, {70, 22}}", "NTC"),
                  live("{{-75, -20}, {75, -38}}", 'String(T, format = ".1f") + " °C"'), volts("{{-75, -40}, {75, -58}}"))),
    block("Potentiometer", "Potentiometer as a set point knob, between VDD and ground, its wiper at an ADC pin: Pin = VDD*Position/100 (linear). Position from a diagram's input: in Real time a slider",
          VDD_PAR + rin("Position", pin_l(0), "%", "Position of the knob, 0 to 100 %", start="50") + PIN_OUT,
          "      Pin = VDD*noEvent(min(max(Position, 0), 100))/100;\n",
          chip_ic(rect("{{-60, 30}, {60, 10}}"), rect("{{-60, 30}, DynamicSelect({-60, 10}, {-60 + 1.2*min(max(Position, 0), 100), 10})}", fill=VALUE, line=VALUE),
                  live("{{-75, 2}, {75, -24}}", 'String(Position, format = ".0f") + " %"'), volts("{{-75, -30}, {75, -56}}"))),
    block("PushButton", "Push button at a GPIO pin with its pull resistor: with PullUp (the RP2350's own, or a resistor to VDD) the button pulls the pin to ground, Pin VDD while released and 0 while pressed (active low, the usual way); without, a pull-down and the button to VDD (active high). At an MCU block's input pin the pull is the one its program sets (Pin.PULL_UP, Pin.PULL_DOWN): with none, the released button leaves the pin floating, and it picks up the mains. Pressed from a diagram's Boolean input: in Real time a switch",
          VDD_PAR + par("Boolean", "PullUp", "true", "", "true: the button to ground, pressed 0 V (active low), the pin pulled up; false: to VDD, pressed VDD, the pin pulled down. At an MCU block's input pin the program's pull counts (ChipPull)") + HUM_PARS + CHIP_PULL
          + rin("Pressed", pin_l(0), "", "The button is pressed", boolean=True) + PIN_OUT,
          "      assert(CHum >= 0 and FMains > 0, \"PushButton: FMains above 0, CHum 0 or more\");\n"
          "      // (released: the pin as its pull holds it; floating, the mains through CHum against its leakage,\n"
          "      // 1 GOhm, within its clamp diodes)\n"
          "      Pin = if Pressed then (if PullUp then 0 else VDD) else if up > 0.5 then VDD else if down > 0.5 then 0\n"
          "        else noEvent(max(-0.3, min(VDD + 0.3, Mains*YHum/(1e-9 + YHum))));\n",
          chip_ic(rect("{{-30, 40}, {30, 20}}", fill=state("Pressed")), line([(-50, 10), (50, 10)]), line([(0, 20), (0, 10)]),
                  live("{{-75, -10}, {75, -32}}", 'if Pressed then "pressed" else "released"'), volts("{{-75, -34}, {75, -56}}")),
          protected=chip_pull("if PullUp then 1 else 0", "if PullUp then 0 else 1") + HUM_PROT),
    block("PressureSensor", "Pressure sensor with a ratiometric analog output at an ADC pin (as the XGZP and MPX types run at 3.3 V): Pin from 10 % of VDD at RangeLow to 90 % at RangeHigh, linear in the gauge pressure at its measuring point (over AmbientPressure, as a tank's), held within 5 and 95 %. At a tank's bottom it measures the level: 0.098 bar a metre of water",
          par("Real", "RangeLow", "0.0", "bar", "Gauge pressure at 10 % of VDD") + par("Real", "RangeHigh", "0.1", "bar", "Gauge pressure at 90 % of VDD (0.1 bar: 1 m of water)")
          + par("Real", "AmbientPressure", "1.0", "bar", "Ambient pressure, which the gauge pressure is over: as the tank's AmbientPressure") + VDD_PAR
          + M_SENSE + PIN_OUT + '      Real Gauge(unit = "bar") = Measure.p - AmbientPressure "Gauge pressure at its measuring point";\n',
          '      assert(RangeHigh > RangeLow, "PressureSensor: RangeHigh is to be above RangeLow");\n'
          + "      Pin = VDD*noEvent(min(max(0.1 + 0.8*(Gauge - RangeLow)/(RangeHigh - RangeLow), 0.05), 0.95));\n",
          chip_ic(ell("{{-30, 45}, {30, -15}}"), line([(0, 15), (18, 33)], thick="0.5"), live("{{-75, -20}, {75, -38}}", 'String(Gauge, format = ".3f") + " bar"'), volts("{{-75, -40}, {75, -58}}"))),
    block("CurrentShunt", "Shunt resistor at an ADC pin that turns a 4-20 mA loop's current (a Transmitter's Current) into a voltage: Pin = Current*R; with 150 Ohm 0.6 V at 4 mA, 3.0 V at 20 mA, a wire break's 0 mA 0 V. Held within 0 and VDD (the pin's clamp diodes)",
          par("Real", "R", "150.0", "Ohm", "The shunt's resistance: 20 mA times it at most VDD") + VDD_PAR
          + rin("Current", pin_l(0), "mA", "The loop's current in mA (a Transmitter's Current)", start="4") + PIN_OUT,
          "      Pin = noEvent(min(max(Current*R/1000, 0), VDD));\n",
          chip_ic(resistor(-30, 40, 30, 20), line([(-80, 0), (-50, 0), (-50, 30), (-30, 30)]), line([(30, 30), (50, 30), (50, 0), (80, 0)]),
                  live("{{-75, 10}, {75, -14}}", 'String(Current, format = ".2f") + " mA"'), volts("{{-75, -20}, {75, -44}}"))),
    block("LED", "LED with its series resistor R at an output pin, the pin a 3.3 V push-pull source with the source resistance ROut of its drive strength: its mean current = duty*(VDD - Vf)/(R + ROut), the duty its pin's mean voltage over VDD (a PWM dims it so); Brightness that current over NominalCurrent, in %. Without a resistor (R 0) only ROut holds the current: more than the pin should give (its drive strength, 4 mA by default, 12 mA at most)",
          par("LEDColour", "Colour", "LEDColour.Red", "", "Its colour: its symbol's, and its forward voltage's") + par("Real", "Vf", "if Colour == LEDColour.Blue or Colour == LEDColour.White then 3.0 elseif Colour == LEDColour.Red then 2.0 else 2.1", "V", "Forward voltage: by its colour (red 2.0, green and yellow 2.1, blue and white 3.0), or its datasheet's")
          + par("Real", "R", "330.0", "Ohm", "Series resistor") + par("Real", "ROut", "50.0", "Ohm", "Source resistance of the pin's driver (RP2350: some 50 Ohm at 4 mA's drive strength)")
          + par("Real", "NominalCurrent", "5.0", "mA", "Current at full brightness (100 %)") + VDD_PAR
          + PIN_IN + rout("Brightness", pin_r(0), "%", "Brightness: its mean current over NominalCurrent, in %")
          + '      Real Duty = noEvent(min(max(Pin/VDD, 0), 1)) "The pin\'s duty: its mean voltage over VDD";\n'
          + '      Real Current(unit = "mA") = Duty*noEvent(max(VDD - Vf, 0))/(R + ROut)*1000 "Its mean current";\n',
          '      assert(VDD > 0 and R + ROut > 0 and NominalCurrent > 0, "LED: VDD, R + ROut and NominalCurrent are to be above 0");\n      Brightness = 100*Current/NominalCurrent;\n',
          chip_ic(*[led_lens(c, full, dim) for c, full, dim in LED_COLOURS], poly([(-12, 18), (12, 10), (-12, 2), (-12, 18)], fill=C), line([(12, 18), (12, 2)], thick="0.5"),
                  line([(-80, 10), (-12, 10)]), line([(12, 10), (80, 10)]), live("{{-75, -26}, {75, -54}}", 'String(Brightness, format = ".0f") + " %"'))),
    block("Relay", "Relay module at an output pin (a relay with its driving transistor and flyback diode): its coil on while Pin is above Threshold (ActiveLow: below it, as the modules with a PNP or an inverting input); the contact closes PullInTime after the coil is on and opens ReleaseTime after it is off; a pulse shorter than PullInTime closes nothing. Closed the contact; P the load it switches, Load while closed (to a heater's Power)",
          par("Real", "Threshold", "1.65", "V", "The input's switching threshold") + par("Boolean", "ActiveLow", "false", "", "true: the coil on while the pin is low")
          + par("Real", "PullInTime", "0.01", "s", "From the coil on to the contact closed, above 0") + par("Real", "ReleaseTime", "0.005", "s", "From the coil off to the contact open, above 0")
          + par("Real", "Load", "2.0", "kW", "The load the contact switches, in kW")
          + PIN_IN + rout("Closed", pin_r(40), "", "The contact is closed", boolean=True) + rout("P", pin_r(-40), "kW", "The load it switches: Load while closed, else 0 (to a heater's Power)")
          + '      Boolean Coil = if ActiveLow then Pin < Threshold else Pin > Threshold "The coil is on";\n',
          "      pullIn.U = Coil;\n      release.U = Coil;\n      // (closed once pulled in; held while the coil is on or off for less than ReleaseTime)\n      Closed = pullIn.Y or pre(Closed) and release.Y;\n      P = if Closed then Load else 0;\n",
          chip_ic(rect("{{-60, 30}, {-20, -30}}", fill=state("Coil")), line([(-60, -30), (-20, 30)]),
                  line([(10, -20), (10, -10)]), line([(50, -20), (50, -10)]), vis(line([(10, -10), (50, -10)], thick="0.5"), "visible = DynamicSelect(false, Closed)"),
                  vis(line([(10, -10), (46, 14)], thick="0.5"), "visible = DynamicSelect(true, not Closed)"),
                  live("{{-10, 50}, {78, 26}}", 'String(P, format = ".2f") + " kW"')),
          protected='      Automation.Logic.OnDelay pullIn(T = PullInTime) "The contact\'s pull-in";\n      Automation.Logic.OffDelay release(T = ReleaseTime) "Its release";\n'),
    block("Servo", "Hobby servo (pulses of 1 to 2 ms, some 50 a second) at a pin: each pulse's width, PulseMin to PulseMax for 0 to Range degrees; Angle goes there at most Speed degrees a second (a micro servo: 60 degrees in 0.1 s). At an MCU block's output pin it takes the width of each pulse the chip sends, to the nanosecond whatever the model's Interval and the pulses' period (a PWM's, pulses a program makes itself); without pulses for 30 ms it stays where it is. Elsewhere the width is the pin's mean voltage over the last Period, its PWM's period (a moving mean: right as long as the PWM's period is Period). Position: Angle in % of Range (to a valve's or a flap's Position)",
          par("Real", "Period", "0.02", "s", "Period of its PWM (50 Hz: 20 ms)") + par("Real", "PulseMin", "0.001", "s", "Pulse width for 0 degrees") + par("Real", "PulseMax", "0.002", "s", "Pulse width for Range degrees")
          + par("Real", "Range", "180.0", "deg", "Its range of travel") + par("Real", "Speed", "600.0", "deg/s", "Its speed (60 degrees in 0.1 s: 600 deg/s)") + par("Real", "AngleStart", "0.0", "deg", "Its angle at the start") + VDD_PAR
          + PIN_IN + '      Interfaces.RealOutput Angle(unit = "deg", start = AngleStart) "Its angle in degrees" annotation(Placement(transformation(extent = %s)));\n' % pin_r(40) + rout("Position", pin_r(-40), "%", "Its angle in % of Range (to a valve's or a flap's Position)")
          + '      Real ChipPulse = -1 "Width of the last pulse its chip sent, in s, where it ended within 30 ms, else 0 (a run gives it where Pin is an MCU block\'s output pin); -1 elsewhere: the pin\'s mean";\n'
          + '      Real Pulse(unit = "s") "The pulse width: the chip\'s last, else from the pin\'s mean over the last Period";\n'
          + '      Real Target(unit = "deg") "The angle its pulses ask for";\n',
          SERVO_EQ,
          chip_ic(rect("{{-60, 20}, {20, -30}}", fill=STEEL), ell("{{-10, 10}, {10, -10}}"), line([(0, 0), (40, 40)], thick="0.8"),
                  live("{{-75, -34}, {75, -58}}", 'String(Angle, format = ".0f") + " °"')),
          protected='      Real integral(start = 0) "The pin\'s voltage, integrated (V.s)";\n      Modelica.Blocks.Nonlinear.FixedDelay past(delayTime = Period) "The integral a Period ago";\n'),
    block("Stepper", "Stepper motor with its driver (STEP/DIR, full steps): each rising edge at Step turns its field by a step, 360/StepsPerRev degrees, Dir high (above VDD/2) forwards, low backwards. Its rotor follows the field with its inertia J, pulled by HoldingTorque times the sine of the angle between them (StepsPerRev/4 rotor teeth, a hybrid stepper's 50 for 200 steps), damped by Damping; a load on its flange (an inertia, a friction) turns with it. Pulses too fast for the rotor's acceleration, or a load too heavy, and it falls behind by more than two steps: it loses steps, its Angle no longer the steps commanded. At an MCU block's output pin Step takes every edge the chip sends, to the nanosecond whatever the model's Interval, those of one model step all signed by Dir as it is at the step's end: a program that turns Dir about between steps does so an Interval before its next step (or the Interval is made shorter); elsewhere it counts the model's own edges of Step. Steps: the steps commanded; Angle: the rotor's, in degrees",
          par("Integer", "StepsPerRev", "200", "", "Full steps a turn (1.8 degrees: 200)") + par("Real", "HoldingTorque", "0.4", "N.m", "Its holding torque (a NEMA 17's: some 0.4 N.m)")
          + par("Real", "J", "5.7e-6", "kg.m2", "Its rotor's inertia (a NEMA 17's: 57 g.cm2)") + par("Real", "Damping", "2e-3", "N.m.s/rad", "Its damping, the magnetic and the bearings'") + VDD_PAR
          + rin("Step", pin_l(30), "V", "STEP: each rising edge one step (an MCU block's output pin, through its voltage)", start="0")
          + rin("Dir", pin_l(-30), "V", "DIR: high forwards, low backwards", start="0")
          + '      Modelica.Mechanics.Rotational.Interfaces.Flange_b flange "Its shaft, for a load" annotation(Placement(transformation(extent = {{90, -10}, {110, 10}})));\n'
          + rout("Angle", pin_r(40), "deg", "Its rotor's angle in degrees") + rout("Steps", pin_r(-40), "", "The steps commanded, forwards less backwards")
          + '      Real ChipRises = -1 "How many times its chip raised Step since power-on (a run gives it where Step is an MCU block\'s output pin); -1 elsewhere: Step\'s own edges counted";\n',
          STEPPER_EQ,
          chip_ic(line([(35, 0), (100, 0)], thick="1.5"), ell("{{-35, 35}, {35, -35}}", fill=STEEL), ell("{{-8, 8}, {8, -8}}"), line([(0, 0), (0, 30)], thick="0.8"),
                  live("{{-75, -40}, {75, -58}}", 'String(Steps, format = ".0f") + " steps"')),
          protected='      discrete Real counted(start = 0, fixed = true) "Step\'s own rising edges";\n      Real rises "The edges: the chip\'s count, else its own";\n      discrete Real taken(start = 0, fixed = true) "The edges taken as steps";\n      discrete Real target(start = 0, fixed = false) "The field\'s position, in steps";\n      Modelica.Units.SI.Angle phi(start = 0, fixed = true) "Its rotor\'s angle";\n      Modelica.Units.SI.AngularVelocity w(start = 0, fixed = true) "Its rotor\'s speed";\n'),
    block("UltrasonicSensor", "Ultrasonic distance sensor at two pins (an HC-SR04: a pulse of some 10 us at Trig, then Echo high as long as the sound takes to the object and back, 58 us a cm): EchoDelay after a pulse at Trig, Echo goes high for 2*Distance/SoundSpeed; beyond MinRange to MaxRange, for 38 ms, as the module's timeout. Distance: the object's, in m, from the model. At an MCU block's output pin Trig takes every pulse the chip sends; Echo, at an input pin, the chip sees as the model has it at each step: the Interval is its resolution (10 us: 1.7 mm). The real module runs on 5 V: its Echo through a divider to 3.3 V, here VDD",
          par("Real", "SoundSpeed", "343", "m/s", "The speed of sound (air at 20 degC)") + par("Real", "EchoDelay", "0.00045", "s", "From the pulse at Trig to Echo's rise: the module's burst of eight 40 kHz cycles")
          + par("Real", "MinRange", "0.02", "m", "Nearer, no echo (38 ms)") + par("Real", "MaxRange", "4", "m", "Farther, no echo (38 ms)") + VDD_PAR
          + rin("Trig", pin_l(30), "V", "Its trigger: a pulse starts a measurement (an MCU block's output pin, through its voltage)", start="0")
          + rin("Distance", pin_l(-30), "m", "The object's distance in m", start="1")
          + rout("Echo", pin_r(0), "V", "Its echo: high as long as the sound takes there and back (to an MCU block's input pin)")
          + '      Real ChipRises = -1 "How many times its chip raised Trig since power-on (a run gives it where Trig is an MCU block\'s output pin); -1 elsewhere: Trig\'s own pulses counted";\n',
          ULTRASONIC_EQ,
          chip_ic(rect("{{-60, 30}, {-10, -20}}", fill=STEEL), ell("{{-55, 22}, {-17, -12}}"), rect("{{10, 30}, {60, -20}}", fill=STEEL), ell("{{15, 22}, {53, -12}}"),
                  live("{{-75, -34}, {75, -58}}", 'String(Distance*100, format = ".1f") + " cm"')),
          protected='      discrete Real counted(start = 0, fixed = true) "Trig\'s own pulses, at their ends";\n      Real pulses "Its pulses: the chip\'s count, else its own";\n      discrete Real taken(start = 0, fixed = true) "The pulses answered";\n      discrete Real start(start = -1, fixed = true) "When its echo rises";\n      discrete Real width(start = 0, fixed = true) "How long its echo is high";\n'),
    block("BMP280", "Barometric pressure and temperature sensor on I2C (a BMP280, as on the common breakout boards): its program reads it over the chip's I2C as the real one, with a driver for it (chip id 0x58, its calibration words, forced and normal mode), the absolute pressure and the temperature at its measuring point, the temperature through a lag of T1. SDA and SCL at an MCU block's output pins of one I2C (I2C0: SDA at GP0, 4, 8, ..., SCL at GP1, 5, 9, ...; I2C1: SDA at GP2, 6, 10, ..., SCL at GP3, 7, 11, ...): the chip's I2C carries the readings, not the pins' voltages. Its calibration is the datasheet's example; oversampling and filter are taken, not modelled",
          par("Integer", "Address", "118", "", "Its I2C address: 118 (0x76, its SDO at ground) or 119 (0x77, at VDD)") + LAG + M_SENSE
          + rin("SDA", pin_l(20), "V", "Its I2C data line: at an MCU block's output pin, an I2C's SDA", start="0")
          + rin("SCL", pin_l(-20), "V", "Its I2C clock: at an MCU block's output pin, the same I2C's SCL", start="0")
          + '      Real T(unit = "degC", start = TemperatureStart) "Its temperature, lagged";\n      Real P(unit = "Pa") "The absolute pressure it measures";\n',
          '''      assert(T1 > 0, "BMP280: T1 is to be above 0");
      T1*der(T) = Measure.T - T;
      P = Measure.p*1e5;
''',
          chip_ic(text("{{-70, 50}, {70, 22}}", "BMP280"), live("{{-75, 12}, {75, -8}}", 'String(T, format = ".1f") + " °C"'), live("{{-75, -14}, {75, -34}}", 'String(P/100, format = ".1f") + " hPa"'))),
    block("MAX31865", "RTD converter on SPI (a MAX31865, as on the breakout boards for a PT100 or a PT1000): its RTD at its measuring point, through a lag of T1, R after IEC 60751 as the PT1000's, in a ratio to its reference resistor RRef; its program reads the ratio over the chip's SPI as from the real one, 15 bits, R/RRef*32768, with a driver for it (a 1-shot conversion with the bias on, or its auto mode). SCK, SDI and CS at an MCU block's output pins: SCK at an SPI's SCK (SPI0: GP2, 6, 18, 22; SPI1: GP10, 14, 26), SDI at its TX (one above), CS at any. The chip's SPI carries the reading, not the pins' voltages: its SDO, at the SPI's RX on the board (two below SCK), needs no wire here. Its fault detection is not modelled",
          par("Real", "R0", "1000.0", "Ohm", "Its RTD's resistance at 0 degC: 1000 (PT1000), 100 (PT100)") + par("Real", "RRef", "4300.0", "Ohm", "Its reference resistor: 4300 on the PT1000 boards, 430 on the PT100 ones") + LAG + M_SENSE
          + rin("SCK", pin_l(40), "V", "Its SPI clock: at an MCU block's output pin, an SPI's SCK", start="0")
          + rin("SDI", pin_l(0), "V", "Its data in: at an MCU block's output pin, the SPI's TX", start="0")
          + rin("CS", pin_l(-40), "V", "Its chip select, low while the chip talks to it: at an MCU block's output pin", start="3.3")
          + SENSOR_VARS + '      Real Ratio "R/RRef: what it converts";\n',
          '''      assert(T1 > 0 and RRef > 0, "MAX31865: T1 and RRef are to be above 0");
      T1*der(T) = Measure.T - T;
      R = R0*(1 + 3.9083e-3*T - 5.775e-7*T^2 + noEvent(if T < 0 then -4.183e-12*(T - 100)*T^3 else 0));
      Ratio = R/RRef;
''',
          chip_ic(text("{{-70, 50}, {70, 22}}", "MAX31865"), resistor(-30, 2, 30, -10), line([(-50, -4), (-30, -4)]), line([(30, -4), (50, -4)]),
                  live("{{-75, -20}, {75, -40}}", 'String(T, format = ".1f") + " °C"'))),
    block("MPU6050", "Accelerometer and gyroscope on I2C (an MPU6050, as on the GY-521 boards), mounted at frame_a on a body of a MultiBody model: it measures the acceleration less gravity (at rest 1 g upwards) and the angular velocity, both in frame_a's axes, its x, y and z, and its chip's temperature. Its program reads them over the chip's I2C as from the real one, with a driver for it: WHO_AM_I 0x68, asleep after its reset until PWR_MGMT_1 wakes it, +-2 to +-16 g and +-250 to +-2000 deg/s as its ACCEL_CONFIG and GYRO_CONFIG say. SDA and SCL at an MCU block's output pins of one I2C, as a BMP280's. Its filter, sample rate, FIFO and interrupts are not modelled; it has no mass",
          par("Integer", "Address", "104", "", "Its I2C address: 104 (0x68, its AD0 at ground) or 105 (0x69, at VDD)") + par("Real", "Temperature", "25", "degC", "Its chip's temperature")
          + rin("SDA", pin_l(20), "V", "Its I2C data line: at an MCU block's output pin, an I2C's SDA", start="0")
          + rin("SCL", pin_l(-20), "V", "Its I2C clock: at an MCU block's output pin, the same I2C's SCL", start="0")
          + frame("frame_a", 0, "Where it is mounted: its axes the sensor's x, y and z")
          + '      outer Modelica.Mechanics.MultiBody.World world;\n'
          + '      Real A[3](each unit = "m/s2") "Its acceleration less gravity, in its axes: what it measures";\n'
          + '      Real W[3](each unit = "rad/s") "Its angular velocity, in its axes";\n',
          '''      frame_a.f = zeros(3);
      frame_a.t = zeros(3);
      v = der(frame_a.r_0);
      A = Modelica.Mechanics.MultiBody.Frames.resolve2(frame_a.R, der(v) - world.gravityAcceleration(frame_a.r_0));
      W = Modelica.Mechanics.MultiBody.Frames.angularVelocity2(frame_a.R);
''',
          chip_ic(text("{{-70, 50}, {70, 22}}", "MPU6050"), line([(-30, -30), (30, -30)]), line([(-30, -30), (-30, 15)]), line([(-30, -30), (-5, -10)])),
          protected='      Real v[3](each unit = "m/s") "Its velocity, in the world\'s axes";\n'),
    block("SSD1306", "OLED display on I2C (an SSD1306 of 128 x 64 pixels, as on the 0.96-inch modules): its program draws on it as on the real one, with a driver for it (MicroPython's ssd1306 with framebuf: text, lines, show()), and what it shows is on its symbol while a run goes, at the cursor in a playback. SDA and SCL at an MCU block's output pins of one I2C, as a BMP280's. Its addressing modes, segment remap, COM scan, inverse, all-on and on/off are taken; its contrast and scrolling are not modelled",
          par("Integer", "Address", "60", "", "Its I2C address: 60 (0x3C) or 61 (0x3D)")
          + rin("SDA", pin_l(20), "V", "Its I2C data line: at an MCU block's output pin, an I2C's SDA", start="0")
          + rin("SCL", pin_l(-20), "V", "Its I2C clock: at an MCU block's output pin, the same I2C's SCL", start="0"),
          "",
          chip_ic(rect("{{-72, 37}, {72, -37}}", fill="{5, 7, 10}", line="{5, 7, 10}"), text("{{-70, -42}, {70, -56}}", "SSD1306"))),
    block("LCD1602", "Character LCD on I2C (16 x 2 characters, an HD44780 behind a PCF8574, as the modules with an I2C backpack): its program writes to it as to the real one, with a driver for it (4-bit mode through the PCF8574's P4-P7, RS at P0, E at P2, the backlight at P3), and what it shows is on its symbol while a run goes, at the cursor in a playback: its two lines, its own characters (CGRAM), its backlight. SDA and SCL at an MCU block's output pins of one I2C, as a BMP280's. Its cursor, blinking and the PCF8574's reads are not modelled",
          par("Integer", "Address", "39", "", "Its I2C address: 39 (0x27, a PCF8574's with A0-A2 high), 63 (0x3F, a PCF8574A's)")
          + rin("SDA", pin_l(20), "V", "Its I2C data line: at an MCU block's output pin, an I2C's SDA", start="0")
          + rin("SCL", pin_l(-20), "V", "Its I2C clock: at an MCU block's output pin, the same I2C's SCL", start="0"),
          "",
          chip_ic(rect("{{-79, 19}, {79, -19}}", fill="{86, 101, 44}", line="{40, 50, 30}"), text("{{-70, 50}, {70, 30}}", "LCD1602"))),
    block("SevenSegment", "A seven-segment digit with its decimal point at output pins, a segment at each (a to g, dp), each through its resistor: lit as bright as its pin's duty (its mean voltage over VDD: a multiplexed digit lit a quarter of the time shows a quarter as bright), common cathode (a pin high lights its segment) or common anode (CommonAnode: a pin low lights it). Its symbol shows it while a run goes. Digit: the digit its lit segments make (0 to 9; -1 for none)",
          par("Boolean", "CommonAnode", "false", "", "Common anode: a segment lit while its pin is low; false: common cathode, lit while high") + VDD_PAR
          + "".join(rin(s, "{{-120, %d}, {-100, %d}}" % (y - 10, y + 10), "V", "Segment %s's pin: at an MCU block's output pin" % s, start="0") for s, y in zip(["a", "b", "c", "d", "e", "f", "g", "dp"], range(70, -71, -20)))
          + '      Real Lit[8] "Each segment\'s brightness, 0 to 1: a, b, c, d, e, f, g, dp";\n      Real Digit "The digit its lit segments make (each above half its brightness): 0 to 9, -1 for none";\n',
          '      Lit = {' + ', '.join('noEvent(min(max(if CommonAnode then 1 - %s/VDD else %s/VDD, 0), 1))' % (u, u) for u in ["a", "b", "c", "d", "e", "f", "g", "dp"]) + '};\n'
          + '''      P = sum(if noEvent(Lit[i] > 0.5) then 2^(i - 1) else 0 for i in 1:7);
      Digit = sum(if noEvent(abs(P - codes[k]) < 0.5) then k else 0 for k in 1:10) - 1;
''',
          icon(rect("{{-80, 90}, {80, -90}}", fill="{28, 28, 30}", line="{28, 28, 30}"),
               *[poly(p, fill="DynamicSelect({70, 30, 30}, {70 + 185*Lit[%d], 30 + 20*Lit[%d], 30 + 20*Lit[%d]})" % (k, k, k), line="{28, 28, 30}") for k, p in
                 [(1, [(-28, 72), (28, 72), (34, 66), (28, 60), (-28, 60), (-34, 66)]),
                  (2, [(40, 60), (46, 54), (46, 6), (40, 0), (34, 6), (34, 54)]),
                  (3, [(40, 0), (46, -6), (46, -54), (40, -60), (34, -54), (34, -6)]),
                  (4, [(-28, -60), (28, -60), (34, -66), (28, -72), (-28, -72), (-34, -66)]),
                  (5, [(-40, 0), (-34, -6), (-34, -54), (-40, -60), (-46, -54), (-46, -6)]),
                  (6, [(-40, 60), (-34, 54), (-34, 6), (-40, 0), (-46, 6), (-46, 54)]),
                  (7, [(-28, 6), (28, 6), (34, 0), (28, -6), (-28, -6), (-34, 0)])]],
               ell("{{52, -60}, {64, -72}}", fill="DynamicSelect({70, 30, 30}, {70 + 185*Lit[8], 30 + 20*Lit[8], 30 + 20*Lit[8]})", line="{28, 28, 30}"),
               name("{{-150, 135}, {150, 95}}")),
          protected='      parameter Real codes[10] = {63, 6, 91, 79, 102, 109, 125, 7, 127, 111} "The digits 0 to 9 as their segments a to g, a the lowest bit";\n      Real P "Its lit segments a to g as bits, a the lowest";\n'),
    block("DS18B20", "Temperature sensor on 1-Wire (a DS18B20, the usual one at the Pico, also as a cable probe): its program reads it as the real one, with MicroPython's onewire and ds18x20 (scan, convert_temp, read_temp): its ROM 0x28 with its Serial and CRC, found by SEARCH ROM; its temperature taken at a conversion's end (750 ms at 12 bits), 85 degC before the first, as the real one's. Its DQ at an MCU block's output pin, any; several on one pin, each of its own Serial. The temperature at its measuring point through a lag of T1",
          par("Integer", "Serial", "1", "", "Its serial number, part of its ROM: different for each sensor on one pin") + LAG + M_SENSE
          + rin("DQ", pin_l(0), "V", "Its 1-Wire data line: at an MCU block's output pin", start="3.3")
          + '      Real T(unit = "degC", start = TemperatureStart) "Its temperature, lagged";\n',
          '''      assert(T1 > 0, "DS18B20: T1 is to be above 0");
      T1*der(T) = Measure.T - T;
''',
          chip_ic(text("{{-70, 50}, {70, 22}}", "DS18B20"), live("{{-75, 0}, {75, -20}}", 'String(T, format = ".1f") + " °C"'))),
    block("DHT22", "Temperature and humidity sensor on its own one-wire protocol (a DHT22, AM2302): its program reads it as the real one, with MicroPython's dht (DHT22(pin).measure()): its answer to the start pulse, 40 bits of humidity and temperature in tenths and their checksum, timed as the real one's. Its Data at an MCU block's output pin, any. The temperature at its measuring point through a lag of T1; the relative humidity from RH",
          LAG + M_SENSE
          + rin("Data", pin_l(20), "V", "Its data line: at an MCU block's output pin", start="3.3")
          + rin("RH", pin_l(-20), "%", "The relative humidity in % where it is", start="50")
          + '      Real T(unit = "degC", start = TemperatureStart) "Its temperature, lagged";\n',
          '''      assert(T1 > 0, "DHT22: T1 is to be above 0");
      T1*der(T) = Measure.T - T;
''',
          chip_ic(text("{{-70, 50}, {70, 22}}", "DHT22"), live("{{-75, 8}, {75, -12}}", 'String(T, format = ".1f") + " °C"'), live("{{-75, -16}, {75, -36}}", 'String(RH, format = ".0f") + " %"'))),
    block("WS2812", "Addressable RGB LEDs (WS2812, NeoPixel), Count on a strip: its program sets them as the real ones, through MicroPython's neopixel or a PIO program; each high at DIN a bit, longer than 550 ns a 1, 24 a LED (green, red, blue), a low of 50 us latches them. What they show is on its symbol while a run goes, at the cursor in a playback. Its DIN at an MCU block's output pin, any",
          par("Integer", "Count", "8", "", "Its LEDs, 1 to 64")
          + rin("DIN", pin_l(0), "V", "Its data in: at an MCU block's output pin", start="0"),
          "",
          chip_ic(rect("{{-77, 12}, {77, -12}}", fill="{28, 28, 30}", line="{28, 28, 30}"), text("{{-70, 50}, {70, 22}}", "WS2812"))),
    block("PWMDriver", "MOSFET power stage at a PWM pin (a logic-level MOSFET switching a load from its own supply, a flyback diode across a motor): the load gets the pin's duty, its mean voltage over VDD. P = duty*Load in kW, a heater's mean power (to a heater's Power); Speed, a DC motor's or a pump's in %, follows duty*100 through a lag of TMotor (to a pump's Speed)",
          par("Real", "Load", "0.05", "kW", "Power of the load at full duty, in kW") + par("Real", "TMotor", "0.5", "s", "Time constant of a motor's speed, above 0") + VDD_PAR
          + PIN_IN + rout("P", pin_r(40), "kW", "Mean power of the load in kW (a heater's)") + rout("Speed", pin_r(-40), "%", "Speed of a motor or pump in % (to a pump's Speed)")
          + '      Real Duty = noEvent(min(max(Pin/VDD, 0), 1)) "The pin\'s duty: its mean voltage over VDD";\n',
          '      assert(TMotor > 0 and VDD > 0, "PWMDriver: TMotor and VDD are to be above 0");\n      P = Duty*Load;\n      TMotor*der(Speed) = 100*Duty - Speed;\n',
          chip_ic(line([(-80, 0), (-40, 0)]), line([(-40, -25), (-40, 25)], thick="0.5"), line([(-30, -25), (-30, 25)], thick="0.5"), line([(-30, 18), (20, 18), (20, 50)]), line([(-30, -18), (20, -18), (20, -50)]),
                  live("{{0, 12}, {78, -10}}", 'String(100*Duty, format = ".0f") + " %"'))),
])

previews += [
    preview("PT1000", "A PT1000 at a room warmed from 0 to 100 degC: its voltage rises from 1.65 V by some 2.6 mV/K, nearly linear", [
        'Thermal.Room r(C = 100, UA = 1000, TemperatureStart = 0, Q = 100, QGains = 0, TOutside = 0)', 'Electronics.PT1000 s(T1 = 0.5, TemperatureStart = 0)'],
        ['connect(r.M, s.Measure)'], 400, 1, "Voltage over temperature", "Temperature in °C", "Pin in V", ["PT1000: s.T, s.Pin"]),
    preview("NTC", "A 10 kOhm NTC (B 3950) at a room warmed from 0 to 100 degC: its voltage falls from 2.5 V, VDD/2 at 25 degC, steeply nonlinear", [
        'Thermal.Room r(C = 100, UA = 1000, TemperatureStart = 0, Q = 100, QGains = 0, TOutside = 0)', 'Electronics.NTC s(T1 = 0.5, TemperatureStart = 0)'],
        ['connect(r.M, s.Measure)'], 400, 1, "Voltage over temperature", "Temperature in °C", "Pin in V", ["NTC: s.T, s.Pin"]),
    preview("Potentiometer", "The knob turned from 0 to 100 % in 10 s: the wiper's voltage from 0 to VDD", [
        'Electronics.Potentiometer p(Position = 10*time)'], [], 10, 0.05, "Wiper voltage", "Time in s", "Pin in V", ["Pin: time, p.Pin"]),
    preview("PushButton", "Pressed from 1 to 3 s: with a pull-up the pin goes low, with a pull-down high", [
        'Electronics.PushButton up(Pressed = time > 1 and time < 3)', 'Electronics.PushButton down(Pressed = time > 1 and time < 3, PullUp = false)'],
        [], 4, 0.01, "Pin while pressed", "Time in s", "Pin in V", ["pull-up: time, up.Pin", "pull-down: time, down.Pin"]),
    preview("PressureSensor", "A tank of 1 m filling with 1 kg/s: at its bottom 0 to 0.088 bar in 90 s (0.9 m), the pin from 0.33 V to 2.66 V", [
        'Modelica.Fluid.Sources.MassFlowSource_T src(redeclare package Medium = %s, m_flow = 1, T = 293.15, nPorts = 1)' % W,
        'Process.Vessels.StorageTank t(Volume = 0.1, ShellLength = 1, LevelStart = 0, TemperatureStart = 20, PortHeights = {0})', 'Electronics.PressureSensor s'],
        ['connect(src.ports[1], t.N[1])', 'connect(t.M[1], s.Measure)'], 90, 0.5, "Voltage over the level", "Gauge pressure in bar", "Pin in V", ["pressure: s.Gauge, s.Pin"]),
    preview("CurrentShunt", "A transmitter's 4 to 20 mA across 150 Ohm: 0.6 to 3.0 V at the pin", [
        'Automation.Instrumentation.Transmitter t(U = 10*time, RangeLow = 0, RangeHigh = 100)', 'Electronics.CurrentShunt s'],
        ['connect(t.Current, s.Current)'], 10, 0.05, "Voltage over the current", "Current in mA", "Pin in V", ["shunt: s.Current, s.Pin"]),
    preview("LED", "A red LED with 330 Ohm, its pin's duty from 0 to 100 %: its mean current rises with the duty, linearly (a PWM's), to 3.4 mA", [
        'Electronics.LED l(Pin = 0.33*time)'], [], 10, 0.05, "Current over the duty", "Duty in %", "Current in mA", ["LED: 100*l.Duty, l.Current"]),
    preview("Relay", "The coil on from 1 to 3 s with a gap of 3 ms at 2 s, and for 5 ms at 4 s: the contact closes 10 ms late and opens 5 ms late; the gap, shorter than its release, leaves it closed; the short pulse closes nothing", [
        'Electronics.Relay r(Pin = if time > 1 and time < 2 or time > 2.003 and time < 3 or time > 4 and time < 4.005 then 3.3 else 0)'],
        [], 5, 0.001, "Contact", "Time in s", "Pin in V, P in kW", ["Pin: time, r.Pin", "P: time, r.P"]),
    preview("Servo", "Its PWM's pulses (as the pin's mean over the period) of 1 ms, 2 ms from 0.5 s, 1.5 ms from 1 s, none from 1.5 s: 0, 180 and 90 degrees, each reached at 600 deg/s; without pulses it stays, a few degrees on", [
        'Electronics.Servo s(Pin = 3.3*(if time < 0.5 then 0.001 elseif time < 1 then 0.002 elseif time < 1.5 then 0.0015 else 0)/0.02)'],
        [], 2, 0.001, "Angle", "Time in s", "Angle in degrees", ["Angle: time, s.Angle"]),
    preview("PWMDriver", "Duty 50 % from 1 s, 100 % from 3 s, a 50 W load: its power at once, a motor's speed through its lag of 0.5 s", [
        'Electronics.PWMDriver d(Pin = if time < 1 then 0 elseif time < 3 then 1.65 else 3.3)'],
        [], 5, 0.01, "Power and speed", "Time in s", "P in W, Speed in %", ["P: time, 1000*d.P", "Speed: time, d.Speed"]),
]

parts["Previews"] = ('"The component library\'s short experiments, one per part (Previews.<its class>): not parts to place"', previews)


# ---- connectors reached by their icon ----------------------------------------------------------
# A connector placed outside its part's graphic (a signal port at the edge of the icon's square, its
# graphic a circle inside it) gets a lead: a line in the connector's color from its inner edge straight
# in, to where it first meets the graphic. Graphics turned, moved or dynamic in their extent are not
# looked at; a connector whose way in meets nothing is left as it is, and said.
LEAD_COLORS = [("Boolean", "{124, 58, 237}"), ("Integer", "{14, 116, 144}"), ("Measure", BLUE), ("Real", BLUE), ("FluidPort", C)]
NUM = r"-?\d+(?:\.\d+)?"
def _nums(t): return [float(v) for v in re.findall(NUM, t)]
def _graphics(cls):
    """The class's own Icon graphics: (start, end) of the list's text, and its items."""
    at = [m.end() for m in re.finditer(r"annotation\(Icon\(graphics = \{", cls)]
    if len(at) != 1:
        return None
    k, depth, q, items, start = at[0], 1, False, [], at[0]
    while depth:
        ch = cls[k]
        if ch == '"': q = not q
        elif not q and ch in "({": depth += 1
        elif not q and ch in ")}": depth -= 1
        if not q and ((ch == "," and depth == 1) or depth == 0):
            items.append(cls[start:k].strip()); start = k + 1
        k += 1
    return at[0], k - 1, [g for g in items if g]
def _segments(g):
    """A graphic's outline as segments, in icon coordinates (none: one not looked at)."""
    kind = g.split("(")[0]
    if "origin" in g or "rotation" in g: return []
    if kind in ("Rectangle", "Ellipse"):
        m = re.search(r"extent = \{\{(%s), (%s)\}, \{(%s), (%s)\}\}" % (NUM, NUM, NUM, NUM), g)
        if not m: return []
        x1, y1, x2, y2 = map(float, m.groups())
        if kind == "Rectangle": ps = [(x1, y1), (x2, y1), (x2, y2), (x1, y2), (x1, y1)]
        else:
            cx, cy, rx, ry = (x1 + x2) / 2, (y1 + y2) / 2, abs(x2 - x1) / 2, abs(y2 - y1) / 2
            ps = [(cx + rx * math.cos(2 * math.pi * k / 48), cy + ry * math.sin(2 * math.pi * k / 48)) for k in range(49)]
    elif kind in ("Line", "Polygon"):
        m = re.search(r"points = (?:DynamicSelect\()?(\{\{.*?\}\})", g)
        if not m: return []
        v = _nums(m.group(1)); ps = list(zip(v[0::2], v[1::2]))
        if kind == "Polygon" and ps: ps.append(ps[0])
    else: return []
    return list(zip(ps, ps[1:]))
def _hit(e, d, segs):
    """How far from `e` along `d` the first segment is met (None: none)."""
    best = None
    for (ax, ay), (bx, by) in segs:
        sx, sy = bx - ax, by - ay
        den = d[0] * sy - d[1] * sx
        if abs(den) < 1e-9: continue
        t = ((ax - e[0]) * sy - (ay - e[1]) * sx) / den
        u = ((ax - e[0]) * d[1] - (ay - e[1]) * d[0]) / den
        if t > -1e-6 and -1e-6 <= u <= 1 + 1e-6 and (best is None or t < best): best = t
    return best
LOOSE = []
def _connectors(cls):
    """The class's connectors: kind, name, centre, half width and height, rotation (radians)."""
    for m in re.finditer(r"^\s*((?:Modelica\.Fluid\.)?Interfaces\.(\w+))\s+(\w+)\b[^\n]*?annotation\(Placement\(transformation\(([^\n]*?)\)\)", cls, re.M):
        kind, inst, tr = m.group(2), m.group(3), m.group(4)
        ext = re.search(r"extent = \{\{(%s), (%s)\}, \{(%s), (%s)\}\}" % (NUM, NUM, NUM, NUM), tr)
        if not ext: continue
        x1, y1, x2, y2 = map(float, ext.groups())
        o = re.search(r"origin = \{(%s), (%s)\}" % (NUM, NUM), tr)
        ox, oy = map(float, o.groups()) if o else (0.0, 0.0)
        r = re.search(r"rotation = (%s)" % NUM, tr)
        ang = math.radians(float(r.group(1))) if r else 0.0
        mx, my = (x1 + x2) / 2, (y1 + y2) / 2
        cx, cy = ox + mx * math.cos(ang) - my * math.sin(ang), oy + mx * math.sin(ang) + my * math.cos(ang)
        hx, hy = abs(x2 - x1) / 2, abs(y2 - y1) / 2
        if round(abs(math.sin(ang))): hx, hy = hy, hx
        yield kind, inst, cx, cy, hx, hy, ang, abs(x2 - x1)
def leads(cls):
    found = _graphics(cls)
    if not found: return cls
    a, b, gs = found
    segs = [s for g in gs for s in _segments(g)]
    if not segs: return cls
    name = re.match(r"\s*\w+ (\w+)", cls).group(1)
    add = []
    for kind, inst, cx, cy, hx, hy, ang, w in _connectors(cls):
        if cx >= 99.5: e, d = (cx - hx, cy), (-1, 0)
        elif cx <= -99.5: e, d = (cx + hx, cy), (1, 0)
        elif cy >= 99.5: e, d = (cx, cy - hy), (0, -1)
        elif cy <= -99.5: e, d = (cx, cy + hy), (0, 1)
        # (one inside the square, on its graphic's line or beside it: in from its back, an output, or its tip,
        # an input, as it is turned)
        elif kind.endswith(("Input", "Output")):
            ux, uy = round(math.cos(ang)), round(math.sin(ang))
            d = (ux, uy) if kind.endswith("Input") else (-ux, -uy)
            e = (cx + d[0] * w / 2, cy + d[1] * w / 2)
        else: continue
        t = _hit(e, d, segs)
        if t is None:
            LOOSE.append("%s.%s" % (name, inst)); continue
        if t <= 1: continue
        color = next(c for k, c in LEAD_COLORS + [("", C)] if k in kind)
        add.append(line([e, (e[0] + t * d[0], e[1] + t * d[1])], color=color))
    if not add: return cls
    # (drawn first: the graphic over their ends)
    return cls[:a] + ", ".join(add) + ", " + cls[a:]

# ---- the name, on one side for all ------------------------------------------------------------
# %name above the icon, clear of all of it; below where connectors sit on top and none below (a valve's
# drive, as the MSL's valves); above the connectors on top where they sit on both. Graphics shown
# only as a part's parameters say are not counted.
NAME_H = 30
def _box(g):
    """A graphic's extent in icon coordinates (None: none looked at)."""
    if "visible = DynamicSelect(false" in g: return None
    if g.startswith("Text("):
        m = re.search(r"extent = \{\{(%s), (%s)\}, \{(%s), (%s)\}\}" % (NUM, NUM, NUM, NUM), g)
        if not m or "origin" in g: return None
        x1, y1, x2, y2 = map(float, m.groups())
    else:
        ps = [q for sg in _segments(g) for q in sg]
        if not ps: return None
        xs, ys = [q[0] for q in ps], [q[1] for q in ps]
        x1, y1, x2, y2 = min(xs), min(ys), max(xs), max(ys)
    return min(x1, x2), min(y1, y2), max(x1, x2), max(y1, y2)
def place_name(cls):
    found = _graphics(cls)
    if not found: return cls
    a, b, gs = found
    named = [g for g in gs if g.startswith("Text(") and 'textString = "%name"' in g]
    if len(named) != 1: return cls
    boxes = [bx for g in gs if g not in named for bx in [_box(g)] if bx]
    top = bottom = 0
    for kind, inst, cx, cy, hx, hy, ang, w in _connectors(cls):
        boxes.append((cx - hx, cy - hy, cx + hx, cy + hy))
        if abs(cy) > abs(cx):
            if cy > 0: top += 1
            else: bottom += 1
    if not boxes: return cls
    if top and not bottom:
        y = min(bx[1] for bx in boxes) - 4
        ext = "{{-150, %s}, {150, %s}}" % (fmt(y), fmt(y - NAME_H))
    else:
        y = max(bx[3] for bx in boxes) + 4
        ext = "{{-150, %s}, {150, %s}}" % (fmt(y + NAME_H), fmt(y))
    g = named[0]
    new = re.sub(r"extent = \{\{[^}]*\}, \{[^}]*\}\}", "extent = " + ext, g, count=1)
    return cls[:a] + cls[a:b].replace(g, new, 1) + cls[b:]

def package(pkg, desc, classes):
    # (a sequence's blocks: their names clear of a step's box and a transition's bar, turned too)
    if pkg not in ("Interfaces", "Previews", "Internal", "Media", "Sequence"):
        # (a package within, Handling's Fab21: its classes the bases' icons, as they are)
        classes = [c if c.startswith("    package ") else place_name(leads(c)) for c in classes]
    return "\n  package %s %s\n" % (pkg, desc) + "\n".join(("    " + c) if c.startswith("type ") else c for c in classes) + "  end %s;\n" % pkg
def deeper(s): return "".join("  " + l if l.strip() else l for l in s.splitlines(True))
out = HEAD
grouped = set()
for pkg, (desc, classes) in parts.items():
    group = next((g for g, (_, members) in GROUPS.items() if pkg in members), None)
    if group is None:
        out += package(pkg, desc, classes)
    elif group not in grouped:
        grouped.add(group)
        out += "\n  package %s %s\n" % (group, GROUPS[group][0]) + "\n".join(deeper(package(m, *parts[m])).lstrip("\n") for m in GROUPS[group][1]) + "  end %s;\n" % group
# (its version is fabelica's: what a diagram's `uses` annotation names, and the libraries' list shows)
VERSION = __import__("json").load(open(__import__("os").path.join(__import__("os").path.dirname(__import__("os").path.abspath(__file__)), "..", "src-tauri", "tauri.conf.json")))["version"]
out += '  annotation(version = "%s", uses(Modelica(version = "4.1.0")));\nend Fabelica;\n' % VERSION
# (an array's unit for each of its elements, as Modelica asks: `PortHeights[N](each unit = "m")`)
out = re.sub(r'(\[[^\]\n]*\])\(unit = "', r'\1(each unit = "', out)
# ---- the state as a word (#24): ISA-101 shows a state in greys, easily misread; the word says it.
# Each class: the word's expression of its variables, and where on its icon it stands. While it runs,
# as its parameter ShowState says (default on); nothing in the design. FABELICA_WORDS_PREVIEW=1 writes
# the first word in the design too, to look at where the words stand.
OPEN_CLOSED = '(if Position > 1 then "Open" else "Closed")'
RUN_STOP = '(if abs(Speed) > 1 then "Run" else "Stop")'
WORDS = {
    "Valve": (OPEN_CLOSED, "{{30, 72}, {110, 44}}"), "ControlValve": (OPEN_CLOSED, "{{30, 72}, {110, 44}}"),
    "AngleValve": (OPEN_CLOSED, "{{30, -62}, {120, -90}}"), "SafetyValve": (OPEN_CLOSED, "{{30, -62}, {120, -90}}"),
    "CheckValve": ('(if IsOpen then "Open" else "Closed")', "{{30, 72}, {110, 44}}"),
    "PressureReducer": ('(if Opening > 1 then "Open" else "Closed")', "{{-110, 72}, {-30, 44}}"),
    "Pump": (RUN_STOP, "{{-130, 112}, {-30, 84}}"), "DisplacementPump": (RUN_STOP, "{{-130, 112}, {-30, 84}}"),
    "Compressor": (RUN_STOP, "{{-150, -82}, {-15, -112}}"), "Agitator": (RUN_STOP, "{{25, 85}, {120, 55}}"),
    "Turbine": ('(if P > 0.1 then "Run" else "Stop")', "{{45, -85}, {150, -113}}"),
    "Shaft": ('(if Speed > 1 then "Run" else "Stop")', "{{-150, -40}, {-30, -70}}"),
    "HeatingJacket": ('(if Q > 0.1 then "Heat" elseif Q < -0.1 then "Cool" else "Off")', "{{-60, 95}, {60, 65}}"),
    "ElectricJacket": ('(if Q > 0.1 then "On" else "Off")', "{{-60, 95}, {60, 65}}"),
    "ElectricHeater": ('(if Power > 0.001 then "On" elseif Power < -0.001 then "Cool" else "Off")', "{{20, 85}, {110, 57}}"),
    "Radiator": ('(if Q > 0.01 then "On" else "Off")', "{{-100, 85}, {100, 55}}"),
    "Burner": ('(if burning then "On" else "Off")', "{{40, 5}, {100, -25}}"),
    "CombustionChamber": ('(if Q > 0.1 then "On" else "Off")', "{{10, -85}, {100, -113}}"),
    "CombinedHeatPower": ('(if Running then "Run" else "Stop")', "{{95, -62}, {165, -90}}"),
    "WoodStove": ('(if Firepower > 0.5 then "On" else "Off")', "{{-50, -86}, {50, -112}}"),
    "HeatPump": ('(if Running then "Run" else "Stop")', "{{-50, -86}, {50, -112}}"),
    "Conveyor": ('(if Run then "Run" else "Stop")', "{{-100, -65}, {100, -95}}"),
    "Gripper": ('(if IsClosed then "Closed" else "Open")', "{{-100, -65}, {100, -95}}"),
}
SHOW_STATE = '      parameter Boolean ShowState = true "Its state as a word on its symbol while it runs (Open/Closed, Run/Stop, On/Off): ISA-101 greys alone are easily misread";\n'
def with_words(out):
    preview = os.environ.get("FABELICA_WORDS_PREVIEW") == "1"
    def one(m):
        cls, body = m.group(2), m.group(0)
        if "annotation(Icon(graphics = {" not in body:
            return body  # (an example of the same name: none of its own)
        done.append(cls)
        word, ext = WORDS[cls]
        first = re.search(r'"([^"]+)"', word).group(1)
        g = 'Text(extent = %s, textString = DynamicSelect("%s", if ShowState then %s else ""), textColor = %s)' % (ext, first if preview else "", word, C)
        k = body.index("annotation(Icon(graphics = {") + len("annotation(Icon(graphics = {")
        depth, j = 1, k
        while depth:
            depth += {"{": 1, "}": -1}.get(body[j], 0); j += 1
        body = body[:j - 1] + ", " + g + body[j - 1:]
        # (the parameter last of its public declarations: before protected, equation or algorithm)
        at = re.search(r"\n%s(?:protected|equation|algorithm)\n" % m.group(1), body).start() + 1
        return body[:at] + SHOW_STATE.replace("      ", m.group(1) + "  ", 1) + body[at:]
    done = []
    for cls in WORDS:
        out = re.sub(r"(?m)^( *)(?:model|block) (%s) \".*?\n\1end \2;" % cls, one, out, flags=re.S | re.M)
        assert cls in done, "no class %s with an icon for its state word" % cls
    return out
import os
out = with_words(out)
open(OUT, "w").write(out)
# (the palette beside it, in the library's resources)
import json, os
PALETTE = os.path.join(os.path.dirname(os.path.abspath(OUT)), "Resources", "Palette", "isa101.json")
os.makedirs(os.path.dirname(PALETTE), exist_ok=True)
open(PALETTE, "w").write(json.dumps(palette_json(), indent=2) + "\n")
if LOOSE: print("connectors whose way in meets no graphic (no lead):", ", ".join(LOOSE))
print("wrote", OUT, len(out))
