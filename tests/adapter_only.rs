use clap::{Arg, Command};
use docli::from_clap;

#[test]
fn adapts_and_round_trips_model_json_without_render_feature() {
    let command = Command::new("adapter-demo")
        .version("1.2.3")
        .about("Adapter-only CLI")
        .arg(Arg::new("config").long("config").value_name("PATH"))
        .subcommand(Command::new("check").about("Check configuration"));

    let model = from_clap(&command);
    let json = serde_json::to_string(&model).expect("serialize adapter model");
    let decoded: docli::CliModel = serde_json::from_str(&json).expect("deserialize adapter model");

    assert_eq!(decoded, model);
    assert_eq!(decoded.name, "adapter-demo");
    assert_eq!(decoded.subcommands[0].name, "check");
}
