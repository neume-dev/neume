//! Generalized architecture and concrete structural queries.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;

use anyhow::{anyhow, bail};
use neume_olog::{
    ArchitectureQuery, architecture_olog, architecture_query_path, competing_analysis_regions,
    explain_doubling, introducing_transform, operation_packages, realizing_entities,
};
use neume_realize::{RealizationRequest, RealizationResult};
use neume_structure::{AnalysisOverlay, EntityId};
use serde::de::DeserializeOwned;

use neume_app::actions::ActionId;

use crate::commands::registry::CommandRegistry;

/// Install the `:olog` inspection command.
pub fn install(registry: &mut CommandRegistry) {
    registry.register_action(
        ActionId::Olog,
        Arc::new(|context, args| {
            let rendered = render(args)?;
            context.app.snapshot.popup = Some(format!("structural olog\n\n{rendered}"));
            context
                .app
                .snapshot
                .push_message("structural olog: see popup", false);
            Ok(())
        }),
    );
}

fn render(args: &[String]) -> Result<String, anyhow::Error> {
    let action = args.first().map_or("concepts", String::as_str);
    match action {
        "concepts" => render_concepts(),
        "path" => render_path(&args[1..]),
        "realizes" => render_realizes(&args[1..]),
        "introduced-by" => render_introduced_by(&args[1..]),
        "competing-analyses" => render_competing_analyses(&args[1..]),
        "doubling" => render_doubling(&args[1..]),
        "package" => render_package(&args[1..]),
        other => bail!(
            "unknown :olog action `{other}`; expected concepts|path|realizes|introduced-by|competing-analyses|doubling|package"
        ),
    }
}

fn render_concepts() -> Result<String, anyhow::Error> {
    let olog = architecture_olog().map_err(|error| anyhow!(error))?;
    let mut concepts = olog
        .concepts()
        .map(|vertex| vertex.id.as_str().to_owned())
        .collect::<Vec<_>>();
    concepts.sort();
    Ok(concepts.join("\n"))
}

fn render_path(args: &[String]) -> Result<String, anyhow::Error> {
    let olog = architecture_olog().map_err(|error| anyhow!(error))?;
    let path = match args {
        [named] => architecture_query_path(&olog, named_query(named)?),
        [source, target] => olog.shortest_directed_path(source, target),
        _ => bail!("usage: :olog path QUERY or :olog path FROM TO"),
    };
    Ok(path.map_or_else(
        || "no directed path".to_owned(),
        |path| {
            let mut rendered = String::new();
            for (index, name) in path.iter().enumerate() {
                if index > 0 {
                    rendered.push_str("\n→ ");
                }
                rendered.push_str(name.as_str());
            }
            rendered
        },
    ))
}

fn named_query(name: &str) -> Result<ArchitectureQuery, anyhow::Error> {
    match name {
        "context-to-model" => Ok(ArchitectureQuery::ContextToModel),
        "analysis-to-provenance" => Ok(ArchitectureQuery::AnalysisToProvenance),
        "transform-step-to-package" => Ok(ArchitectureQuery::TransformStepToPackage),
        "realization-to-correspondence" => Ok(ArchitectureQuery::RealizationToCorrespondence),
        "realization-to-provenance" => Ok(ArchitectureQuery::RealizationToProvenance),
        "registry-to-package" => Ok(ArchitectureQuery::RegistryToPackage),
        _ => bail!("unknown architecture query `{name}`"),
    }
}

