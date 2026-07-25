//! `neume genres` subcommand.
//!
//! Surfaces the [`neume_genres::GENRES`] registry: list every named
//! genre or print the JSON representation of one specific genre.

use clap::{Args, Subcommand};

use crate::CliError;

/// `neume genres` arguments.
#[derive(Args, Debug)]
pub struct GenresArgs {
    /// Emit machine-readable JSON for list output.
    #[arg(long = "json", global = true)]
    pub json: bool,
    /// What to do with the genre registry.
    #[command(subcommand)]
    pub action: GenresAction,
}

/// The set of `neume genres` actions.
#[derive(Subcommand, Debug)]
pub enum GenresAction {
    /// List every named genre, sorted.
    #[command(after_help = "EXAMPLES:\n  neume genres list\n  neume genres list --json")]
    List,
    /// Print one genre's JSON representation.
    #[command(after_help = "EXAMPLES:\n  neume genres show ambient")]
    Show {
        /// Genre identifier.
        name: String,
    },
    /// Compose a chain of named genres with the certified pushout
    /// algebra and print the resulting JSON.
    #[command(
        after_help = "EXAMPLES:\n  neume genres compose ambient techno\n  neume genres compose ambient techno --name late-night"
    )]
    Compose {
        /// Genre identifiers to compose; order matters under the
        /// `take_right` default conflict policy.
        names: Vec<String>,
        /// Optional name for the composed result; default is
        /// `"<a> + <b> + <c>"`.
        #[arg(short = 'n', long = "name")]
        result_name: Option<String>,
        /// Optional conflict-policy name (`take_left`, `take_right`,
        /// `mean_numeric`, `min_numeric`, `max_numeric`, `error`).
        #[arg(short = 'p', long = "policy")]
        policy: Option<String>,
    },
}

/// Run the `genres` subcommand, writing its output to stdout.
pub fn run(args: &GenresArgs) -> Result<(), CliError> {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    run_into(args, &mut lock)
}

/// Run the `genres` subcommand, writing its output to `out`. The
/// caller chooses the sink so unit tests can capture exact bytes
/// without shelling out to the binary.
pub fn run_into<W: std::io::Write>(args: &GenresArgs, out: &mut W) -> Result<(), CliError> {
    match &args.action {
        GenresAction::List => {
            let names = neume_genres::list_genres();
            if args.json {
                writeln!(out, "{}", serde_json::to_string_pretty(&names)?)?;
            } else {
                for name in names {
                    writeln!(out, "{name}")?;
                }
            }
        }
        GenresAction::Show { name } => {
            let genre = neume_genres::genre(name)
                .ok_or_else(|| CliError::UnknownGenre { name: name.clone() })?;
            let json = serde_json::to_string_pretty(&genre)?;
            writeln!(out, "{json}")?;
        }
        GenresAction::Compose {
            names,
            result_name,
            policy,
        } => {
            if names.is_empty() {
                return Err(CliError::ComposeRequiresNames);
            }
            let refs: Vec<&str> = names.iter().map(String::as_str).collect();
            let composed =
                neume_genres::compose_genres(&refs, result_name.as_deref(), policy.as_deref())?;
            let json = serde_json::to_string_pretty(&composed)?;
            writeln!(out, "{json}")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn capture(args: &GenresArgs) -> (Result<(), CliError>, String) {
        let mut buf: Cursor<Vec<u8>> = Cursor::new(Vec::new());
        let r = run_into(args, &mut buf);
        let s = String::from_utf8(buf.into_inner()).expect("utf-8");
        (r, s)
    }

    #[test]
    fn list_prints_known_genre_names() {
        let (r, s) = capture(&GenresArgs {
            json: false,
            action: GenresAction::List,
        });
        r.expect("list ok");
        assert!(s.contains("western_12tet"), "{s}");
        assert!(s.contains("ambient"), "{s}");
    }

    #[test]
    fn show_known_genre_prints_json_with_name_field() {
        let (r, s) = capture(&GenresArgs {
            json: false,
            action: GenresAction::Show {
                name: "spectral".to_owned(),
            },
        });
        r.expect("show ok");
        assert!(s.contains("\"name\": \"spectral\""), "{s}");
    }

    #[test]
    fn show_unknown_genre_returns_typed_error() {
        let (r, _s) = capture(&GenresArgs {
            json: false,
            action: GenresAction::Show {
                name: "nope".to_owned(),
            },
        });
        match r {
            Err(CliError::UnknownGenre { name }) => assert_eq!(name, "nope"),
            other => panic!("expected UnknownGenre, got {other:?}"),
        }
    }

    #[test]
    fn compose_empty_returns_typed_error() {
        let (r, _s) = capture(&GenresArgs {
            json: false,
            action: GenresAction::Compose {
                names: vec![],
                result_name: None,
                policy: None,
            },
        });
        assert!(matches!(r, Err(CliError::ComposeRequiresNames)));
    }

    #[test]
    fn compose_two_genres_produces_pushout_with_combined_name() {
        let (r, s) = capture(&GenresArgs {
            json: false,
            action: GenresAction::Compose {
                names: vec!["ambient".to_owned(), "techno".to_owned()],
                result_name: None,
                policy: None,
            },
        });
        r.expect("compose ok");
        assert!(s.contains("\"name\": \"ambient + techno\""), "{s}");
    }

    #[test]
    fn compose_with_custom_name_uses_it() {
        let (r, s) = capture(&GenresArgs {
            json: false,
            action: GenresAction::Compose {
                names: vec!["ambient".to_owned(), "techno".to_owned()],
                result_name: Some("dub".to_owned()),
                policy: None,
            },
        });
        r.expect("compose ok");
        assert!(s.contains("\"name\": \"dub\""), "{s}");
    }

    #[test]
    fn list_json_is_a_sorted_string_array() {
        let (r, s) = capture(&GenresArgs {
            json: true,
            action: GenresAction::List,
        });
        r.expect("list json ok");
        let names: Vec<String> = serde_json::from_str(&s).unwrap();
        assert!(!names.is_empty());
        assert!(names.windows(2).all(|pair| pair[0] <= pair[1]));
    }
}
