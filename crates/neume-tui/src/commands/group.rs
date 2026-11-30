//! `:group` family of commands: VCA / submix bus management at runtime.
//!
//! These commands forward to [`neume_live::LiveRuntime::add_group`] etc.
//! through the [`Command`] enum, so the audio thread adopts the change
//! on its next block. The TUI mirrors each mutation into its local
//! `Session` snapshot so the mixer pane shows the new state without
//! waiting for the audio thread to acknowledge.

use std::sync::Arc;

use anyhow::{anyhow, bail};
use neume_live::session::Group;

use neume_app::actions::ActionId;

use crate::bridge::live::Command;
use crate::commands::registry::{CommandContext, CommandRegistry};

/// Install every group-management command into `r`.
pub fn install(r: &mut CommandRegistry) {
    r.register_action(ActionId::Group, Arc::new(group_dispatch));
    r.register_action(ActionId::Groups, Arc::new(groups_list));
}

fn group_dispatch(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    let sub = args
        .first()
        .ok_or_else(|| anyhow!("usage: :group <new|vol|pan|mute|solo|rm> ..."))?
        .as_str();
    match sub {
        "new" => group_new(ctx, &args[1..]),
        "vol" | "volume" => group_set(ctx, &args[1..], |idx, db| Command::SetGroupVolume {
            index: idx,
            db,
        }),
        "pan" => group_set(ctx, &args[1..], |idx, pan| Command::SetGroupPan {
            index: idx,
            pan,
        }),
        "mute" => group_toggle(ctx, &args[1..], |idx| Command::ToggleGroupMute {
            index: idx,
        }),
        "solo" => group_toggle(ctx, &args[1..], |idx| Command::ToggleGroupSolo {
            index: idx,
        }),
        "rm" | "remove" => group_remove(ctx, &args[1..]),
        other => bail!("unknown :group subcommand `{other}`"),
    }
}

fn group_new(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    if args.len() < 2 {
        bail!("usage: :group new <name> <m1,m2,...> [submix]");
    }
    let name = args[0].clone();
    let members: Vec<String> = args[1]
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    if members.is_empty() {
        bail!("group `{name}` must have at least one member");
    }
    let submix = args.get(2).map(String::as_str) == Some("submix");
    let group = if submix {
        Group::submix(name.clone(), members.clone())
    } else {
        Group::vca(name.clone(), members.clone())
    };
    // The snapshot session is shared by `Arc`, so the audio thread's
    // next telemetry refresh is what carries the new group into the
    // UI. Just forward the command here.
    ctx.app.push_command(Command::AddGroup { group });
    ctx.app.snapshot.push_message(
        format!("group `{name}` added ({} members)", members.len()),
        false,
    );
    Ok(())
}

fn group_set(
    ctx: &mut CommandContext<'_>,
    args: &[String],
    build: impl Fn(usize, f32) -> Command,
) -> Result<(), anyhow::Error> {
    if args.len() < 2 {
        bail!("usage: :group <vol|pan> <name> <value>");
    }
    let idx = group_index(ctx, &args[0])?;
    let value: f32 = args[1].parse().map_err(|e| anyhow!("value parse: {e}"))?;
    ctx.app.push_command(build(idx, value));
    Ok(())
}

fn group_toggle(
    ctx: &mut CommandContext<'_>,
    args: &[String],
    build: impl Fn(usize) -> Command,
) -> Result<(), anyhow::Error> {
    let name = args
        .first()
        .ok_or_else(|| anyhow!("usage: :group <mute|solo> <name>"))?;
    let idx = group_index(ctx, name)?;
    ctx.app.push_command(build(idx));
    Ok(())
}

fn group_remove(ctx: &mut CommandContext<'_>, args: &[String]) -> Result<(), anyhow::Error> {
    let name = args
        .first()
        .ok_or_else(|| anyhow!("usage: :group rm <name>"))?;
    let idx = group_index(ctx, name)?;
    ctx.app.push_command(Command::RemoveGroup { index: idx });
    Ok(())
}

fn group_index(ctx: &CommandContext<'_>, name: &str) -> Result<usize, anyhow::Error> {
    let s = ctx
        .app
        .snapshot
        .session
        .as_ref()
        .ok_or_else(|| anyhow!("no session loaded"))?;
    s.group_index_by_name(name)
        .ok_or_else(|| anyhow!("no group named `{name}`"))
}

fn groups_list(ctx: &mut CommandContext<'_>, _args: &[String]) -> Result<(), anyhow::Error> {
    let lines: Vec<String> = {
        let s = ctx
            .app
            .snapshot
            .session
            .as_ref()
            .ok_or_else(|| anyhow!("no session loaded"))?;
        if s.groups.is_empty() {
            ctx.app.snapshot.push_message("no groups", false);
            return Ok(());
        }
        s.groups
            .iter()
            .map(|g| {
                let kind = if g.submix { "submix" } else { "vca" };
                format!(
                    "{kind} `{}` [{}] vol={:.1}dB pan={:.2}{}{}",
                    g.name,
                    g.members.join(", "),
                    g.volume_db,
                    g.pan,
                    if g.mute { " mute" } else { "" },
                    if g.solo { " solo" } else { "" },
                )
            })
            .collect()
    };
    for line in lines {
        ctx.app.snapshot.push_message(line, false);
    }
    Ok(())
}
