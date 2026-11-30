//! A part's preview: what a library class does, shown by a small run of a model it names
//! (its curves in the Component Library and in a part's properties).

use super::*;

/// A class's short experiment for the component library: its model's text, what it draws (each
/// curve's label, its x and y as a plot's trace expressions), its title and axes.
#[derive(Serialize, serde::Deserialize, Debug, Clone, PartialEq, Hash)]
pub struct PreviewSpec {
    pub model: String,
    pub title: String,
    pub x: String,
    pub y: String,
    pub curves: Vec<(String, String, String)>,
}

/// What the component library draws of a class: its experiment's curves.
#[derive(Serialize, serde::Deserialize, Debug, Clone)]
pub struct Preview {
    pub title: String,
    pub x: String,
    pub y: String,
    pub curves: Vec<PreviewCurve>,
}

#[derive(Serialize, serde::Deserialize, Debug, Clone)]
pub struct PreviewCurve {
    pub label: String,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

/// A preview's curve as its annotation writes it: `label: x, y`.
fn curve_spec(t: &str) -> Option<(String, String, String)> {
    let (label, rest) = t.split_once(':')?;
    let (x, y) = rest.split_once(',')?;
    Some((label.trim().into(), x.trim().into(), y.trim().into()))
}

/// The class whose experiment shows `q` in the component library, its library's own: `<Top>.Previews.<Name>`.
pub fn preview_of(q: &str) -> String {
    format!("{}.Previews.{}", q.split('.').next().unwrap_or(q), q.rsplit('.').next().unwrap_or(q))
}

impl MoLib {
    /// A class's definition as parsed (a key of what it is: none, empty).
    pub fn definition(&self, q: &str) -> String {
        self.find(q).map(|c| format!("{c:?}")).unwrap_or_default()
    }

    /// The experiment that shows class `q` in the component library: its library's own
    /// (`<Top>.Previews.<Name>`, drawn as its `__fabelica(preview(title, x, y, curves))` says), else
    /// for a block of signals alone a step on its first input and its outputs over time (a source:
    /// its outputs). None: a class shown by its icon alone.
    pub fn preview_spec(&self, q: &str) -> Option<PreviewSpec> {
        let own = preview_of(q);
        // (by its name, unless it holds a part of another class of that name and none of this one:
        // Refrigeration.Compressor is not shown by the preview of Pumps.Compressor)
        let name = q.rsplit('.').next().unwrap_or(q);
        let another = |c: &rumoca_ir_ast::ClassDef| {
            let held: Vec<String> = c.components.values().filter_map(|p| self.resolve(&own, &p.type_name.to_string())).filter(|t| t.rsplit('.').next() == Some(name)).collect();
            !held.is_empty() && !held.iter().any(|t| t == q)
        };
        if let Some(c) = self.find(&own).filter(|c| own != q && !another(c)) {
            let a = annotation(&c.annotation);
            let p = a.get("__fabelica").and_then(|n| n.get("preview"))?;
            let s = |k: &str| match p.get(k) {
                Some(V::Str(t)) => t.clone(),
                _ => String::new(),
            };
            let curves = match p.get("curves") {
                Some(V::Arr(cs)) => cs.iter().filter_map(|c| if let V::Str(t) = c { curve_spec(t) } else { None }).collect(),
                _ => vec![],
            };
            let at = |k: &str, d: f64| a.get("experiment").and_then(|e| e.get(k)).and_then(V::num).unwrap_or(d);
            let model = format!("model Preview\n  extends {own};\n  annotation(experiment(StopTime = {}, Interval = {}));\nend Preview;\n", num(at("StopTime", 10.0)), num(at("Interval", 0.05)));
            return Some(PreviewSpec { model, title: s("title"), x: s("x"), y: s("y"), curves });
        }
        let c = self.find(q)?;
        if c.partial || !matches!(c.class_type.as_str(), "block" | "model") {
            return None;
        }
        let d = self.symbol_in("", q)?;
        // (signals alone, none of them a vector)
        if d.pins.is_empty() || d.pins.iter().any(|p| !matches!(p.domain.as_str(), "real" | "bool" | "int") || p.dir.is_empty() || !p.dim.is_empty()) {
            return None;
        }
        let outs: Vec<&Pin> = d.pins.iter().filter(|p| p.dir == "out" && p.domain != "int").take(4).collect();
        if outs.is_empty() {
            return None;
        }
        // (its time constant, where a parameter T gives one: the step at T, eight more after it)
        let tc = d.params.iter().find(|p| p.0 == "T").and_then(|p| p.1.trim().parse::<f64>().ok()).filter(|t| *t > 0.0 && t.is_finite());
        let (t0, stop) = tc.map_or((1.0, 10.0), |t| (t, 9.0 * t));
        const AT: &str = "annotation(Placement(transformation(extent = {{-10, -10}, {10, 10}})))";
        let step = d.pins.iter().find(|p| p.dir == "in" && p.domain == "real").map(|p| (p, "Step")).or_else(|| d.pins.iter().find(|p| p.dir == "in" && p.domain == "bool").map(|p| (p, "BooleanStep")));
        let mut model = format!("model Preview\n  {q} b {AT};\n");
        let mut curves = vec![];
        match step {
            Some((u, kind)) => {
                model += &format!("  Modelica.Blocks.Sources.{kind} s(startTime = {}) {AT};\nequation\n  connect(s.y, b.{});\n", num(t0), u.name);
                curves.push((u.name.clone(), "time".to_string(), "s.y".to_string()));
            }
            None => model += "equation\n",
        }
        curves.extend(outs.iter().map(|o| (o.name.clone(), "time".to_string(), format!("b.{}", o.name))));
        model += &format!("  annotation(experiment(StopTime = {}, Interval = {}));\nend Preview;\n", num(stop), num(stop / 400.0));
        Some(PreviewSpec { model, title: if step.is_some() { "Step response".into() } else { "Its output".into() }, x: "Time in s".into(), y: String::new(), curves })
    }
}

/// A preview run to its end and its curves (in a process of its own: there it is the run under way).
pub fn run_preview(spec: &PreviewSpec, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<Preview, String> {
    let (end, ended) = std::sync::mpsc::channel();
    let st = start(&load(&spec.model), dir, libs, 0.0, false, None, move |t| if t.done { void(end.send(t.error)) })?;
    if let Some(e) = ended.recv().map_err(|e| e.to_string())? {
        return Err(e);
    }
    let get = |e: &str| trace(e, st.id, None).ok_or("its run is gone")?;
    let curves = spec.curves.iter().map(|(label, x, y)| {
        let (t, ys) = get(y).map_err(|e| format!("{label}: {e}"))?;
        let xs = if x == "time" { t } else { get(x).map_err(|e| format!("{label}: {e}"))?.1 };
        Ok(PreviewCurve { label: label.clone(), x: xs, y: ys })
    }).collect::<Result<Vec<_>, String>>()?;
    Ok(Preview { title: spec.title.clone(), x: spec.x.clone(), y: spec.y.clone(), curves })
}
