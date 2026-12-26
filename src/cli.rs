//! Shared argv parsing and envelope output for `docli` and `cargo-docli`.

use std::{collections::BTreeMap, path::PathBuf};

use clap::error::ErrorKind as ClapErrorKind;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use serde::Serialize;

use crate::contract::{Envelope, ErrorBody};
use crate::ops::{
    diff_schema_dirs, generate, parse_template_selector, parse_theme_json, show, templates_list,
    templates_show, templates_validate, ArtifactReport, GenerateRequest, GenerateResponse,
    InputSource, SchemaWarning, ShowRequest, TemplatesListResponse, TemplatesShowResponse,
    TemplatesValidateResponse,
};
use crate::templates::{TemplateRef, ThemeMap};

#[derive(Parser)]
#[command(
    name = "docli",
    version,
    about = "Language-agnostic CLI documentation generator"
)]
pub struct Cli {
    /// Print only the version `"1"` envelope on stdout.
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Render a neutral CLI model (JSON) to HTML and optional Markdown.
    Generate {
        /// Input CLI-model JSON; repeat for multiple models. Pass `-` for stdin.
        #[arg(long, value_name = "FILE")]
        input: Vec<String>,
        /// .NET export project. Rust runs `docli-dotnet project` and renders that JSON.
        #[arg(long = "dotnet-project", value_name = "CSPROJ")]
        dotnet_project: Option<PathBuf>,
        /// Output directory for HTML (index.html for one model, slug pages for multiple).
        #[arg(long, value_name = "DIR")]
        html: Option<PathBuf>,
        /// Write a single HTML page at this exact path; catalog pages go in errors/ beside it.
        #[arg(long, value_name = "FILE")]
        html_file: Option<PathBuf>,
        /// Header link target.
        #[arg(long, value_name = "URL")]
        up_href: Option<String>,
        /// Header link label.
        #[arg(long, value_name = "TEXT")]
        up_label: Option<String>,
        /// Remove the header link.
        #[arg(long)]
        no_up_link: bool,
        /// Write HTML under a temporary preview directory instead of --html.
        #[arg(long)]
        preview: bool,
        /// Bundled template id or pack directory.
        #[arg(long, value_name = "ID|PATH")]
        template: Option<String>,
        /// Theme overrides as a JSON object of strings.
        #[arg(long, value_name = "JSON")]
        theme: Option<String>,
        /// Index filename for multiple models.
        #[arg(long, value_name = "FILE_NAME")]
        index_name: Option<String>,
        /// Index page title for multiple models.
        #[arg(long, value_name = "TEXT")]
        index_title: Option<String>,
        /// Omit the index page for multiple models.
        #[arg(long)]
        no_index: bool,
        /// Render a switcher across the generated CLI pages.
        #[arg(long)]
        cross_links: bool,
        /// Catalog and adapter overlay inputs.
        #[command(flatten)]
        error_catalog: Box<ErrorCatalogArgs>,
        /// Reject unresolved internal links before writing output.
        #[arg(long)]
        strict_links: bool,
        /// Schema snapshot inputs.
        #[command(flatten)]
        schema_input: Box<SchemaInputArgs>,
        /// Output path for the Markdown reference.
        #[arg(long, value_name = "FILE")]
        markdown: Option<PathBuf>,
    },
    /// Report hashes of previously generated artifacts.
    Show {
        /// Directory that contains `index.html`.
        #[arg(long, value_name = "DIR")]
        html: Option<PathBuf>,
        /// Exact HTML file to inspect.
        #[arg(long, value_name = "FILE")]
        html_file: Option<PathBuf>,
        /// Index filename to inspect under --html.
        #[arg(long, value_name = "FILE_NAME")]
        index_name: Option<String>,
        /// Markdown file to inspect.
        #[arg(long, value_name = "FILE")]
        markdown: Option<PathBuf>,
    },
    /// Compare committed schema snapshot directories.
    Diff {
        /// Diff kind supported by this version.
        #[arg(long, required = true, value_parser = ["schema"])]
        kind: String,
        /// Older schema snapshot directory.
        #[arg(long, value_name = "DIR")]
        old: PathBuf,
        /// Newer schema snapshot directory.
        #[arg(long, value_name = "DIR")]
        new: PathBuf,
        /// Fail on incompatible or unknown changes.
        #[arg(long, value_parser = ["breaking", "unknown"])]
        fail_on: Option<String>,
    },
    /// Discover and validate HTML template packs.
    Templates {
        #[command(subcommand)]
        action: TemplatesAction,
    },
}

