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
            extra: Default::default(),
        }]);

    assert_eq!(model.sections.exit_codes[0].code, 3);
    assert_eq!(model.sections.error_codes[0].code, "DEMO.INVALID");
}
