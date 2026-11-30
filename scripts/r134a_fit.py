# The fits of Fabelica.Media.R134a and R410A (scripts/library.py: R134A, R410A) to the reference
# equations of state as CoolProp has them, and their accuracy. Needs CoolProp, numpy, scipy;
# not needed to build the Fabelica library (its coefficients are written into library.py).
#   python3 scripts/r134a_fit.py [R410A]           the coefficients, as library.py has them
#   python3 scripts/r134a_fit.py [R410A] --check   the medium against CoolProp at the lecture's points
import sys, numpy as np, CoolProp.CoolProp as CP
from scipy.optimize import curve_fit, brentq
F = next((a for a in sys.argv[1:] if not a.startswith("-")), "R134a").upper().replace("R134A", "R134a")
# the saturation temperatures fitted (degC) and the superheated vapour's pressures (bar)
T0, T1, P0, P1 = {"R134a": (-25, 65, 1.2, 20), "R410A": (-30, 60, 2.6, 40)}[F]
t = np.linspace(T0, T1, 181); T = t + 273.15
sat = lambda q, x: np.array([CP.PropsSI(q, "T", v, "Q", x, F) for v in T])
(A, B, C), _ = curve_fit(lambda T, A, B, C: A - B/(T + C), T, np.log(sat("P", 0)/1e5), p0=(10, 2500, -30))
Tsat = lambda p: B/(A - np.log(p)) - C                       # p in bar
c = {}
for n, q, x, f in [("hl", "H", 0, 1e-3), ("hv", "H", 1, 1e-3), ("sl", "S", 0, 1e-3), ("sv", "S", 1, 1e-3), ("dl", "D", 0, 1)]:
    c[n] = np.polyfit(t, sat(q, x)*f, 3)[::-1]
c["lndv"] = np.polyfit(t, np.log(sat("D", 1)), 3)[::-1]
# dynamic viscosity: ln of the saturated liquid's (Pa.s), the saturated vapour's (uPa.s)
c["lnmul"] = np.polyfit(t, np.log(sat("V", 0)), 3)[::-1]; c["muv"] = np.polyfit(t, sat("V", 1)*1e6, 3)[::-1]
ps = lambda n, p: np.polyval(c[n][::-1], Tsat(p) - 273.15)   # saturation property at p in bar
# superheated vapour: T - Tsat, s - s'', ln(d/d'') over dh = h - h'' (kJ/kg) and L = ln(p/bar); dh over ds
rows = []
for p in np.exp(np.linspace(np.log(P0), np.log(P1), 30)):
    for dh in np.linspace(0.5, 80, 40):
        h = (ps("hv", p) + dh)*1e3
        rows.append((p, dh, *(CP.PropsSI(q, "P", p*1e5, "H", h, F) for q in "TSD")))
p, dh, Tv, sv, dv = np.array(rows).T; L = np.log(p)
basis = lambda x, L: np.array([x**(i + 1)*L**j for i in range(3) for j in range(4)]).T
lsq = lambda x, y: np.linalg.lstsq(basis(x, L), y, rcond=None)[0]
# the vapour's viscosity above the dew line: the saturated vapour's at p and a slope over its superheat (Pa.s/K)
mu = np.array([CP.PropsSI("V", "P", a*1e5, "H", (ps("hv", a) + b)*1e3, F) for a, b in zip(p, dh)])
sup = Tv - Tsat(p); mu0 = np.polyval(c["muv"][::-1], Tsat(p) - 273.15)*1e-6
c["muvs"] = [np.sum(sup*(mu - mu0))/np.sum(sup*sup)]
c["vT"] = lsq(dh, Tv - Tsat(p)); c["vs"] = lsq(dh, sv/1e3 - ps("sv", p)); c["vd"] = lsq(dh, np.log(dv) - ps("lndv", p)); c["vh"] = lsq(sv/1e3 - ps("sv", p), dh)
if "--check" not in sys.argv:
    print("%s = {'A': %.12g, 'B': %.12g, 'C': %.12g," % (F.upper(), A, B, C))
    for k, v in c.items(): print("    %r: [%s]," % (k, ", ".join("%.10g" % x for x in v)))
    print("}")
    sys.exit()