/// Inputs that add a versioned sc-error reference to generated output.
#[derive(clap::Args)]
pub struct ErrorCatalogArgs {
    /// Read a base sc-error catalog file (repeatable).
    #[arg(long = "error-catalog", value_name = "FILE", action = clap::ArgAction::Append)]
    pub error_catalogs: Vec<PathBuf>,
    /// Read an adapter overlay file (repeatable).
    #[arg(long = "error-overlay", value_name = "FILE", action = clap::ArgAction::Append)]
    pub error_overlays: Vec<PathBuf>,
    /// Read catalog and overlay JSON files from a directory.
    #[arg(long = "error-catalog-dir", value_name = "DIR")]
    pub error_catalog_dir: Option<PathBuf>,
}

#[derive(clap::Args)]
pub struct SchemaInputArgs {
    /// Directory containing `<database>/<engine>.tbls.json` snapshots.
    #[arg(long = "schema-dir", value_name = "DIR")]
    pub schema_dir: Option<PathBuf>,
    /// Explicit schema input: `<database>/<engine>=<FILE>` (repeatable).
    #[arg(long = "schema", value_name = "DATABASE/ENGINE=FILE", action = clap::ArgAction::Append)]
    pub schema: Vec<String>,
    /// Optional membership TOML applied to every database.
    #[arg(long = "schema-membership", value_name = "FILE")]
    pub schema_membership: Option<PathBuf>,
    /// Older schema snapshot directory, labelled and ordered oldest first (repeatable).
    #[arg(long = "schema-history", value_name = "LABEL=DIR", action = clap::ArgAction::Append)]
    pub schema_history: Vec<String>,
    /// Label for the current --schema-dir snapshot.
    #[arg(long = "schema-label", value_name = "LABEL")]
    pub schema_label: Option<String>,
}

struct GenerateArgs {
    input: Vec<String>,
    dotnet_project: Option<PathBuf>,
    html: Option<PathBuf>,
    html_file: Option<PathBuf>,
    up_href: Option<String>,
    up_label: Option<String>,
    no_up_link: bool,
    preview: bool,
    template: Option<String>,
    theme: Option<String>,
    markdown: Option<PathBuf>,
    index_name: Option<String>,
    index_title: Option<String>,
    no_index: bool,
    cross_links: bool,
    error_catalog: Box<ErrorCatalogArgs>,
    strict_links: bool,
    schema_input: Box<SchemaInputArgs>,
}

/// `templates` subcommand.
#[derive(Subcommand)]
pub enum TemplatesAction {
    /// List the embedded `default` pack and optional extra packs.
    List,
    /// Show one pack's manifest, theme schema, and example generate argv.
    Show {
        /// Bundled id, installed extra id, or pack directory.
        template: String,
    },
    /// Check that a pack directory loads and its templates compile.
    Validate {
        /// Pack directory containing `template.toml`.
        path: PathBuf,
    },
}

/// Run with the clap-visible application name (`docli` or `cargo docli`).
pub fn run_with_name(app_name: &'static str) {
    run_with_args(app_name, std::env::args_os());
}