fn render_realizes(args: &[String]) -> Result<String, anyhow::Error> {
    let [result_path, source] = args else {
        bail!("usage: :olog realizes RESULT.json SOURCE_ENTITY");
    };
    let result: RealizationResult = read_json(result_path)?;
    let source = parse_entity(source)?;
    Ok(realizing_entities(&result, source)
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n"))
}

fn render_introduced_by(args: &[String]) -> Result<String, anyhow::Error> {
    let [result_path, concrete] = args else {
        bail!("usage: :olog introduced-by RESULT.json CONCRETE_ENTITY");
    };
    let result: RealizationResult = read_json(result_path)?;
    let concrete = parse_entity(concrete)?;
    let Some(trace) = introducing_transform(&result, concrete) else {
        return Ok("no introducing transform".to_owned());
    };
    Ok(format!(
        "step={}\npackage={}@{}\ninputs={:?}\noutputs={:?}",
        trace.id(),
        trace.package().key(),
        trace.package().version(),
        trace.input_entities(),
        trace.output_entities()
    ))
}

fn render_competing_analyses(args: &[String]) -> Result<String, anyhow::Error> {
    if args.is_empty() {
        bail!("usage: :olog competing-analyses OVERLAY.json...");
    }
    let overlays = args
        .iter()
        .map(read_json)
        .collect::<Result<Vec<AnalysisOverlay>, _>>()?;
    let mut out = String::new();
    for competing in competing_analysis_regions(&overlays) {
        let _ = writeln!(out, "region {}", competing.region_id());
        for analysis in competing.analyses() {
            let _ = writeln!(
                out,
                "  {} {} package={}@{}",
                analysis.id(),
                analysis.kind().as_str(),
                analysis.provenance().package().key(),
                analysis.provenance().package().version()
            );
        }
    }
    Ok(out)
}

fn render_doubling(args: &[String]) -> Result<String, anyhow::Error> {
    let [request_path, result_path, source] = args else {
        bail!("usage: :olog doubling REQUEST.json RESULT.json SOURCE_ENTITY");
    };
    let request: RealizationRequest = read_json(request_path)?;
    let result: RealizationResult = read_json(result_path)?;
    let source = parse_entity(source)?;
    let Some(explanation) = explain_doubling(&request, &result, source)? else {
        return Ok("source is not doubled".to_owned());
    };
    let mut out = format!(
        "source={}\ntargets={:?}\npackage={}@{} operation={}\n",
        explanation.source(),
        explanation.targets(),
        explanation.provenance().package().key(),
        explanation.provenance().package().version(),
        explanation.provenance().operation().as_str()
    );
    for constraint in explanation.policy().hard_constraints() {
        let _ = writeln!(out, "hard {}", constraint.kind().as_str());
    }
    for term in explanation.policy().soft_terms() {
        let weight = term.weight();
        let _ = writeln!(
            out,
            "soft {} weight={}/{}",
            term.kind().as_str(),
            weight.numerator(),
            weight.denominator()
        );
    }
    for derivation in explanation.derivations() {
        let _ = writeln!(
            out,
            "derivation={} transform-step={}",
            derivation.id(),
            derivation.trace().id()
        );
    }
    Ok(out)
}

fn render_package(args: &[String]) -> Result<String, anyhow::Error> {
    let [result_path, operation] = args else {
        bail!("usage: :olog package RESULT.json OPERATION");
    };
    let result: RealizationResult = read_json(result_path)?;
    Ok(operation_packages(&result, operation)
        .iter()
        .map(|package| format!("{}@{}", package.key(), package.version()))
        .collect::<Vec<_>>()
        .join("\n"))
}

fn parse_entity(value: &str) -> Result<EntityId, anyhow::Error> {
    value
        .parse()
        .map_err(|error| anyhow!("invalid entity identity `{value}`: {error}"))
}

fn read_json<T: DeserializeOwned>(path: impl AsRef<Path>) -> Result<T, anyhow::Error> {
    let path = path.as_ref();
    let source = std::fs::read_to_string(path)
        .map_err(|error| anyhow!("could not read {}: {error}", path.display()))?;
    serde_json::from_str(&source)
        .map_err(|error| anyhow!("could not decode {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{App, commands::registry::CommandContext};

    #[test]
    fn default_registry_exposes_architecture_paths_in_a_popup() {
        let registry = CommandRegistry::with_defaults();
        assert!(registry.contains("olog"));
        let mut app = App::new();
        registry
            .dispatch(
                "olog path realization-to-provenance",
                &mut CommandContext { app: &mut app },
            )
            .unwrap();
        let popup = app.snapshot.popup.unwrap();
        assert!(popup.contains("realization_result"));
        assert!(popup.contains("structural_provenance"));
    }

    #[test]
    fn every_concrete_query_has_a_typed_usage_error() {
        for command in [
            "olog realizes",
            "olog introduced-by",
            "olog competing-analyses",
            "olog doubling",
            "olog package",
        ] {
            let registry = CommandRegistry::with_defaults();
            let mut app = App::new();
            let error = registry
                .dispatch(command, &mut CommandContext { app: &mut app })
                .unwrap_err();
            assert!(error.to_string().starts_with("usage: :olog"));
        }
    }
}