# the medium as library.py writes it (kJ/kg, kJ/(kg K), bar, degC)
pv = lambda k, x, L: basis(np.atleast_1d(x), np.atleast_1d(L)) @ c[k]
def hl_T(tc): return np.polyval(c["hl"][::-1], tc)
def props(pb, h):
    ts = Tsat(pb) - 273.15; hl, hv = ps("hl", pb), ps("hv", pb); L = np.log(pb)
    if h > hv: return ts + 273.15 + pv("vT", h - hv, L)[0], ps("sv", pb) + pv("vs", h - hv, L)[0]
    if h >= hl: x = (h - hl)/(hv - hl); return ts + 273.15, ps("sl", pb) + x*(ps("sv", pb) - ps("sl", pb))
    tl = brentq(lambda y: hl_T(y) - h, -80, 80); return tl + 273.15, np.polyval(c["sl"][::-1], tl)
def h_ps(pb, s): return ps("hv", pb) + pv("vh", s - ps("sv", pb), np.log(pb))[0]
def h_pT(pb, Tk): return brentq(lambda h: props(pb, h)[0] - Tk, ps("hv", pb) + 1e-9, ps("hv", pb) + 150)
ref = lambda q, a, x, b, y: CP.PropsSI(q, a, x, b, y, F)
print("%-44s %10s %10s %8s" % ("", "medium", "CoolProp", "diff"))
def row(name, m, r): print("%-44s %10.3f %10.3f %+8.3f" % (name, m, r, m - r))
row("psat(0 degC) in bar", np.exp(A - B/(273.15 + C)), ref("P", "T", 273.15, "Q", 0)/1e5)
row("psat(45 degC) in bar", np.exp(A - B/(318.15 + C)), ref("P", "T", 318.15, "Q", 0)/1e5)
pe, pc = np.exp(A - B/(273.15 + C)), np.exp(A - B/(318.15 + C))
row("h''(0 degC) in kJ/kg", ps("hv", pe), ref("H", "T", 273.15, "Q", 1)/1e3)
row("h'(45 degC) in kJ/kg", ps("hl", pc), ref("H", "T", 318.15, "Q", 0)/1e3)
row("h'(30 degC) in kJ/kg", hl_T(30), ref("H", "T", 303.15, "Q", 0)/1e3)
s1 = ps("sv", pe); h2s = h_ps(pc, s1)
r_s1 = ref("S", "T", 273.15, "Q", 1); r_h2s = ref("H", "P", pc*1e5, "S", r_s1)/1e3
row("h2s, sat. vapour 0 degC to 45 degC", h2s, r_h2s)
cop = (h2s - ps("hl", pc))/(h2s - ps("hv", pe)); r_cop = (r_h2s - ref("H", "T", 318.15, "Q", 0)/1e3)/(r_h2s - ref("H", "T", 273.15, "Q", 1)/1e3)
row("COP ideal" + (" (script: 5.65)" if F == "R134a" else ""), cop, r_cop)
h1 = h_pT(pe, 283.15); r_h1 = ref("H", "P", pe*1e5, "T", 283.15)/1e3
row("h1, 10 K superheat in kJ/kg", h1, r_h1)
h2s = h_ps(pc, props(pe, h1)[1]); r_h2s = ref("H", "P", pc*1e5, "S", ref("S", "P", pe*1e5, "T", 283.15))/1e3
row("h2s from there in kJ/kg", h2s, r_h2s)
h2, r_h2 = h1 + (h2s - h1)/0.8, r_h1 + (r_h2s - r_h1)/0.8
row("h2, eta 0.8, in kJ/kg", h2, r_h2)
row("T2 in degC", props(pc, h2)[0] - 273.15, ref("T", "P", pc*1e5, "H", r_h2*1e3) - 273.15)
r_h3 = ref("H", "T", 303.15, "Q", 0)/1e3
row("COP 10 K / 15 K / 0.8" + (" (script: 5.38)" if F == "R134a" else ""), (h2 - hl_T(30))/(h2 - h1), (r_h2 - r_h3)/(r_h2 - r_h1))
row("d'' (0 degC) in kg/m3", np.exp(ps("lndv", pe)), ref("D", "T", 273.15, "Q", 1))
row("d suction, 10 K superheat, in kg/m3", np.exp(ps("lndv", pe) + pv("vd", h1 - ps("hv", pe), np.log(pe))[0]), ref("D", "P", pe*1e5, "T", 283.15))
row("d' (30 degC) in kg/m3", np.polyval(c["dl"][::-1], 30), ref("D", "T", 303.15, "Q", 0))
# worst cases over the fitted range
e = [abs(np.exp(A - B/(x + C)) / (ref("P", "T", x, "Q", 0)/1e5) - 1)*100 for x in T]
print("over %g..%g degC: psat within %.2f %%" % (T0, T1, max(e)))
print("viscosity: saturated liquid within %.2f %%, saturated vapour within %.2f %%, superheated vapour (%g..%g bar, to 80 kJ/kg above the dew line) within %.2f %%" % (
    max(abs(np.exp(np.polyval(c["lnmul"][::-1], t))/sat("V", 0) - 1))*100, max(abs(np.polyval(c["muv"][::-1], t)*1e-6/sat("V", 1) - 1))*100, P0, P1, max(abs((mu0 + c["muvs"][0]*sup)/mu - 1))*100))