/// Run with explicit arguments, including the executable name.
pub fn run_with_args(app_name: &'static str, args: impl IntoIterator<Item = std::ffi::OsString>) {
    let cli = match Cli::command().name(app_name).try_get_matches_from(args) {
        Ok(matches) => Cli::from_arg_matches(&matches).expect("clap-validated"),
        Err(err) => match err.kind() {
            ClapErrorKind::DisplayHelp | ClapErrorKind::DisplayVersion => err.exit(),
            _ => finish(
                json_flag_present(),
                Envelope::<()>::failure(ErrorBody::usage(usage_suggestion(&err))),
                |_| {},
            ),
        },
    };

    match cli.command {
        Command::Generate {
            input,
            dotnet_project,
            html,
            html_file,
            up_href,
            up_label,
            no_up_link,
            preview,
            template,
            theme,
            markdown,
            index_name,
            index_title,
            no_index,
            cross_links,
            error_catalog,
            strict_links,
            schema_input,
        } => run_generate(
            cli.json,
            GenerateArgs {
                input,
                dotnet_project,
                html,
                html_file,
                up_href,
                up_label,
                no_up_link,
                preview,
                template,
                theme,
                markdown,
                index_name,
                index_title,
                no_index,
                cross_links,
                error_catalog,
                strict_links,
                schema_input,
            },
        ),
        Command::Show {
            html,
            html_file,
            markdown,
            index_name,
        } => {
            let envelope = show(ShowRequest {
                html_dir: html,
                html_file,
                markdown,
                index_name,
            });
            finish(cli.json, envelope, |data| print_artifacts(&data.artifacts));
        }
        Command::Diff {
            kind: _,
            old,
            new,
            fail_on,
        } => {
            let envelope = diff_schema_dirs(&old, &new, fail_on.as_deref());
            finish(cli.json, envelope, print_diff);
        }
        Command::Templates { action } => match action {
            TemplatesAction::List => {
                finish(cli.json, templates_list(), print_templates_list);
            }
            TemplatesAction::Show { template } => {
                let template = match parse_template_selector(&template) {
                    Ok(template) => template,
                    Err(error) => finish(cli.json, Envelope::<()>::failure(error), |_| {}),
                };
                finish(cli.json, templates_show(template), print_templates_show);
            }
            TemplatesAction::Validate { path } => {
                finish(
                    cli.json,
                    templates_validate(&path),
                    print_templates_validate,
                );
            }
        },
    }
}

fn run_generate(json: bool, args: GenerateArgs) -> ! {
    let GenerateArgs {
        input,
        dotnet_project,
        html,
        html_file,
        up_href,
        up_label,
        no_up_link,
        preview,
        template,
        theme,
        markdown,
        index_name,
        index_title,
        no_index,
        cross_links,
        error_catalog,
        strict_links,
        schema_input,
    } = args;
    let SchemaInputArgs {
        schema_dir,
        schema,
        schema_membership,
        schema_history,
        schema_label,
    } = *schema_input;
    let template = parse_template(template, json);
    let theme = parse_theme(theme, json);
    let has_schema_input = schema_dir.is_some()
        || !schema.is_empty()
        || !schema_history.is_empty()
        || schema_label.is_some();
    let inputs = input_sources(input, dotnet_project, has_schema_input);
    let schema_files = parse_schema_files(schema, json);
    let schema_history = parse_schema_history(schema_history, json);
    let request = GenerateRequest {
        inputs,
        html_dir: html,
        html_file,
        up_href,
        up_label,
        no_up_link,
        preview,
        template,
        theme,
        markdown,
        index_name,
        index_title,
        no_index,
        cross_links,
        error_catalogs: error_catalog.error_catalogs,
        error_overlays: error_catalog.error_overlays,
        error_catalog_dir: error_catalog.error_catalog_dir,
        schema_dir,
        schema_files,
        schema_membership,
        schema_history,
        schema_label,
        strict_links,
    };
    let envelope = generate(request);
    report_generate(json, envelope)
}

fn parse_template(selector: Option<String>, json: bool) -> Option<TemplateRef> {
    match selector.as_deref() {
        Some(selector) => match parse_template_selector(selector) {
            Ok(template) => Some(template),
            Err(error) => finish(json, Envelope::<()>::failure(error), |_| {}),
        },
        None => None,
    }
}

