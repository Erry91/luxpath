//! JSON format 1 (docs/json-report.md). Struct fields are in key order. Serialize borrowed
//! results and findings one at a time so the only large allocation is the output itself.

use std::io::{self, Write};

use luxpath_rules::{ElementKind, ElementResult, Evaluation, Finding, Outcome, en1838};
use luxpath_scene::Scene;
use serde::{Serialize, Serializer};

use super::{DISCLAIMER, verdict};

/// The evaluation as one JSON document with a trailing newline.
/// Returns an error if it cannot be encoded within the 64 MiB report limit.
pub fn json(scene: &Scene, evaluation: &Evaluation) -> Result<String, String> {
    let report = Report {
        assumptions: &evaluation.assumptions,
        disclaimer: DISCLAIMER,
        edition: en1838::EDITION,
        findings: &evaluation.findings,
        format: 1,
        mode: "emergency",
        results: &evaluation.results,
        scene: &scene.name,
        verdict: verdict(evaluation.verdict).to_ascii_lowercase(),
        verdict_reason: &evaluation.verdict_reason,
        warnings: &evaluation.warnings,
    };
    let mut out = Buffer(Vec::new());
    serde_json::to_writer_pretty(&mut out, &report).map_err(|e| e.to_string())?;
    out.write_all(b"\n").map_err(|e| e.to_string())?;
    String::from_utf8(out.0).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct Report<'a> {
    assumptions: &'a [String],
    disclaimer: &'static str,
    edition: &'static str,
    #[serde(serialize_with = "findings")]
    findings: &'a [Finding],
    format: u8,
    mode: &'static str,
    #[serde(serialize_with = "results")]
    results: &'a [ElementResult],
    scene: &'a str,
    verdict: String,
    verdict_reason: &'a str,
    warnings: &'a [String],
}

fn findings<S: Serializer>(items: &[Finding], serializer: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Requirement<'a> {
        clause: &'static str,
        element: &'a str,
        reason: &'a str,
        requirement: &'static str,
        title: &'static str,
        verdict: String,
    }
    serializer.collect_seq(items.iter().map(|f| Requirement {
        clause: f.requirement.clause,
        element: &f.element,
        reason: &f.reason,
        requirement: f.requirement.id,
        title: f.requirement.title,
        verdict: verdict(f.verdict).to_ascii_lowercase(),
    }))
}

fn results<S: Serializer>(items: &[ElementResult], serializer: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Element<'a> {
        horizontal: Plane<'a>,
        id: &'a str,
        kind: &'static str,
        name: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        subtype: Option<&'static str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        vertical: Option<Plane<'a>>,
    }
    serializer.collect_seq(items.iter().map(|r| {
        let (kind, subtype) = match r.kind {
            ElementKind::Route => ("route", None),
            ElementKind::Area(k) => ("area", Some(k.name())),
            ElementKind::Point(k) => ("point", Some(k.name())),
        };
        Element {
            horizontal: plane(&r.horizontal),
            id: &r.id,
            kind,
            name: &r.name,
            subtype,
            vertical: r.vertical.as_ref().map(plane),
        }
    }))
}

#[derive(Serialize)]
#[serde(untagged)]
enum Plane<'a> {
    Computed { max_lx: f64, max_to_min: Option<f64>, mean_lx: f64, min_lx: f64, points: usize, status: &'static str },
    Unknown { reason: &'a str, status: &'static str },
}

// Use the text formatter's rounding even at ties. Scaling and rounding a float can differ.
fn rounded(value: f64, places: usize) -> Option<f64> {
    format!("{value:.places$}").parse::<f64>().ok().filter(|v| v.is_finite())
}

fn plane(outcome: &Outcome) -> Plane<'_> {
    let unknown = |reason| Plane::Unknown { reason, status: "cannot verify" };
    match outcome {
        Outcome::CannotVerify(reason) => unknown(reason),
        Outcome::Computed(s) => {
            let (Some(min_lx), Some(mean_lx), Some(max_lx)) =
                (rounded(s.min_lx, 2), rounded(s.mean_lx, 2), rounded(s.max_lx, 2))
            else {
                return unknown("non-finite illuminance");
            };
            let max_to_min = match s.max_to_min() {
                None => None, // Unbounded when the minimum is zero.
                Some(r) if r.is_finite() => rounded(r, 1),
                Some(_) => return unknown("non-finite max/min ratio"),
            };
            Plane::Computed { max_lx, max_to_min, mean_lx, min_lx, points: s.points, status: "computed" }
        }
    }
}

// A long diagnostic may repeat for every element and requirement in the scene.
struct Buffer(Vec<u8>);

impl Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.0.len().saturating_add(bytes.len()) > 64 << 20 {
            return Err(io::Error::other("JSON report exceeds 64 MiB"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use luxpath_rules::evaluate;

    const DARK: &str = r#"format = "luxpath-scene"
version = 1
[project]
name = "Test"
maintenance_factor = 1
[[point]]
id = "E1"
kind = "exit"
position = [0, 0, 0]
"#;

    #[test]
    fn a_dark_point_has_zero_lux_and_an_unbounded_ratio() {
        let scene = Scene::parse(DARK).unwrap();
        let mut evaluation = evaluate(&scene, &[]).unwrap();
        evaluation.warnings.push("Check \"A\"\non floor 2".into());
        let report: serde_json::Value = serde_json::from_str(&json(&scene, &evaluation).unwrap()).unwrap();
        assert_eq!(report["warnings"], serde_json::json!(evaluation.warnings));
        // With no sources the one point receives 0 lx. There is no finite max/min.
        assert_eq!(
            report["results"][0]["horizontal"],
            serde_json::json!({
                "max_lx": 0.0, "max_to_min": null, "mean_lx": 0.0, "min_lx": 0.0,
                "points": 1, "status": "computed"
            })
        );
    }

    #[test]
    fn non_finite_statistics_cannot_be_verified() {
        let scene = Scene::parse(DARK).unwrap();
        let evaluation = evaluate(&scene, &[]).unwrap();
        let Outcome::Computed(mut stats) = evaluation.results.first().unwrap().horizontal else {
            panic!("a point without light still has statistics")
        };
        stats.mean_lx = f64::INFINITY;
        assert!(matches!(plane(&Outcome::Computed(stats)), Plane::Unknown { .. }));
        stats.mean_lx = 1.0;
        stats.min_lx = f64::MIN_POSITIVE;
        stats.max_lx = 10.0;
        assert!(matches!(plane(&Outcome::Computed(stats)), Plane::Unknown { .. }));
    }

    #[test]
    fn rounding_matches_text_at_ties() {
        assert_eq!(rounded(1.125, 2), Some(1.12));
        assert_eq!(rounded(1.25, 1), Some(1.2));
        assert_eq!(rounded(f64::NAN, 2), None);
    }
}