# the viscosity as library.py's dynamicViscosity works it out (its fitted temperature, its clamps), off the fit's grid:
# the compressed liquid has the saturated liquid's at its temperature
def visc(pb, h):
    ts = Tsat(pb) - 273.15; hl, hv = ps("hl", pb), ps("hv", pb); x = min(max((h - hl)/(hv - hl), 0), 1); tc = props(pb, h)[0] - 273.15
    cl = lambda v: min(max(v, {"R134a": -40, "R410A": -30}[F]), {"R134a": 80, "R410A": 60}[F])  # (library.py's refrigerant(tlo, thi))
    ev = np.polyval(c["muv"][::-1], cl(ts))*1e-6 + c["muvs"][0]*min(max(tc - ts, 0), 150)
    return 1/(x/ev + (1 - x)/np.exp(np.polyval(c["lnmul"][::-1], cl(tc if h < hl else ts))))
# (R134a's as its package states them; another's over its fit's pressures)
LIQ = (3, 6, 11.6, 18) if F == "R134a" else tuple(np.geomspace(1.25*P0, 0.9*P1, 4))
liq = [abs(visc(pb, ref("H", "P", pb*1e5, "T", Ts - sub)/1e3)/ref("V", "P", pb*1e5, "T", Ts - sub) - 1)*100
       for pb in LIQ for Ts in [ref("T", "P", pb*1e5, "Q", 0)] for sub in (1, 5, 15, 30)]
vap = [abs(visc(pb, ref("H", "P", pb*1e5, "T", Ts + sup)/1e3)/ref("V", "P", pb*1e5, "T", Ts + sup) - 1)*100
       for pb in np.linspace(1.25*P0, 0.95*P1, 12) for Ts in [ref("T", "P", pb*1e5, "Q", 1)] for sup in (3, 17, 33, 61)]
print("viscosity as the medium has it: liquid subcooled by 1..30 K at %.3g..%.3g bar within %.2f %%, vapour superheated by 3..61 K at %.3g..%.3g bar within %.2f %%" % (LIQ[0], LIQ[-1], max(liq), 1.25*P0, 0.95*P1, max(vap)))