fn parse_theme(value: Option<String>, json: bool) -> Option<ThemeMap> {
    match value.as_deref() {
        Some(value) => match parse_theme_json(value) {
            Ok(theme) => Some(theme),
            Err(error) => finish(json, Envelope::<()>::failure(error), |_| {}),
        },
        None => None,
    }
}

fn input_sources(
    input: Vec<String>,
    dotnet_project: Option<PathBuf>,
    has_schema_input: bool,
) -> Vec<InputSource> {
    let mut inputs: Vec<InputSource> = input
        .into_iter()
        .map(|input| {
            if input == "-" {
                InputSource::Stdin
            } else {
                InputSource::File(PathBuf::from(input))
            }
        })
        .collect();
    if let Some(csproj) = dotnet_project {
        inputs.push(InputSource::DotnetProject(csproj));
    } else if inputs.is_empty() && !has_schema_input {
        inputs.push(InputSource::Stdin);
    }
    inputs
}

fn parse_schema_files(specs: Vec<String>, json: bool) -> Vec<(String, String, PathBuf)> {
    let files = specs
        .into_iter()
        .map(|spec| {
            let Some((name, path)) = spec.split_once('=') else {
                return Err(format!(
                    "invalid --schema {spec:?}; expected <database>/<engine>=<FILE>"
                ));
            };
            let Some((database, engine)) = name.split_once('/') else {
                return Err(format!(
                    "invalid --schema {spec:?}; expected <database>/<engine>=<FILE>"
                ));
            };
            Ok((database.to_owned(), engine.to_owned(), PathBuf::from(path)))
        })
        .collect::<Result<Vec<_>, _>>();
    match files {
        Ok(files) => files,
        Err(message) => finish_usage(json, message),
    }
}

fn parse_schema_history(specs: Vec<String>, json: bool) -> Vec<(String, PathBuf)> {
    let history = specs
        .into_iter()
        .map(|spec| {
            let (label, path) = spec
                .split_once('=')
                .ok_or_else(|| format!("invalid --schema-history {spec:?}; expected LABEL=DIR"))?;
            Ok((label.to_owned(), PathBuf::from(path)))
        })
        .collect::<Result<Vec<_>, String>>();
    match history {
        Ok(history) => history,
        Err(message) => finish_usage(json, message),
    }
}

fn finish_usage(json: bool, message: String) -> ! {
    finish::<(), _>(json, Envelope::failure(ErrorBody::usage(message)), |_| {})
}

fn report_generate(json: bool, envelope: Envelope<GenerateResponse>) -> ! {
    if !json {
        if let Some(warnings) = envelope
            .data
            .as_ref()
            .and_then(|data| data.warnings.as_deref())
        {
            print_schema_warnings(warnings);
        }
        print_unresolved_links(&envelope);
    }
    finish(json, envelope, |data| print_artifacts(&data.outputs));
}

