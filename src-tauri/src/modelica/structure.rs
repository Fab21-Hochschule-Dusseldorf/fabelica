//! The structure of a model as rumoca translates it (fabelica#29, MuS V5), `--mo-structure`: its
//! equations and unknowns; its state candidates (what appears under `der`), the states the solver
//! integrates and those it demoted (a constraint between states, the pendulum's `x^2 + y^2 = L^2`, two
//! inertias coupled rigidly); the blocks of its BLT order, an algebraic loop a block of more than one,
//! with its tearing; where the structural analysis finds the system singular (a constraint between
//! states, kept by the solver as the manifold its states move on), the equations and unknowns left
//! unmatched.
//! Its index as a number by Pantelides' algorithm over the flat equations (rumoca keeps a constraint
//! between states as a manifold rather than differentiating it): each equation differentiated as often
//! as the matching of the highest derivatives needs, the index the most of them, one more where
//! algebraic unknowns remain (the pendulum 3: its constraint differentiated twice, its rod's force
//! algebraic; an ODE 0; an algebraic loop 1).

use super::*;

/// The structure of the diagram `text`, as JSON (see the module).
pub fn structure_json(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<serde_json::Value, String> {
    // (not forceable: a run's forcing inputs and their if-equations are not the diagram's structure)
    let p = prepare_with(&load(text), dir, libs, false, &LinPlan { plain: true, ..Default::default() })?;
    let (all, model) = p.compiled();
    let roots = roots_with_library(&p.root, libs);
    let own = dir.map(|d| d.join(format!("{}.mo", p.name.rsplit('.').next().unwrap_or(&p.name))));
    let c = super::check::compile_kept(&roots, libs.iter().chain(&p.root), own.as_deref(), &model, &all, &p.source(), true).map_err(|e| said(&format!("{e:#}")))?;
    let b = &c.balance_detail;
    // (what appears under `der` in its equations, in their order)
    let mut candidates: Vec<String> = vec![];
    for e in &c.flat.equations {
        let mut found: Vec<rumoca_core::VarName> = vec![];
        e.residual.collect_state_variables(&mut found);
        for n in found.iter().map(|n| n.to_string()) {
            if !candidates.contains(&n) {
                candidates.push(n);
            }
        }
    }
    // (a state selection that fails says so: no states and all demoted would be a wrong answer)
    let states = rumoca_phase_solve::integrated_state_names(&c.dae);
    // (an equation by its text where the source has it, else by where it comes from)
    let text_of = |e: &rumoca_compile::compile::FlatModel, k: usize| -> String {
        let q = &e.equations[k];
        c.dae.source_map().get_source(q.span.source).and_then(|(_, t)| t.get(q.span.start.0..q.span.end.0)).map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty()).unwrap_or_else(|| q.origin.to_string())
    };
    let index = index_of(&c.flat, &|k| text_of(&c.flat, k));
    let demoted = states.as_ref().ok().map(|s| candidates.iter().filter(|n| !s.contains(n)).collect::<Vec<_>>());
    let opts = rumoca_sim::SimOptions::default();
    let mut out = serde_json::json!({
        "model": p.name,
        "equations": b.equations(),
        "unknowns": b.unknowns(),
        "state_candidates": candidates,
        "states": states.as_ref().ok(),
        "demoted": demoted,
        "index": index.as_ref().map(|i| i.0),
        "differentiated": index.as_ref().map(|i| i.1.iter().map(|(e, n)| serde_json::json!({ "equation": e, "times": n })).collect::<Vec<_>>()),
    });
    if let Err(e) = &states {
        out["state_selection"] = said(&format!("{e}")).into();
    }
    match rumoca_sim::structural_report_for_dae(&c.dae, &opts) {
        Ok(r) => {
            use rumoca_phase_structural::BlockReport;
            let blocks: Vec<serde_json::Value> = r.blocks.iter().map(|b| match b {
                BlockReport::Scalar { equation, unknown } => serde_json::json!({ "size": 1, "unknowns": [unknown], "equations": [equation] }),
                BlockReport::Coupled { equations, unknowns, tearing } => serde_json::json!({
                    "size": unknowns.len(), "unknowns": unknowns, "equations": equations,
                    "tearing": tearing.as_ref().map(|t| serde_json::json!({ "tear": t.tear_vars, "residuals": t.residual_equations })),
                }),
                BlockReport::StructuredScalar { origin, point_count, equations_per_point } => serde_json::json!({ "size": point_count * equations_per_point, "family": origin, "each_alone": true }),
            }).collect();
            let loops: Vec<usize> = r.blocks.iter().filter(|b| b.is_coupled()).map(|b| b.size()).collect();
            out["blocks"] = blocks.into();
            out["algebraic_loops"] = loops.len().into();
            out["largest_loop"] = loops.iter().max().copied().unwrap_or(0).into();
            out["notes"] = r.notes.into();
        }
        Err(e) => {
            // (singular as it stands: a constraint between its states, which the solver keeps as their manifold)
            out["singular"] = said(&format!("{e:#}")).into();
            if let Ok(Some(d)) = rumoca_sim::diagnose_structural_singularity(&c.dae, &opts) {
                out["unmatched_equations"] = d.equations.iter().map(|q| q.name.clone()).collect::<Vec<_>>().into();
                out["unmatched_unknowns"] = d.unknowns.iter().map(|u| u.name.clone()).collect::<Vec<_>>().into();
            }
        }
    }
    Ok(out)
}

