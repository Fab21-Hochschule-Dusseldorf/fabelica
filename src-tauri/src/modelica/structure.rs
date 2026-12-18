//! The structure of a model as rumoca translates it (fabelica#29, MuS V5), `--mo-structure`: its
//! equations and unknowns; its state candidates (what appears under `der`), the states the solver
//! integrates and those it demoted (a constraint between states, the pendulum's `x^2 + y^2 = L^2`, two
//! inertias coupled rigidly); the blocks of its BLT order, an algebraic loop a block of more than one,
//! with its tearing; where the structural analysis finds the system singular (a constraint between
//! states, kept by the solver as the manifold its states move on), the equations and unknowns left
//! unmatched.
//! ponytail: no index as a number (Pantelides' differentiations): rumoca keeps such a constraint as a
//! manifold rather than differentiating it; ours over the flat equations' incidence if the lecture
//! needs the number

use super::*;

/// The structure of the diagram `text`, as JSON (see the module).
pub fn structure_json(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<serde_json::Value, String> {
    let p = prepare_with(&load(text), dir, libs, true, &LinPlan { plain: true, ..Default::default() })?;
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
    let states = rumoca_phase_solve::integrated_state_names(&c.dae).unwrap_or_default();
    let demoted: Vec<&String> = candidates.iter().filter(|n| !states.contains(n)).collect();
    let opts = rumoca_sim::SimOptions::default();
    let mut out = serde_json::json!({
        "model": p.name,
        "equations": b.equations(),
        "unknowns": b.unknowns(),
        "state_candidates": candidates,
        "states": states,
        "demoted": demoted,
    });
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

#[cfg(test)]
mod tests {
    use super::*;

    const PENDULUM: &str = "model PendulumXY \"A pendulum in Cartesian coordinates\"\n  parameter Real m = 1, L = 0.8, g = 9.81;\n  Real x(start = 0.8, fixed = true), y(start = 0), vx(start = 0, fixed = true), vy(start = 0), F;\nequation\n  der(x) = vx;\n  der(y) = vy;\n  m*der(vx) = -F*x/L;\n  m*der(vy) = -F*y/L - m*g;\n  x^2 + y^2 = L^2;\n  annotation(experiment(StopTime = 1));\nend PendulumXY;\n";
    const INERTIAS: &str = "model TwoInertias \"Two inertias coupled rigidly\"\n  Modelica.Mechanics.Rotational.Components.Inertia j1(J = 1, phi(start = 0, fixed = true), w(start = 0, fixed = true));\n  Modelica.Mechanics.Rotational.Components.Inertia j2(J = 2);\n  Modelica.Mechanics.Rotational.Sources.ConstantTorque tau(tau_constant = 1);\nequation\n  connect(tau.flange, j1.flange_a);\n  connect(j1.flange_b, j2.flange_a);\n  annotation(experiment(StopTime = 1));\nend TwoInertias;\n";
    const LOOP: &str = "model Loop \"An algebraic loop\"\n  Real x, y, z(start = 1, fixed = true);\nequation\n  x + y = sin(time);\n  x - 2*y = z;\n  der(z) = -x;\n  annotation(experiment(StopTime = 1));\nend Loop;\n";

    /// V5's three: the pendulum in Cartesian coordinates (a constraint between its states: singular as
    /// it stands, two states integrated), two inertias coupled rigidly (the second's states demoted, an
    /// algebraic loop of their accelerations and torque), and an algebraic loop of two.
    #[test]
    fn a_model_s_structure_as_translated() {
        let s = |m: &str| structure_json(m, None, &[]).unwrap_or_else(|e| panic!("{e}"));
        let p = s(PENDULUM);
        assert_eq!((p["equations"].as_u64(), p["unknowns"].as_u64()), (Some(5), Some(5)), "{p}");
        assert_eq!(p["state_candidates"], serde_json::json!(["x", "y", "vx", "vy"]), "{p}");
        assert_eq!(p["states"].as_array().map(Vec::len), Some(2), "{p}");
        assert!(p["singular"].is_string() && p["unmatched_unknowns"] == serde_json::json!(["F"]), "{p}");
        assert!(p["unmatched_equations"][0].as_str().is_some_and(|e| e.contains("x^2 + y^2 = L^2")), "{p}");
        let i = s(INERTIAS);
        assert_eq!(i["states"], serde_json::json!(["j1.phi", "j1.w"]), "{i}");
        assert!(i["demoted"].as_array().is_some_and(|d| d.contains(&"j2.phi".into()) && d.contains(&"j2.w".into())), "{i}");
        assert_eq!((i["algebraic_loops"].as_u64(), i["largest_loop"].as_u64()), (Some(1), Some(3)), "{i}");
        let l = s(LOOP);
        assert_eq!((l["states"].clone(), l["algebraic_loops"].as_u64()), (serde_json::json!(["z"]), Some(1)), "{l}");
        let block = l["blocks"].as_array().unwrap().iter().find(|b| b["size"] == 2).unwrap_or_else(|| panic!("{l}"));
        assert!(block["unknowns"] == serde_json::json!(["x", "y"]) && block["tearing"]["tear"].as_array().map(Vec::len) == Some(1), "{l}");
    }
}
