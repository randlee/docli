//! Acceptance tests for [`docli::from_clap`] (sprint a.4).

use clap::{Arg, ArgAction, Command};
use docli::from_clap;

fn option<'a>(model: &'a docli::CliModel, name: &str) -> &'a docli::OptionSpec {
    model
        .options
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("option {name:?} not found"))
}

fn argument<'a>(model: &'a docli::CliModel, name: &str) -> &'a docli::ArgumentSpec {
    model
        .arguments
        .iter()
        .find(|a| a.name == name)
        .unwrap_or_else(|| panic!("argument {name:?} not found"))
}

fn help_usage(mut command: Command, argv: &[&str]) -> String {
    let error = command
        .try_get_matches_from_mut(argv.iter().copied())
        .expect_err("--help exits with clap's rendered help");
    assert_eq!(error.kind(), clap::error::ErrorKind::DisplayHelp);

    let help = error.to_string();
    let mut lines = help.lines();
    let first = lines
        .find(|line| line.starts_with("Usage:"))
        .expect("help contains a Usage line");
    let mut usage = vec![first];
    for line in lines {
        if line.is_empty() || !line.starts_with(' ') {
            break;
        }
        usage.push(line);
    }
    usage.join("\n")
}

fn assert_usage_matches_help(command: Command, argv: &[&str], path: &[&str]) {
    let model = from_clap(&command);
    let mut built = command.clone();
    built.build();
    assert_eq!(model, from_clap(&built), "built and unbuilt model differ");
    let mut command_model = &model;
    for name in path {
        command_model = command_model
            .subcommands
            .iter()
            .find(|subcommand| subcommand.name == *name)
            .unwrap_or_else(|| panic!("model subcommand {name:?} not found"));
    }
    assert_eq!(command_model.usage, help_usage(command, argv));
}

#[test]
fn value_parser_yields_choices_on_option() {
    let cmd = Command::new("app").arg(
        Arg::new("format")
            .long("format")
            .value_parser(["json", "yaml"]),
    );
    let model = from_clap(&cmd);
    assert_eq!(option(&model, "format").choices, ["json", "yaml"]);
}

#[test]
fn num_args_yields_min_and_max_values() {
    let cmd = Command::new("app").arg(Arg::new("n").long("n").num_args(2..=3));
    let model = from_clap(&cmd);
    let n = option(&model, "n");
    assert_eq!(n.min_values, Some(2));
    assert_eq!(n.max_values, Some(3));
}

#[test]
fn value_name_maps_from_first_get_value_names_entry() {
    let cmd = Command::new("app").arg(Arg::new("output").long("output").value_name("PATH"));
    let model = from_clap(&cmd);
    assert_eq!(option(&model, "output").value_name.as_deref(), Some("PATH"));
}

#[test]
fn long_help_maps_to_option_long_help() {
    let cmd = Command::new("app").arg(Arg::new("verbose").long("verbose").long_help("more detail"));
    let model = from_clap(&cmd);
    assert_eq!(option(&model, "verbose").long_help, "more detail");
}

#[test]
fn value_parser_yields_choices_on_positional_argument() {
    let cmd = Command::new("app").arg(Arg::new("mode").value_parser(["a", "b"]));
    let model = from_clap(&cmd);
    assert_eq!(argument(&model, "mode").choices, ["a", "b"]);
}

#[test]
fn long_about_and_after_help_map_to_command_fields() {
    let cmd = Command::new("demo").long_about("long").after_help("bye");
    let model = from_clap(&cmd);
    assert_eq!(model.long_description, "long");
    assert_eq!(model.epilogue, "bye");
}

#[test]
fn excludes_auto_injected_help_and_version() {
    let cmd = Command::new("demo");
    let model = from_clap(&cmd);
    assert!(
        model
            .options
            .iter()
            .all(|o| o.name != "help" && o.name != "version"),
        "help/version must not appear as options: {:?}",
        model.options
    );
    assert!(
        model
            .arguments
            .iter()
            .all(|a| a.name != "help" && a.name != "version"),
        "help/version must not appear as arguments: {:?}",
        model.arguments
    );
}

