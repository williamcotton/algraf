// --- Signature help (spec §21.15) -------------------------------------------

use crate::call_site::{call_site, CallSite};
use algraf_semantics::registry;
use lsp_types::{ParameterInformation, ParameterLabel, SignatureHelp, SignatureInformation};

use crate::completion::markup;

pub fn signature_help_at(text: &str, offset: usize) -> Option<SignatureHelp> {
    let site = call_site(text, offset)?;
    let params = signature_params(&site)?;
    let active = match &site.key {
        Some(key) => params.iter().position(|p| *p == key),
        None if !params.is_empty() => Some(site.index.min(params.len() - 1)),
        None => None,
    };
    Some(build_signature(
        &site,
        &params,
        active.map(|index| index as u32),
    ))
}

/// The ordered parameter names for a call, drawn from the registry and the
/// declaration metadata that also drives completion (spec §13.8–13.9).
fn signature_params(site: &CallSite) -> Option<Vec<&'static str>> {
    let name = site.name.as_str();
    if site.derive {
        algraf_semantics::discovery::derive_stat(name)?;
        let mut inputs = match name {
            "Bin" => vec!["value"],
            "Smooth" => vec!["x", "y"],
            _ => Vec::new(),
        };
        inputs.extend(registry::declaration_arg_names(name));
        return Some(inputs);
    }
    if name == "Split" && !site.split {
        return None;
    }
    if let Some(geometry) = registry::geometry(name) {
        let mut params: Vec<&'static str> = geometry.prop_names().collect();
        params.push("style");
        // Declarative interactions (spec §14.25) on supported geometries.
        if registry::supports_interaction(geometry.kind) {
            params.extend(registry::INTERACTION_PROPS.iter().copied());
        }
        return Some(params);
    }
    match name {
        "Algraf" => Some(registry::declaration_arg_names(name).to_vec()),
        "Chart" => Some(registry::CHART_ARGS.to_vec()),
        "Scale" | "Guide" | "Theme" | "Layout" | "Glyph" | "Style" | "Stop" => {
            Some(registry::declaration_arg_names(name).to_vec())
        }
        "On" => Some(registry::EVENT_EMITTER_ARGS.to_vec()),
        "Bin" | "Smooth" | "StepVertices" | "JitterPoints" | "VectorEndpoints" | "CurveSample"
        | "Bin2D" | "HexBin" | "ContourLines" | "ContourBands" | "Density2D"
        | "Density2DContours" | "Density2DBands" | "Distinct" | "Partition" | "Split" | "Ecdf"
        | "Qq" | "Summary" | "SummaryBin" | "Cut" | "Summary2D" | "SummaryHex"
        | "IntervalSegments" | "IntervalRects" | "IntervalMiddles" | "Simplify" | "SpatialJoin" => {
            Some(registry::declaration_arg_names(name).to_vec())
        }
        _ => None,
    }
}

fn build_signature(
    site: &CallSite,
    params: &[&str],
    active_parameter: Option<u32>,
) -> SignatureHelp {
    let name = &site.name;
    let mut label = format!("{name}(");
    let mut parameters = Vec::new();
    for (i, param) in params.iter().enumerate() {
        if i > 0 {
            label.push_str(", ");
        }
        let start = label.chars().map(char::len_utf16).sum::<usize>() as u32;
        label.push_str(param);
        let end = label.chars().map(char::len_utf16).sum::<usize>() as u32;
        parameters.push(ParameterInformation {
            label: ParameterLabel::LabelOffsets([start, end]),
            documentation: Some(markup(match (site.split, *param) {
                (true, "x" | "y") => "Split on this axis. Specify exactly one of x and y.",
                (true, "weight") => "Numeric column summed within each parent.",
                _ => registry::property_doc(param),
            })),
        });
    }
    label.push(')');

    SignatureHelp {
        signatures: vec![SignatureInformation {
            label,
            documentation: None,
            parameters: Some(parameters),
            active_parameter,
        }],
        active_signature: Some(0),
        active_parameter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn help(source: &str) -> SignatureHelp {
        signature_help_at(source, source.len()).expect("signature help")
    }

    #[test]
    fn geometry_signature_lists_registry_properties() {
        let sig = help("Chart(data: \"p.csv\") {\n  Space(x * y) {\n    Point(");
        let info = &sig.signatures[0];
        assert!(info.label.starts_with("Point("));
        assert!(info.label.contains("fill"));
        // The first argument is active before any comma.
        assert_eq!(sig.active_parameter, Some(0));
    }

    #[test]
    fn on_signature_lists_event_emitter_arguments() {
        let sig = help("Chart(data: \"p.csv\") {\n  Space(x * y) {\n    Point()\n    On(");
        let info = &sig.signatures[0];
        assert_eq!(info.label, "On(event, emit)");
        assert_eq!(sig.active_parameter, Some(0));
    }

    #[test]
    fn active_parameter_advances_past_commas() {
        let sig = help("Chart(data: \"p.csv\") {\n  Space(x * y) {\n    Point(fill: x, ");
        assert_eq!(sig.active_parameter, Some(1));
    }

    #[test]
    fn unknown_call_has_no_signature() {
        assert!(signature_help_at("Nope(", 5).is_none());
    }
}

#[cfg(test)]
mod cursor_tests {
    use super::*;
    #[test]
    fn call_roles_and_incomplete_arguments() {
        for (prefix, active) in [
            (
                r#"Chart(title: "🍏,x") { Derive u from data = Partition(steps: [Split(x: team, weight: "#,
                "weight",
            ),
            ("Derive u = Partition(steps: [Split(weight: mass, y: ", "y"),
            ("Derive u = Smooth(`a,b`, y, method: ", "method"),
            ("Derive u = Bin(", "value"),
            ("Derive u = Smooth((x), ", "y"),
            (r#"Scale(domain: [0, 1], axis: "#, "axis"),
            ("Point(size: ", "size"),
        ] {
            let h = signature_help_at(prefix, prefix.len()).unwrap();
            let info = &h.signatures[0];
            let param = &info.parameters.as_ref().unwrap()
                [h.active_parameter.unwrap_or_else(|| panic!("{prefix}")) as usize];
            let ParameterLabel::LabelOffsets([a, b]) = param.label else {
                panic!("range")
            };
            assert_eq!(&info.label[a as usize..b as usize], active, "{prefix}");
            assert_eq!(info.active_parameter, h.active_parameter);
        }
        for (call, expected) in [("Smooth(", true), ("Derive t = Smooth(", false)] {
            let help = signature_help_at(call, call.len()).unwrap();
            assert_eq!(help.signatures[0].label.contains("fill"), expected);
        }
        assert_eq!(
            signature_help_at("Point(bogus: ", 13)
                .unwrap()
                .active_parameter,
            None
        );
        assert!(signature_help_at("Derive x = Split(", 17).is_none());
        assert!(signature_help_at("🍎", 1).is_none());
    }
}
