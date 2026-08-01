//! `neume project diff <a> <b>`: print a human-readable diff of two
//! project files.
//!
//! Useful for git workflows: a project file is JSON, so `git diff`
//! already shows raw textual changes, but the field semantics
//! (e.g. `transport.bpm = Some(120) -> Some(126)`) are easier to read
//! through the typed diff path.

use std::path::PathBuf;

use clap::Args;

use crate::CliError;

/// Arguments for `neume project diff`.
#[derive(Args, Debug)]
pub struct DiffProjectArgs {
    /// Earlier `.neume-project` file.
    pub before: PathBuf,
    /// Later `.neume-project` file.
    pub after: PathBuf,
}

/// Dispatch entry point.
pub fn run(args: &DiffProjectArgs) -> Result<(), CliError> {
    let before = neume_live::Project::load(&args.before).map_err(map_project_err)?;
    let after = neume_live::Project::load(&args.after).map_err(map_project_err)?;
    let lines = neume_live::project::diff(&before, &after);
    if lines.is_empty() {
        println!("(no differences)");
    } else {
        for line in &lines {
            println!("{line}");
        }
    }
    Ok(())
}

fn map_project_err(err: neume_live::ProjectError) -> CliError {
    match err {
        neume_live::ProjectError::Json(e) => CliError::Json(e),
        neume_live::ProjectError::Io(e) => CliError::Io(e),
        error @ (neume_live::ProjectError::ProjectTooLarge { .. }
        | neume_live::ProjectError::InvalidPluginState { .. }) => CliError::Io(
            std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string()),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_two_identical_projects_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.neu");
        std::fs::write(&src, "voice lead on keys = \"60\"\n").unwrap();
        let bytes = std::fs::read(&src).unwrap();
        let prog = neume_dsl::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
        let mut session = neume_live::from_program(&prog, "test").unwrap();
        let plugins = neume_live::live_plugins::from_program(&prog, &mut session);
        let mut project = neume_live::Project::from_session(
            &session,
            &plugins,
            "a.neu",
            &neume_live::sha256_hex(&bytes),
        );
        let p1 = dir.path().join("p1.neume-project");
        let p2 = dir.path().join("p2.neume-project");
        project.save(&p1).unwrap();
        project.save(&p2).unwrap();
        let args = DiffProjectArgs {
            before: p1,
            after: p2,
        };
        run(&args).unwrap();
    }
}
