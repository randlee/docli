use clap::{Arg, Command};
use docli::{from_clap, ErrorCodeSpec, ExitCode};

#[test]
fn adapts_and_round_trips_model_json_without_render_feature() {
    let command = Command::new("adapter-demo")
        .version("1.2.3")
        .about("Adapter-only CLI")
        .arg(Arg::new("config").long("config").value_name("PATH"))
        .subcommand(Command::new("check").about("Check configuration"));

    let model = from_clap(&command);
    let mut built_command = command.clone();
    built_command.build();
    assert_eq!(model, from_clap(&built_command));
    let json = serde_json::to_string(&model).expect("serialize adapter model");
    let decoded: docli::CliModel = serde_json::from_str(&json).expect("deserialize adapter model");

    assert_eq!(decoded, model);
    assert_eq!(decoded.name, "adapter-demo");
    assert_eq!(decoded.subcommands[0].name, "check");
}

#[test]
fn clap_environment_variables_are_emitted_at_the_defining_command() {
    let command = Command::new("adapter-demo")
        .arg(
            Arg::new("config")
                .long("config")
                .env("APP_CONFIG")
                .help("Configuration file"),
        )
        .arg(
            Arg::new("config-alias")
                .long("config-alias")
                .env("APP_CONFIG")
                .help("Alternate configuration file"),
        )
        .arg(
            Arg::new("hidden")
                .long("hidden")
                .env("HIDDEN_VALUE")
                .hide(true),
        )
        .arg(
            Arg::new("secret")
                .long("secret")
                .env("INTERNAL_TOKEN")
                .hide_env(true),
        )
        .arg(
            Arg::new("verbose")
                .short('v')
                .global(true)
                .env("APP_VERBOSE")
                .help("Increase verbosity"),
        )
        .subcommand(
            Command::new("check").arg(
                Arg::new("profile")
                    .short('p')
                    .env("CHECK_PROFILE")
                    .help("Profile to check"),
            ),
        );

    let model = from_clap(&command);
    let mut built_command = command.clone();
    built_command.build();
    assert_eq!(model, from_clap(&built_command));
    assert_eq!(model.sections.environment.len(), 2);
    assert_eq!(model.sections.environment[0].name, "APP_CONFIG");
    assert_eq!(
        model.sections.environment[0].description,
        "Configuration file"
    );
    assert_eq!(
        model.sections.environment[0].option.as_deref(),
        Some("--config")
    );
    assert_eq!(model.sections.environment[1].name, "APP_VERBOSE");
    assert_eq!(model.sections.environment[1].option.as_deref(), Some("-v"));
    assert!(!model
        .sections
        .environment
        .iter()
        .any(|variable| variable.name == "INTERNAL_TOKEN"));

    let check = &model.subcommands[0];
    assert_eq!(check.sections.environment.len(), 1);
    assert_eq!(check.sections.environment[0].name, "CHECK_PROFILE");
    assert_eq!(check.sections.environment[0].option.as_deref(), Some("-p"));
}

#[test]
fn section_builders_work_without_render() {
    let model = Command::new("adapter-demo");
    let model = from_clap(&model)
        .with_exit_codes(vec![ExitCode {
            code: 3,
            meaning: "partial".into(),
            extra: Default::default(),
        }])
        .with_error_codes(vec![ErrorCodeSpec {
            code: "DEMO.INVALID".into(),
            meaning: "invalid input".into(),
            exit_code: Some(2),
            crate_name: None,
            module: None,
            class: None,
            class_description: None,
            class_metadata: None,
            severity: None,
            hint: None,
            description: None,
            since: None,
            deprecated: None,
            python_exception: None,
            exit_code_varies_by_command: None,
            placeholders: Vec::new(),
            alternative_messages: Vec::new(),
            alternative_rows: Vec::new(),
            overlay_metadata: Default::default(),
            catalog_metadata: None,
            shares_wire: None,
            extra: Default::default(),
        }]);

    assert_eq!(model.sections.exit_codes[0].code, 3);
    assert_eq!(model.sections.error_codes[0].code, "DEMO.INVALID");
}

