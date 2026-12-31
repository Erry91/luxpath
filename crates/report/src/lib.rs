//! Reports: what a designer hands over.
//!
//! [`text`] summarises the evaluation for the terminal and [`json()`] reports it to tools and CI.
//! Planned (M5): an SVG plan with illuminance, escape routes, luminaires and failing points.
//! Every report states the calculation's assumptions and that it is a calculation, not a
//! certificate (`AGENTS.md` §2).
//!
//! Layer L5: depends on `luxpath-scene` and `luxpath-rules`.

use luxpath_rules::{ElementKind, Evaluation, Outcome, Verdict, en1838};
use luxpath_scene::{AreaKind, Scene};

mod json;
pub use json::json;

const DISCLAIMER: &str =
    "This is a calculation, not a certificate: a competent designer remains responsible for the design.";

fn verdict(v: Verdict) -> &'static str {
    match v {
        Verdict::Pass => "PASS",
        Verdict::Fail => "FAIL",
        Verdict::CannotVerify => "CANNOT VERIFY",
    }
}

fn outcome(o: &Outcome) -> String {
    match o {
        Outcome::Computed(s) => {
            let ratio = s.max_to_min().map_or("unbounded (minimum 0 lx)".to_string(), |r| format!("{r:.1}:1"));
            format!(
                "min {:.2} lx, mean {:.2} lx, max {:.2} lx, max/min {ratio} ({} points)",
                s.min_lx, s.mean_lx, s.max_lx, s.points
            )
        }
        Outcome::CannotVerify(why) => format!("CANNOT VERIFY: {why}"),
    }
}

/// The evaluation as text for the terminal.
pub fn text(scene: &Scene, evaluation: &Evaluation) -> String {
    let mut out = format!("luxpath: {}\n", scene.name);
    out += "Emergency mode, direct light.\n\n";
    for r in &evaluation.results {
        let kind = match r.kind {
            ElementKind::Route => "escape route".to_string(),
            ElementKind::Area(AreaKind::Open) => "open area".to_string(),
            ElementKind::Area(AreaKind::HighRisk) => "high-risk area".to_string(),
            ElementKind::Area(k) => format!("area ({})", k.name()),
            ElementKind::Point(k) => format!("point ({})", k.name()),
        };
        let name = if r.name.is_empty() { String::new() } else { format!(" \"{}\"", r.name) };
        out += &format!("{} {}{name}\n", kind, r.id);
        let plane = if matches!(r.kind, ElementKind::Point(_)) { "horizontal" } else { "floor" };
        out += &format!("  {plane:<10} {}\n", outcome(&r.horizontal));
        if let Some(v) = &r.vertical {
            out += &format!("  {:<10} {}\n", "facing", outcome(v));
        }
    }
    if !evaluation.findings.is_empty() {
        out += &format!("\nRequirements ({}):\n", en1838::EDITION);
        for f in &evaluation.findings {
            let r = f.requirement;
            out += &format!("  {:<6} {:<8} {}: {}: {}\n", r.clause, f.element, r.title, verdict(f.verdict), f.reason);
        }
    }
    if !evaluation.warnings.is_empty() {
        out += "\nWarnings:\n";
        for w in &evaluation.warnings {
            out += &format!("  - {w}\n");
        }
    }
    out += "\nAssumptions:\n";
    for a in &evaluation.assumptions {
        out += &format!("  - {a}\n");
    }
    out += &format!("\nVerdict: {}: {}\n{DISCLAIMER}\n", verdict(evaluation.verdict), evaluation.verdict_reason);
    out
}
