//! Acceptance tests for [`docli::from_clap`] (sprint a.4).

use clap::{Arg, Command};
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