#[test]
fn subcommand_usage_contains_parent_path() {
    let cmd = Command::new("demo").subcommand(Command::new("run"));
    let model = from_clap(&cmd);
    let run = model
        .subcommands
        .iter()
        .find(|s| s.name == "run")
        .expect("subcommand run");
    assert!(
        run.usage.contains("demo run"),
        "usage {:?} should contain demo run",
        run.usage
    );
}

#[test]
fn minimal_command_maps_name() {
    let cmd = Command::new("test");
    let model = from_clap(&cmd);
    assert_eq!(model.name, "test");
}

#[test]
fn flag_without_a_value_has_no_value_name_default_or_choices() {
    use clap::{ArgAction, CommandFactory, Parser};

    #[derive(Parser)]
    #[command(name = "demo")]
    struct Demo {
        /// Print JSON.
        #[arg(long)]
        json: bool,
        /// More output.
        #[arg(short, long, action = ArgAction::Count)]
        verbose: u8,
        /// Turn colour off.
        #[arg(long = "no-color", action = ArgAction::SetFalse)]
        color: bool,
    }

    // Unbuilt, as `Demo::command()` returns it, and built, as clap has it when
    // it prints help: `build` is what adds the implicit `false` and `0` defaults.
    let unbuilt = Demo::command();
    let mut built = Demo::command();
    built.build();

    for (state, command) in [("unbuilt", &unbuilt), ("built", &built)] {
        let model = from_clap(command);
        for name in ["json", "verbose", "color"] {
            let flag = option(&model, name);
            assert_eq!(flag.value_name, None, "{state} {name} value_name");
            assert_eq!(flag.default_value, None, "{state} {name} default_value");
            assert!(flag.choices.is_empty(), "{state} {name} choices");
        }
    }
}

#[test]
fn option_with_a_value_keeps_value_name_default_and_choices() {
    let mut cmd = Command::new("app").arg(
        Arg::new("format")
            .long("format")
            .value_name("FMT")
            .default_value("json")
            .value_parser(["json", "yaml"]),
    );
    cmd.build();
    let model = from_clap(&cmd);
    let format = option(&model, "format");
    assert_eq!(format.value_name.as_deref(), Some("FMT"));
    assert_eq!(format.default_value.as_deref(), Some("json"));
    assert_eq!(format.choices, ["json", "yaml"]);
}

#[test]
fn derived_global_flag_model_is_equal_before_and_after_build() {
    use clap::{CommandFactory, Parser, Subcommand};

    #[derive(Parser)]
    #[command(name = "alpha", version = "1")]
    struct Cli {
        #[arg(long, global = true)]
        json: bool,
        #[command(subcommand)]
        command: Option<Action>,
    }

    #[derive(Subcommand)]
    enum Action {
        List,
    }

    let unbuilt = Cli::command();
    let mut built = Cli::command();
    built.build();

    let unbuilt_model = from_clap(&unbuilt);
    let built_model = from_clap(&built);
    assert_eq!(unbuilt_model, built_model);

    let list = unbuilt_model
        .subcommands
        .iter()
        .find(|subcommand| subcommand.name == "list")
        .expect("list subcommand");
    let json = option(list, "json");
    assert_eq!(json.long.as_deref(), Some("--json"));
    assert_eq!(
        list.options
            .iter()
            .filter(|option| option.name == "json")
            .count(),
        1
    );
    assert!(unbuilt_model
        .subcommands
        .iter()
        .all(|subcommand| subcommand.name != "help"));
}

