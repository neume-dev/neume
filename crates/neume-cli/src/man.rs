//! Runtime manual-page generation for the complete command tree.

use std::path::{Path, PathBuf};

use clap::{Args, CommandFactory};

use crate::{Cli, CliError};

/// Arguments for `neume man`.
#[derive(Args, Debug)]
pub struct ManArgs {
    /// Directory in which to write generated `.1` pages.
    #[arg(long, default_value = ".")]
    pub dir: PathBuf,
}

/// Generate a manual page for the root and every nested subcommand.
pub fn run(args: &ManArgs) -> Result<(), CliError> {
    std::fs::create_dir_all(&args.dir)?;
    let command = Cli::command();
    render_page(&command, &args.dir.join("neume.1"))?;
    for subcommand in command
        .get_subcommands()
        .filter(|command| !command.is_hide_set())
    {
        render_tree(
            subcommand,
            &args.dir,
            &mut vec![subcommand.get_name().to_owned()],
        )?;
    }
    Ok(())
}

fn render_tree(
    command: &clap::Command,
    dir: &Path,
    path: &mut Vec<String>,
) -> Result<(), CliError> {
    let filename = format!("neume-{}.1", path.join("-"));
    render_page(command, &dir.join(filename))?;
    for child in command
        .get_subcommands()
        .filter(|command| !command.is_hide_set())
    {
        path.push(child.get_name().to_owned());
        render_tree(child, dir, path)?;
        path.pop();
    }
    Ok(())
}

fn render_page(command: &clap::Command, path: &Path) -> Result<(), CliError> {
    let mut rendered = Vec::new();
    clap_mangen::Man::new(command.clone()).render(&mut rendered)?;
    let rendered =
        String::from_utf8(rendered).map_err(|error| std::io::Error::other(error.to_string()))?;
    let title_start = rendered
        .find(".TH ")
        .ok_or_else(|| std::io::Error::other("generated man page has no .TH title"))?;
    let title_end = rendered[title_start..]
        .find('\n')
        .map_or(rendered.len(), |offset| title_start + offset + 1);

    // `roff` prepends an apostrophe-compatibility definition. Manual pages
    // conventionally begin with their TH request, so retain that definition
    // immediately after the title rather than dropping it.
    let mut page = String::with_capacity(rendered.len());
    page.push_str(&rendered[title_start..title_end]);
    page.push_str(&rendered[..title_start]);
    page.push_str(&rendered[title_end..]);
    std::fs::write(path, page)?;
    Ok(())
}