#[test]
fn global_environment_variable_is_emitted_on_its_declaring_command_only() {
    let command = Command::new("app").subcommand(
        Command::new("remote")
            .arg(Arg::new("token").long("token").env("TOKEN").global(true))
            .subcommand(Command::new("add")),
    );

    let model = from_clap(&command);
    let remote = &model.subcommands[0];
    assert_eq!(model.sections.environment.len(), 0);
    assert_eq!(remote.sections.environment.len(), 1);
    assert_eq!(remote.sections.environment[0].name, "TOKEN");
    assert!(remote.subcommands[0].sections.environment.is_empty());
}

#[test]
fn root_global_environment_is_not_repeated_in_sibling_commands() {
    let command = Command::new("app")
        .arg(
            Arg::new("token")
                .long("token")
                .env("ROOT_TOKEN")
                .global(true),
        )
        .subcommand(Command::new("first"))
        .subcommand(Command::new("second"));

    let model = from_clap(&command);
    assert_eq!(model.sections.environment.len(), 1);
    assert_eq!(model.sections.environment[0].name, "ROOT_TOKEN");
    assert!(model.subcommands[0].sections.environment.is_empty());
    assert!(model.subcommands[1].sections.environment.is_empty());
}

#[test]
fn redeclared_global_environment_uses_the_subcommand_environment_name() {
    let command = Command::new("app")
        .arg(
            Arg::new("token")
                .long("token")
                .env("ROOT_TOKEN")
                .global(true),
        )
        .subcommand(
            Command::new("remote").arg(
                Arg::new("token")
                    .long("token")
                    .env("REMOTE_TOKEN")
                    .global(true),
            ),
        );

    let model = from_clap(&command);
    assert_eq!(model.sections.environment[0].name, "ROOT_TOKEN");
    let remote = &model.subcommands[0];
    assert_eq!(remote.sections.environment.len(), 1);
    assert_eq!(remote.sections.environment[0].name, "REMOTE_TOKEN");
}

#[test]
fn redeclared_global_without_parent_env_emits_child_environment() {
    let command = Command::new("app")
        .arg(Arg::new("token").long("token").global(true))
        .subcommand(
            Command::new("remote").arg(
                Arg::new("token")
                    .long("token")
                    .env("REMOTE_TOKEN")
                    .global(true),
            ),
        );

    let model = from_clap(&command);
    assert!(model.sections.environment.is_empty());
    let remote = &model.subcommands[0];
    assert_eq!(remote.sections.environment.len(), 1);
    assert_eq!(remote.sections.environment[0].name, "REMOTE_TOKEN");
}

#[test]
fn inherited_global_environment_suppression_uses_argument_identity() {
    let command = Command::new("app")
        .arg(Arg::new("local").long("local").env("TOKEN"))
        .arg(Arg::new("glob").long("glob").env("TOKEN").global(true))
        .subcommand(Command::new("sub"));

    let model = from_clap(&command);
    assert_eq!(model.sections.environment.len(), 1);
    assert_eq!(model.sections.environment[0].name, "TOKEN");
    assert_eq!(
        model.sections.environment[0].option.as_deref(),
        Some("--local")
    );
    assert!(model.subcommands[0].sections.environment.is_empty());
}

#[test]
fn positional_environment_option_uses_the_argument_name() {
    let model = from_clap(&Command::new("app").arg(Arg::new("manifest").env("MANIFEST")));

    assert_eq!(model.sections.environment[0].name, "MANIFEST");
    assert_eq!(
        model.sections.environment[0].option.as_deref(),
        Some("manifest")
    );
}

#[test]
fn environment_rows_are_sorted_by_name() {
    let command = Command::new("app")
        .arg(Arg::new("zulu").long("zulu").env("ZULU_ENV"))
        .arg(Arg::new("alpha").long("alpha").env("ALPHA_ENV"));

    let model = from_clap(&command);
    let names: Vec<_> = model
        .sections
        .environment
        .iter()
        .map(|variable| variable.name.as_str())
        .collect();
    assert_eq!(names, ["ALPHA_ENV", "ZULU_ENV"]);
}
