use panproto_gat::Name;
use panproto_schema::{Schema, SchemaBuilder};

use super::ImportError;
use super::schema::{SCL_ROOT, constraint, parse_value};

/// One Scala interval with its exact token and numeric interpretation.
#[derive(Clone, Debug, PartialEq)]
pub struct ScalaIntervalView {
    /// Ratio or cents token from the semantic SCL source.
    pub token: String,
    /// Numeric cents interpretation.
    pub cents: f64,
}

/// Typed semantic view of a Scala scale file.
#[derive(Clone, Debug, PartialEq)]
pub struct ScalaScaleView {
    /// Scale description.
    pub description: String,
    /// Ordered intervals, including the period as the final entry.
    pub intervals: Vec<ScalaIntervalView>,
}

fn semantic_lines(bytes: &[u8]) -> Result<Vec<String>, ImportError> {
    let source = std::str::from_utf8(bytes)
        .map_err(|error| ImportError::invalid("Scala SCL", error.to_string()))?;
    Ok(source
        .lines()
        .map(|line| line.split('!').next().unwrap_or("").trim())
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

fn interval_cents(token: &str) -> Result<f64, ImportError> {
    let cents = if let Some((numerator, denominator)) = token.split_once('/') {
        let numerator = numerator.trim().parse::<f64>().map_err(|error| {
            ImportError::invalid(
                "Scala SCL",
                format!("invalid ratio numerator `{numerator}`: {error}"),
            )
        })?;
        let denominator = denominator.trim().parse::<f64>().map_err(|error| {
            ImportError::invalid(
                "Scala SCL",
                format!("invalid ratio denominator `{denominator}`: {error}"),
            )
        })?;
        if numerator <= 0.0 || denominator <= 0.0 {
            return Err(ImportError::invalid(
                "Scala SCL",
                "ratio components must be positive",
            ));
        }
        1200.0 * (numerator / denominator).log2()
    } else if token.contains('.') {
        token.parse::<f64>().map_err(|error| {
            ImportError::invalid(
                "Scala SCL",
                format!("invalid cents value `{token}`: {error}"),
            )
        })?
    } else {
        let ratio = token.parse::<f64>().map_err(|error| {
            ImportError::invalid(
                "Scala SCL",
                format!("invalid integer ratio `{token}`: {error}"),
            )
        })?;
        if ratio <= 0.0 {
            return Err(ImportError::invalid(
                "Scala SCL",
                "integer ratios must be positive",
            ));
        }
        1200.0 * ratio.log2()
    };
    if !cents.is_finite() || cents <= 0.0 {
        return Err(ImportError::invalid(
            "Scala SCL",
            format!("interval `{token}` is not finite and positive"),
        ));
    }
    Ok(cents)
}

fn decode(bytes: &[u8]) -> Result<ScalaScaleView, ImportError> {
    let lines = semantic_lines(bytes)?;
    if lines.len() < 2 {
        return Err(ImportError::invalid(
            "Scala SCL",
            "a scale needs a description and note count",
        ));
    }
    let count = lines[1].parse::<usize>().map_err(|error| {
        ImportError::invalid(
            "Scala SCL",
            format!("invalid note count `{}`: {error}", lines[1]),
        )
    })?;
    if count == 0 {
        return Err(ImportError::invalid(
            "Scala SCL",
            "a scale needs at least one interval",
        ));
    }
    if lines.len() != count + 2 {
        return Err(ImportError::invalid(
            "Scala SCL",
            format!(
                "declared {count} intervals but found {}",
                lines.len().saturating_sub(2)
            ),
        ));
    }
    let intervals: Vec<ScalaIntervalView> = lines[2..]
        .iter()
        .map(|token| {
            Ok(ScalaIntervalView {
                token: token.clone(),
                cents: interval_cents(token)?,
            })
        })
        .collect::<Result<_, ImportError>>()?;
    if intervals
        .windows(2)
        .any(|pair| pair[0].cents >= pair[1].cents)
    {
        return Err(ImportError::invalid(
            "Scala SCL",
            "scale intervals must be strictly increasing",
        ));
    }
    Ok(ScalaScaleView {
        description: lines[0].clone(),
        intervals,
    })
}

/// Parse Scala `.scl` bytes into an ordered tuning schema.
///
/// Both the original interval token and its cents interpretation are stored,
/// so emission preserves ratios while tuning realization remains numeric.
pub fn parse_scl(bytes: &[u8]) -> Result<Schema, ImportError> {
    let view = decode(bytes)?;
    let protocol = neume_core::schema::neume_core_protocol();
    let mut builder = SchemaBuilder::new(&protocol)
        .vertex(SCL_ROOT, "tuning_table", None)?
        .entry(SCL_ROOT)
        .constraint(SCL_ROOT, "format", "scl")
        .constraint(SCL_ROOT, "description", &view.description)
        .constraint(SCL_ROOT, "count", &view.intervals.len().to_string());
    for (index, interval) in view.intervals.iter().enumerate() {
        let id = format!("import.scl.interval.{index}");
        builder = builder.vertex(&id, "tuning_interval", None)?;
        builder = builder.edge(SCL_ROOT, &id, "degree", Some("interval"))?;
        builder = builder
            .constraint(&id, "index", &index.to_string())
            .constraint(&id, "token", &interval.token)
            .constraint(&id, "cents", &interval.cents.to_string());
    }
    builder.build().map_err(ImportError::from)
}

fn interval_vertices(schema: &Schema) -> Result<Vec<&Name>, ImportError> {
    if schema.protocol != "neume_core" || !schema.vertices.contains_key(SCL_ROOT) {
        return Err(ImportError::invalid(
            "Scala SCL",
            "schema is not a Scala tuning import",
        ));
    }
    let mut intervals: Vec<(&Name, usize)> = schema
        .vertices
        .values()
        .filter(|vertex| vertex.kind.as_ref() == "tuning_interval")
        .map(|vertex| {
            let index = parse_value(schema, &vertex.id, "index")?;
            Ok((&vertex.id, index))
        })
        .collect::<Result<_, ImportError>>()?;
    intervals.sort_by_key(|(_, index)| *index);
    Ok(intervals.into_iter().map(|(id, _)| id).collect())
}

/// Recover the typed Scala scale view from an import schema.
///
/// # Errors
///
/// Returns [`ImportError`] when the schema is not a valid Scala import.
pub fn scl_view(schema: &Schema) -> Result<ScalaScaleView, ImportError> {
    let root = Name::from(SCL_ROOT);
    let description = constraint(schema, &root, "description")
        .ok_or_else(|| ImportError::invalid("Scala SCL", "schema lacks a description"))?
        .to_owned();
    let intervals = interval_vertices(schema)?
        .into_iter()
        .map(|vertex| {
            Ok(ScalaIntervalView {
                token: constraint(schema, vertex, "token")
                    .ok_or_else(|| ImportError::invalid("Scala SCL", "interval lacks a token"))?
                    .to_owned(),
                cents: parse_value(schema, vertex, "cents")?,
            })
        })
        .collect::<Result<_, ImportError>>()?;
    Ok(ScalaScaleView {
        description,
        intervals,
    })
}

pub(crate) fn emit_scl(schema: &Schema) -> Result<Vec<u8>, ImportError> {
    let root = Name::from(SCL_ROOT);
    let description = constraint(schema, &root, "description")
        .ok_or_else(|| ImportError::invalid("Scala SCL", "schema lacks a description"))?;
    let vertices = interval_vertices(schema)?;
    let count: usize = parse_value(schema, &root, "count")?;
    if vertices.len() != count {
        return Err(ImportError::invalid(
            "Scala SCL",
            "schema interval count does not match its declaration",
        ));
    }
    let mut output = format!("! generated by neume\n{description}\n{count}\n");
    for vertex in vertices {
        let token = constraint(schema, vertex, "token")
            .ok_or_else(|| ImportError::invalid("Scala SCL", "interval lacks a token"))?;
        output.push_str(token);
        output.push('\n');
    }
    Ok(output.into_bytes())
}

fn tuning_from_schema(schema: &Schema) -> Result<neume_synth::TuningTable, ImportError> {
    let view = scl_view(schema)?;
    let mut values: Vec<f64> = view
        .intervals
        .iter()
        .map(|interval| interval.cents)
        .collect();
    let period = values
        .pop()
        .ok_or_else(|| ImportError::invalid("Scala SCL", "scale has no period"))?;
    let mut cents = Vec::with_capacity(values.len() + 1);
    cents.push(0.0);
    cents.extend(values);
    if cents
        .iter()
        .any(|value| !value.is_finite() || *value < 0.0 || *value >= period)
    {
        return Err(ImportError::invalid(
            "Scala SCL",
            "scale degrees must lie in the half-open tuning period",
        ));
    }
    let mut tuning = neume_synth::TuningTable::from_cents(cents, period);
    view.description.clone_into(&mut tuning.name);
    Ok(tuning)
}

/// Import Scala `.scl` bytes as a soundable KEY-02 [`neume_synth::TuningTable`].
pub fn scl_to_tuning(bytes: &[u8]) -> Result<neume_synth::TuningTable, ImportError> {
    tuning_from_schema(&parse_scl(bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWELVE_EDO: &[u8] = br"
! 12 equal divisions
12-tone equal temperament
12
100.0
200.0
300.0
400.0
500.0
600.0
700.0
800.0
900.0
1000.0
1100.0
2/1
";

    #[test]
    fn scl_import_builds_soundable_twelve_edo() {
        let tuning = scl_to_tuning(TWELVE_EDO).unwrap();
        assert_eq!(tuning.cents.len(), 12);
        assert!((tuning.cents[7] - 700.0).abs() < 1.0e-9);
        assert!((tuning.period_cents - 1200.0).abs() < 1.0e-9);
        assert!((tuning.key_to_hz(69) - 440.0).abs() < f32::EPSILON);
    }

    #[test]
    fn scl_section_law_preserves_semantic_lines() {
        let schema = parse_scl(TWELVE_EDO).unwrap();
        let emitted = emit_scl(&schema).unwrap();
        assert_eq!(
            semantic_lines(&emitted).unwrap(),
            semantic_lines(TWELVE_EDO).unwrap()
        );
    }
}