/// The structural index of `flat`'s continuous equations by Pantelides' algorithm (C. C. Pantelides,
/// SIAM J. Sci. Stat. Comput. 9(2), 1988), and each equation it differentiated with how often. None where
/// it is not worked out here: an array equation or variable, a discrete one, more equations made than
/// ten times the model's.
fn index_of(flat: &rumoca_compile::compile::FlatModel, text: &dyn Fn(usize) -> String) -> Option<(usize, Vec<(String, usize)>)> {
    // (the unknowns: what is neither a parameter nor a constant, discrete, nor the model's own input)
    let known = |n: &str| match flat.variables.iter().find(|(k, _)| k.to_string() == n) {
        Some((_, v)) => {
            let var = format!("{:?}", v.variability);
            var.contains("Parameter") || var.contains("Constant") || !n.contains('.') && format!("{:?}", v.causality).contains("Input")
        }
        None => true, // (time, a function's name)
    };
    if flat.variables.values().any(|v| !v.dims.is_empty() && !format!("{:?}", v.variability).contains("Parameter") && !format!("{:?}", v.variability).contains("Constant")) || flat.variables.values().any(|v| format!("{:?}", v.variability).contains("Discrete")) {
        return None;
    }
    // (variables as nodes, a state's derivative a node of its own, `deriv`: the node of a node's derivative)
    let (mut names, mut deriv): (Vec<String>, Vec<Option<usize>>) = (vec![], vec![]);
    let node = |n: &str, names: &mut Vec<String>, deriv: &mut Vec<Option<usize>>| match names.iter().position(|x| x == n) {
        Some(k) => k,
        None => {
            names.push(n.to_string());
            deriv.push(None);
            names.len() - 1
        }
    };
    let mut eqs: Vec<Vec<usize>> = vec![];
    let mut labels: Vec<String> = vec![];
    for e in &flat.equations {
        if e.scalar_count != 1 {
            return None;
        }
        let (mut refs, mut ders): (Vec<rumoca_core::VarName>, Vec<rumoca_core::VarName>) = (vec![], vec![]);
        e.residual.collect_var_refs(&mut refs);
        e.residual.collect_state_variables(&mut ders);
        let mut row = vec![];
        for r in refs.iter().map(|r| r.to_string()).filter(|r| !known(r)) {
            row.push(node(&r, &mut names, &mut deriv));
        }
        for d in ders.iter().map(|d| d.to_string()).filter(|d| !known(d)) {
            let x = node(&d, &mut names, &mut deriv);
            let dx = match deriv[x] {
                Some(dx) => dx,
                None => {
                    let dx = node(&format!("der({d})"), &mut names, &mut deriv);
                    deriv[x] = Some(dx);
                    dx
                }
            };
            row.push(dx);
        }
        row.sort_unstable();
        row.dedup();
        eqs.push(row);
        labels.push(text(labels.len()));
    }
    let n0 = eqs.len();
    let mut diffs: Vec<usize> = vec![0; n0];
    let mut deq: Vec<Option<usize>> = vec![None; n0];
    let mut assign: Vec<Option<usize>> = vec![None; names.len()];
    // (an augmenting path from equation i over the highest derivatives: Pantelides' AUGMENTPATH)
    fn augment(i: usize, eqs: &[Vec<usize>], deriv: &[Option<usize>], assign: &mut [Option<usize>], cv: &mut [bool], ce: &mut [bool]) -> bool {
        ce[i] = true;
        if let Some(&j) = eqs[i].iter().find(|&&j| deriv[j].is_none() && assign[j].is_none()) {
            assign[j] = Some(i);
            return true;
        }
        for &j in eqs[i].iter().filter(|&&j| deriv[j].is_none()) {
            if cv[j] {
                continue;
            }
            cv[j] = true;
            if let Some(k) = assign[j] {
                if augment(k, eqs, deriv, assign, cv, ce) {
                    assign[j] = Some(i);
                    return true;
                }
            }
        }
        false
    }
    for k in 0..n0 {
        let mut i = k;
        loop {
            if eqs.len() > 10 * n0.max(1) {
                return None;
            }
            let (mut cv, mut ce) = (vec![false; names.len()], vec![false; eqs.len()]);
            if augment(i, &eqs, &deriv, &mut assign, &mut cv, &mut ce) {
                break;
            }
            // (no path: the coloured variables' derivatives and the coloured equations' derivatives made)
            let coloured_v: Vec<usize> = (0..cv.len()).filter(|&j| cv[j]).collect();
            for &j in &coloured_v {
                if deriv[j].is_none() {
                    let d = node(&format!("der({})", names[j]), &mut names, &mut deriv);
                    deriv[j] = Some(d);
                    assign.push(None);
                }
            }
            for l in (0..ce.len()).filter(|&l| ce[l]) {
                let mut row = eqs[l].clone();
                for &v in &eqs[l] {
                    let d = match deriv[v] {
                        Some(d) => d,
                        None => {
                            let d = node(&format!("der({})", names[v]), &mut names, &mut deriv);
                            deriv[v] = Some(d);
                            assign.push(None);
                            d
                        }
                    };
                    row.push(d);
                }
                row.sort_unstable();
                row.dedup();
                eqs.push(row);
                diffs.push(diffs[l] + 1);
                deq.push(None);
                labels.push(format!("der({})", labels[l]));
                deq[l] = Some(eqs.len() - 1);
            }
            for &j in &coloured_v {
                if let (Some(d), Some(e)) = (deriv[j], assign[j]) {
                    assign[d] = deq[e];
                }
            }
            i = deq[i]?;
        }
    }
    let most = diffs.iter().copied().max().unwrap_or(0);
    // (an algebraic unknown left, no derivative of anything nor with one: one more differentiation)
    let is_derivative: Vec<bool> = (0..names.len()).map(|j| deriv.contains(&Some(j))).collect();
    let algebraic = (0..names.len()).any(|j| deriv[j].is_none() && !is_derivative[j]);
    let differentiated: Vec<(String, usize)> = (0..n0).filter_map(|e| {
        let mut n = 0;
        let mut cur = e;
        while let Some(d) = deq[cur] {
            n += 1;
            cur = d;
        }
        (n > 0).then(|| (labels[e].clone(), n))
    }).collect();
    Some((most + usize::from(algebraic), differentiated))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PENDULUM: &str = "model PendulumXY \"A pendulum in Cartesian coordinates\"\n  parameter Real m = 1, L = 0.8, g = 9.81;\n  Real x(start = 0.8, fixed = true), y(start = 0), vx(start = 0, fixed = true), vy(start = 0), F;\nequation\n  der(x) = vx;\n  der(y) = vy;\n  m*der(vx) = -F*x/L;\n  m*der(vy) = -F*y/L - m*g;\n  x^2 + y^2 = L^2;\n  annotation(experiment(StopTime = 1));\nend PendulumXY;\n";
    const INERTIAS: &str = "model TwoInertias \"Two inertias coupled rigidly\"\n  Modelica.Mechanics.Rotational.Components.Inertia j1(J = 1, phi(start = 0, fixed = true), w(start = 0, fixed = true));\n  Modelica.Mechanics.Rotational.Components.Inertia j2(J = 2);\n  Modelica.Mechanics.Rotational.Sources.ConstantTorque tau(tau_constant = 1);\nequation\n  connect(tau.flange, j1.flange_a);\n  connect(j1.flange_b, j2.flange_a);\n  annotation(experiment(StopTime = 1));\nend TwoInertias;\n";
    const LOOP: &str = "model Loop \"An algebraic loop\"\n  Real x, y, z(start = 1, fixed = true);\nequation\n  x + y = sin(time);\n  x - 2*y = z;\n  der(z) = -x;\n  annotation(experiment(StopTime = 1));\nend Loop;\n";

    /// V5's three: the pendulum in Cartesian coordinates (a constraint between its states: singular as
    /// it stands, two states integrated), two inertias coupled rigidly (the second's states demoted, an
    /// algebraic loop of their accelerations and torque), an algebraic loop of two, and an example
    /// diagram as it is, its signal connections not made forceable.
    #[test]
    fn a_model_s_structure_as_translated() {
        let s = |m: &str| structure_json(m, None, &[]).unwrap_or_else(|e| panic!("{e}"));
        let p = s(PENDULUM);
        assert_eq!((p["equations"].as_u64(), p["unknowns"].as_u64()), (Some(5), Some(5)), "{p}");
        assert_eq!(p["state_candidates"], serde_json::json!(["x", "y", "vx", "vy"]), "{p}");
        assert_eq!(p["states"].as_array().map(Vec::len), Some(2), "{p}");
        assert!(p["singular"].is_string() && p["unmatched_unknowns"] == serde_json::json!(["F"]), "{p}");
        assert!(p["unmatched_equations"][0].as_str().is_some_and(|e| e.contains("x^2 + y^2 = L^2")), "{p}");
        assert_eq!(p["index"].as_u64(), Some(3), "{p}");
        assert_eq!(p["differentiated"].as_array().map(|d| d.iter().map(|x| x["times"].as_u64()).max()), Some(Some(Some(2))), "{p}");
        let i = s(INERTIAS);
        assert_eq!(i["states"], serde_json::json!(["j1.phi", "j1.w"]), "{i}");
        assert!(i["demoted"].as_array().is_some_and(|d| d.contains(&"j2.phi".into()) && d.contains(&"j2.w".into())), "{i}");
        assert_eq!((i["algebraic_loops"].as_u64(), i["largest_loop"].as_u64()), (Some(1), Some(3)), "{i}");
        assert_eq!(i["index"].as_u64(), Some(3), "{i}");
        let l = s(LOOP);
        assert_eq!((l["states"].clone(), l["algebraic_loops"].as_u64()), (serde_json::json!(["z"]), Some(1)), "{l}");
        assert_eq!(l["index"].as_u64(), Some(1), "{l}");
        let block = l["blocks"].as_array().unwrap().iter().find(|b| b["size"] == 2).unwrap_or_else(|| panic!("{l}"));
        assert!(block["unknowns"] == serde_json::json!(["x", "y"]) && block["tearing"]["tear"].as_array().map(Vec::len) == Some(1), "{l}");
        // (a diagram's signal connections as it has them, not as a run makes them forceable)
        let d = s(include_str!("../../../examples/LevelControl.mo")).to_string();
        let v: serde_json::Value = serde_json::from_str(&d).unwrap();
        assert!(!d.contains("force__") && !d.contains("forceval__") && v["equations"] == v["unknowns"], "{d}");
    }
}