#[test]
fn built_and_unbuilt_models_match_for_inferred_args_and_nested_commands() {
    let unbuilt = Command::new("alpha")
        .version("1")
        .propagate_version(true)
        .disable_help_subcommand(true)
        .arg(
            Arg::new("global")
                .long("global")
                .action(ArgAction::SetTrue)
                .global(true),
        )
        .arg(
            Arg::new("count")
                .short('v')
                .action(ArgAction::Count)
                .global(true),
        )
        .arg(Arg::new("pair").long("pair").value_names(["K", "V"]))
        .arg(Arg::new("zero").long("zero").num_args(0))
        .subcommand(
            Command::new("group")
                // Same id as the root global. clap's local definition wins;
                // it must not be duplicated in the model.
                .arg(
                    Arg::new("global")
                        .long("child-global")
                        .action(ArgAction::SetTrue),
                )
                .subcommand(Command::new("leaf"))
                .subcommand(Command::new("help")),
        )
        .subcommand(Command::new("nested").subcommand(Command::new("leaf")));
    let mut built = unbuilt.clone();
    built.build();

    let unbuilt_model = from_clap(&unbuilt);
    assert_eq!(unbuilt_model, from_clap(&built));

    let group = unbuilt_model
        .subcommands
        .iter()
        .find(|subcommand| subcommand.name == "group")
        .expect("group subcommand");
    assert_eq!(
        group
            .options
            .iter()
            .filter(|option| option.name == "global")
            .count(),
        1
    );
    assert_eq!(
        option(group, "global").long.as_deref(),
        Some("--child-global")
    );
    let leaf = group
        .subcommands
        .iter()
        .find(|subcommand| subcommand.name == "leaf")
        .expect("leaf subcommand");
    assert_eq!(leaf.version.as_deref(), Some("1"));
    assert!(group
        .subcommands
        .iter()
        .any(|subcommand| subcommand.name == "help"));
    assert!(unbuilt_model
        .subcommands
        .iter()
        .all(|subcommand| subcommand.name != "help"));

    let pair = option(&unbuilt_model, "pair");
    assert_eq!(pair.min_values, Some(2));
    assert_eq!(pair.max_values, Some(2));
    let zero = option(&unbuilt_model, "zero");
    assert_eq!(zero.min_values, Some(0));
    assert_eq!(zero.max_values, Some(0));

    let nested = unbuilt_model
        .subcommands
        .iter()
        .find(|subcommand| subcommand.name == "nested")
        .expect("nested subcommand");
    assert_eq!(
        nested
            .options
            .iter()
            .filter(|option| option.name == "global")
            .count(),
        1
    );
    let nested_leaf = nested
        .subcommands
        .iter()
        .find(|subcommand| subcommand.name == "leaf")
        .expect("nested leaf subcommand");
    assert_eq!(
        nested_leaf
            .options
            .iter()
            .filter(|option| option.name == "global")
            .count(),
        1
    );
    assert_eq!(option(nested, "count").long, None);
    assert_eq!(option(nested_leaf, "count").long, None);
}