fn print_schema_warnings(warnings: &[SchemaWarning]) {
    let mut groups = BTreeMap::new();
    for warning in warnings {
        groups
            .entry(warning.code)
            .or_insert_with(Vec::new)
            .push(warning);
    }
    for (code, group) in groups {
        let locations = group
            .iter()
            .take(3)
            .map(|warning| {
                format!(
                    "{:?}{} {:?}",
                    warning.snapshot,
                    warning
                        .table
                        .as_ref()
                        .map(|table| format!(" / {table:?}"))
                        .unwrap_or_default(),
                    warning.field
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        eprintln!(
            "{}: {} occurrence(s); first locations: {}; {}",
            code.as_str(),
            group.len(),
            locations,
            code.fix()
        );
    }
}

fn print_unresolved_links(envelope: &Envelope<GenerateResponse>) {
    let links = envelope
        .data
        .as_ref()
        .map(|data| serde_json::to_value(&data.unresolved_links).expect("links serialize"))
        .or_else(|| {
            envelope
                .error
                .as_ref()
                .and_then(|error| error.details.get("unresolved_links").cloned())
        });
    if let Some(links) = links.and_then(|value| value.as_array().cloned()) {
        for link in links {
            let cli = link["cli"].as_str().unwrap_or("(current)");
            let command = link["command"]
                .as_array()
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|part| part.as_str())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            let target = if command.is_empty() {
                cli.to_owned()
            } else {
                format!("{cli} {command}")
            };
            eprintln!(
                "unresolved link: {} -> {target}",
                link["from"].as_str().unwrap_or("")
            );
        }
    }
}

fn finish<T, F>(json: bool, envelope: Envelope<T>, human: F) -> !
where
    T: Serialize,
    F: FnOnce(&T),
{
    if json {
        emit_and_exit(&envelope);
    }
    if let Some(error) = &envelope.error {
        eprintln!("{error}");
        std::process::exit(envelope.exit_code());
    }
    if let Some(data) = &envelope.data {
        human(data);
    }
    std::process::exit(envelope.exit_code());
}

fn print_templates_list(data: &TemplatesListResponse) {
    for template in &data.templates {
        println!(
            "{} {} {} {}",
            template.id, template.name, template.version, template.path
        );
    }
}

fn print_diff(data: &crate::diff::report::DiffReport) {
    println!(
        "{} -> {}: {} breaking, {} unknown, {} compatible",
        data.old, data.new, data.summary.breaking, data.summary.unknown, data.summary.compatible
    );
    for (heading, compatibility) in [
        ("Breaking", crate::diff::report::Compatibility::Breaking),
        ("Unknown", crate::diff::report::Compatibility::Unknown),
        ("Compatible", crate::diff::report::Compatibility::Compatible),
    ] {
        let changes = data
            .changes
            .iter()
            .filter(|c| c.compatibility() == compatibility)
            .collect::<Vec<_>>();
        if changes.is_empty() {
            continue;
        }
        println!("\n{heading}:");
        for change in changes {
            println!(
                "  {} {} [{}]{}",
                format!("{:?}", change.op()).to_ascii_lowercase(),
                change.path().join("/"),
                change.rule_id(),
                change
                    .attribute()
                    .map(|a| format!(" ({a})"))
                    .unwrap_or_default()
            );
        }
    }
}

fn print_templates_show(data: &TemplatesShowResponse) {
    println!("{}", data.id);
    println!("{}", data.example_generate_argv.join(" "));
    for (key, spec) in &data.theme_schema {
        println!("{key} {} {}", spec.value_type, spec.default);
    }
}

fn print_templates_validate(data: &TemplatesValidateResponse) {
    println!("{} {}", data.id, data.path.display());
}

fn print_artifacts(artifacts: &[ArtifactReport]) {
    for artifact in artifacts {
        println!(
            "{} ({} bytes) {}",
            artifact.path.display(),
            artifact.bytes,
            artifact.sha256
        );
    }
}

/// Last-resort JSON when even the internal-error envelope cannot serialize.
const CATASTROPHIC_ENVELOPE_JSON: &str = r#"{"version":"1","ok":false,"data":null,"error":{"kind":"internal","code":"DOCLI.INTERNAL","message":"could not serialize envelope","details":{},"suggested_action":"Retry or report a bug","docs":null}}"#;

fn emit_and_exit<T: Serialize>(envelope: &Envelope<T>) -> ! {
    match serde_json::to_string(envelope) {
        Ok(json) => {
            println!("{json}");
            std::process::exit(envelope.exit_code());
        }
        Err(err) => {
            let fallback = Envelope::<()>::failure(ErrorBody::internal(err.to_string()));
            match serde_json::to_string(&fallback) {
                Ok(json) => println!("{json}"),
                Err(_) => println!("{CATASTROPHIC_ENVELOPE_JSON}"),
            }
            std::process::exit(fallback.exit_code());
        }
    }
}

fn json_flag_present() -> bool {
    std::env::args().any(|arg| arg == "--json")
}

fn usage_suggestion(err: &clap::Error) -> String {
    err.to_string()
        .lines()
        .next()
        .unwrap_or("Use a valid command and flags")
        .trim()
        .trim_start_matches("error: ")
        .to_owned()
}
