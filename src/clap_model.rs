//! Adapter that builds a [`CliModel`] from a live [`clap::Command`] tree.
//!
//! This is how a Rust CLI produces the neutral input: walk
//! `clap::CommandFactory::command()` and map it onto the framework-agnostic
//! model. Auto-injected `--help`/`--version` plumbing is excluded.

use crate::schema::{ArgumentSpec, CliModel, EnvVar, OptionSpec, Sections};
use clap::{Arg, Command};
use std::collections::HashSet;

/// Build a [`CliModel`] from a [`clap::Command`] (typically
/// `Cli::command()` from a `#[derive(Parser)]` type). The command does not
/// need to be built first; adaptation builds a clone so clap's inferred
/// arguments, inherited settings, and generated subcommands are consistent.
///
/// # Panics
///
/// Panics in debug builds if clap's debug assertions reject the command tree
/// while building the clone, such as when arguments or subcommands conflict.
pub fn from_clap(command: &Command) -> CliModel {
    let mut built = command.clone();
    built.build();
    let mut model = from_clap_path(&built, &HashSet::new());

    if built.is_multicall_set() {
        let root_bin_name = built.get_bin_name().unwrap_or_default().to_string();
        normalize_multicall_subcommand_usages(&mut model, &built, &root_bin_name);
    }

    model
}

fn from_clap_path(
    command: &Command,
    inherited_global_envs: &HashSet<(String, String)>,
) -> CliModel {
    let mut options = Vec::new();
    let mut arguments = Vec::new();
    let mut environment = Vec::new();
    let mut environment_names = HashSet::new();
    let mut declared_global_envs = HashSet::new();

    for arg in command
        .get_arguments()
        .filter(|arg| !arg.is_hide_set() && !is_auto_injected(arg))
    {
        let long = arg.get_long().map(|l| format!("--{l}"));
        let short = arg.get_short().map(|c| format!("-{c}"));
        let help = arg.get_help().map(ToString::to_string).unwrap_or_default();
        let long_help = arg
            .get_long_help()
            .map(ToString::to_string)
            .unwrap_or_default();
        // A flag (`SetTrue`, `SetFalse`, `Count`, ...) takes no value. clap
        // still reports a value name for it (derive sets one from the field
        // name), `true`/`false` as possible values, and, once the command is
        // built, an implicit default of `false` or `0`. `--help` shows none
        // of these for a flag, so the model does not carry them either.
        let takes_values = arg.get_action().takes_values();
        let value_name = arg
            .get_value_names()
            .filter(|_| takes_values)
            .and_then(|names| names.first())
            .map(ToString::to_string);
        let default_value = arg
            .get_default_values()
            .first()
            .filter(|_| takes_values)
            .map(|v| v.to_string_lossy().to_string());
        let choices: Vec<String> = if takes_values {
            arg.get_possible_values()
                .into_iter()
                .map(|v| v.get_name().to_string())
                .collect()
        } else {
            Vec::new()
        };
        let required = arg.is_required_set();
        let num_args = arg.get_num_args();

        if let Some(name) = arg
            .get_env()
            .filter(|_| !arg.is_hide_set() && !arg.is_hide_env_set())
        {
            let name = name.to_string_lossy().into_owned();
            let inherited_key = (arg.get_id().as_str().to_string(), name.clone());
            if arg.is_global_set() {
                // Record declarations independently of row de-duplication so
                // a same-name local argument cannot leak the global to children.
                declared_global_envs.insert(inherited_key.clone());
            }
            if (!arg.is_global_set() || !inherited_global_envs.contains(&inherited_key))
                && environment_names.insert(name.clone())
            {
                let option = long
                    .clone()
                    .or_else(|| short.clone())
                    .unwrap_or_else(|| arg.get_id().as_str().to_string());
                environment.push(EnvVar {
                    name: name.clone(),
                    description: help.clone(),
                    option: Some(option),
                    extra: serde_json::Map::new(),
                });
            }
        }

        // A clap arg with neither long nor short form is positional.
        if long.is_none() && short.is_none() {
            arguments.push(ArgumentSpec {
                name: arg.get_id().as_str().to_string(),
                help,
                required,
                default_value,
                choices,
                extra: serde_json::Map::new(),
            });
        } else {
            options.push(OptionSpec {
                name: arg.get_id().as_str().to_string(),
                long,
                short,
                help,
                long_help,
                value_name,
                required,
                default_value,
                choices,
                min_values: num_args.map(|r| r.min_values()),
                max_values: num_args.map(|r| r.max_values()),
                extra: serde_json::Map::new(),
            });
        }
    }

    options.sort_by(|a, b| a.name.cmp(&b.name));
    arguments.sort_by(|a, b| a.name.cmp(&b.name));

    let mut subcommands: Vec<CliModel> = command
        .get_subcommands()
        .filter(|c| !c.is_hide_set())
        // clap has no public generated-subcommand marker. After building, its
        // generated `help` node is identified by its name while the parent
        // has help-subcommand support enabled. An app-defined `help` command
        // must disable that support and is therefore retained.
        .filter(|c| c.get_name() != "help" || command.is_disable_help_subcommand_set())
        .map(|subcommand| {
            let mut inherited = inherited_global_envs.clone();
            inherited.extend(declared_global_envs.iter().cloned());
            from_clap_path(subcommand, &inherited)
        })
        .collect();
    subcommands.sort_by(|a, b| a.name.cmp(&b.name));
    environment.sort_by(|a, b| a.name.cmp(&b.name));

    CliModel {
        name: command.get_name().to_string(),
        version: command.get_version().map(ToString::to_string),
        description: command
            .get_about()
            .map(ToString::to_string)
            .unwrap_or_default(),
        long_description: command
            .get_long_about()
            .map(ToString::to_string)
            .unwrap_or_default(),
        epilogue: command
            .get_after_help()
            .map(ToString::to_string)
            .unwrap_or_default(),
        usage: command.clone().render_usage().to_string(),
        options,
        arguments,
        subcommands,
        sections: Sections {
            environment,
            ..Sections::default()
        },
        see_also: Vec::new(),
        error_catalog: Vec::new(),
        extra: serde_json::Map::new(),
    }
}