#[test]
fn usage_matches_actual_clap_help_for_binary_and_multicall_commands() {
    let plain = Command::new("alpha").subcommand(Command::new("list"));
    assert_usage_matches_help(plain.clone(), &["alpha", "--help"], &[]);
    assert_usage_matches_help(plain, &["alpha", "list", "--help"], &["list"]);

    let root_bin_name = Command::new("alpha")
        .bin_name("alpha-bin")
        .subcommand(Command::new("list"));
    assert_usage_matches_help(root_bin_name.clone(), &["alpha-bin", "--help"], &[]);
    assert_usage_matches_help(root_bin_name, &["alpha-bin", "list", "--help"], &["list"]);

    let subcommand_bin_name =
        Command::new("alpha").subcommand(Command::new("list").bin_name("list-bin"));
    assert_usage_matches_help(subcommand_bin_name, &["alpha", "list", "--help"], &["list"]);

    let multicall = Command::new("alpha")
        .multicall(true)
        .subcommand(Command::new("list"));
    assert_usage_matches_help(multicall, &["list", "--help"], &["list"]);

    let named_multicall = Command::new("alpha")
        .multicall(true)
        .bin_name("box")
        .subcommand(Command::new("list"));
    assert_usage_matches_help(named_multicall, &["list", "--help"], &["list"]);

    let applet_named_like_root_binary = Command::new("alpha")
        .multicall(true)
        .bin_name("box")
        .subcommand(Command::new("box").subcommand(Command::new("list")));
    assert_usage_matches_help(
        applet_named_like_root_binary.clone(),
        &["box", "--help"],
        &["box"],
    );
    assert_usage_matches_help(
        applet_named_like_root_binary,
        &["box", "list", "--help"],
        &["box", "list"],
    );

    let multicall_override_usage = Command::new("alpha")
        .multicall(true)
        .bin_name("box")
        .subcommand(Command::new("g").override_usage("box g [OPTIONS]"));
    assert_usage_matches_help(multicall_override_usage, &["g", "--help"], &["g"]);

    let named_multicall_conflicts = Command::new("alpha")
        .multicall(true)
        .bin_name("box")
        .subcommand(
            Command::new("g")
                .args_conflicts_with_subcommands(true)
                .arg(Arg::new("verbose").long("verbose"))
                .subcommand(Command::new("generate")),
        );
    assert_usage_matches_help(named_multicall_conflicts, &["g", "--help"], &["g"]);

    let empty_name_multicall = Command::new("")
        .multicall(true)
        .subcommand(Command::new("list"));
    assert_usage_matches_help(empty_name_multicall, &["list", "--help"], &["list"]);

    let conflicts = Command::new("g")
        .args_conflicts_with_subcommands(true)
        .arg(Arg::new("verbose").long("verbose"))
        .subcommand(Command::new("generate"));
    assert_usage_matches_help(conflicts, &["g", "--help"], &[]);

    let multicall_conflicts = Command::new("alpha").multicall(true).subcommand(
        Command::new("g")
            .args_conflicts_with_subcommands(true)
            .arg(Arg::new("verbose").long("verbose"))
            .subcommand(Command::new("generate")),
    );
    assert_usage_matches_help(multicall_conflicts.clone(), &["g", "--help"], &["g"]);
    assert_usage_matches_help(
        multicall_conflicts,
        &["g", "generate", "--help"],
        &["g", "generate"],
    );

    let nested_multicall = Command::new("alpha")
        .multicall(true)
        .bin_name("box")
        .subcommand(Command::new("list").subcommand(Command::new("nested")));
    assert_usage_matches_help(
        nested_multicall,
        &["list", "nested", "--help"],
        &["list", "nested"],
    );

    let nested = Command::new("alpha")
        .bin_name("alpha-bin")
        .subcommand(Command::new("group").subcommand(Command::new("list")));
    assert_usage_matches_help(
        nested,
        &["alpha-bin", "group", "list", "--help"],
        &["group", "list"],
    );
}

#[test]
fn multicall_root_name_does_not_select_a_root_help_command() {
    let mut command = Command::new("alpha")
        .multicall(true)
        .subcommand(Command::new("list"));
    let error = command
        .try_get_matches_from_mut(["alpha", "--help"])
        .expect_err("multicall argv[0] must select an applet");

    assert_eq!(error.kind(), clap::error::ErrorKind::InvalidSubcommand);
    assert!(error.to_string().contains("Usage: <COMMAND>"));
}

#[test]
fn user_version_id_and_hidden_options_are_handled_by_provenance() {
    use clap::{Arg, ArgAction, Command};
    let command = Command::new("app")
        .arg(
            Arg::new("version")
                .long("api-version")
                .action(ArgAction::Set),
        )
        .arg(
            Arg::new("secret")
                .long("secret")
                .hide(true)
                .action(ArgAction::SetTrue),
        )
        .arg(
            Arg::new("visible")
                .long("visible")
                .action(ArgAction::SetTrue),
        );
    for built in [false, true] {
        let mut candidate = command.clone();
        if built {
            candidate.build();
        }
        let model = docli::from_clap(&candidate);
        assert!(model
            .options
            .iter()
            .any(|o| o.name == "version" && o.long.as_deref() == Some("--api-version")));
        assert!(model.options.iter().any(|o| o.name == "visible"));
        assert!(!model.options.iter().any(|o| o.name == "secret"));
        assert!(!model.options.iter().any(|o| o.name == "help"));
    }
}

#[test]
fn hidden_options_are_not_emitted() {
    use clap::{Arg, ArgAction, Command};
    let command = Command::new("app").arg(
        Arg::new("secret")
            .long("secret")
            .hide(true)
            .action(ArgAction::SetTrue),
    );
    assert!(docli::from_clap(&command)
        .options
        .iter()
        .all(|option| option.name != "secret"));
}