fn normalize_multicall_subcommand_usages(
    model: &mut CliModel,
    command: &Command,
    root_bin_name: &str,
) {
    for subcommand in &mut model.subcommands {
        let Some(usage_subcommand) = command
            .get_subcommands()
            .find(|candidate| candidate.get_name() == subcommand.name)
        else {
            continue;
        };
        if usage_subcommand.get_overridden_usage().is_none() {
            subcommand.usage =
                normalize_multicall_subcommand_usage(&subcommand.usage, root_bin_name);
        }
        normalize_multicall_subcommand_usages(subcommand, usage_subcommand, root_bin_name);
    }
}

fn normalize_multicall_subcommand_usage(usage: &str, root_bin_name: &str) -> String {
    let mut lines = usage.lines();
    let first = lines.next().unwrap_or_default();
    let root_prefix = format!("{root_bin_name} ");
    let (first, remove_empty_bin_separator) = if let Some(rest) = first.strip_prefix("Usage:  ") {
        (format!("Usage: {rest}"), true)
    } else if !root_bin_name.is_empty() {
        let prefix = format!("Usage: {root_prefix}");
        if let Some(rest) = first.strip_prefix(&prefix) {
            (format!("Usage: {rest}"), false)
        } else {
            (first.to_string(), false)
        }
    } else {
        (first.to_string(), false)
    };

    std::iter::once(first)
        .chain(lines.map(|line| {
            if remove_empty_bin_separator {
                line.strip_prefix(' ')
                    .map_or_else(|| line.to_string(), str::to_string)
            } else if !root_bin_name.is_empty() {
                let indent_len = line.chars().take_while(|char| *char == ' ').count();
                let (indent, rest) = line.split_at(indent_len);
                rest.strip_prefix(&root_prefix)
                    .map_or_else(|| line.to_string(), |rest| format!("{indent}{rest}"))
            } else {
                line.to_string()
            }
        }))
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_auto_injected(arg: &Arg) -> bool {
    matches!(
        arg.get_action(),
        clap::ArgAction::Help
            | clap::ArgAction::HelpShort
            | clap::ArgAction::HelpLong
            | clap::ArgAction::Version
    )
}
