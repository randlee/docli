//! Markdown renderer: a flat, human-readable CLI reference shipped with the
//! installer and readable offline.

use crate::schema::CliModel;

pub fn render(model: &CliModel) -> String {
    let mut out = format!("# {} CLI Reference\n\n", model.name);
    if let Some(version) = &model.version {
        out.push_str(&format!("Version {version}\n\n"));
    }
    out.push_str("Generated from the CLI command tree. Do not hand-edit.\n\n");
    render_command(model, 0, &model.name, &model.name, &mut out);
    // End with a single newline (no blank line at EOF) for stable fixtures and git diff --check.
    if out.ends_with("\n\n") {
        out.pop();
    }
    out
}

fn render_command(
    command: &CliModel,
    depth: usize,
    full_name: &str,
    root_name: &str,
    out: &mut String,
) {
    let level = (depth + 2).min(6);
    out.push_str(&format!("{} `{full_name}`\n\n", "#".repeat(level)));

    let description = if command.long_description.is_empty() {
        command.description.as_str()
    } else {
        command.long_description.as_str()
    };
    if !description.is_empty() {
        out.push_str(description);
        out.push_str("\n\n");
    }

    if !command.usage.is_empty() {
        out.push_str("```text\n");
        out.push_str(&command.usage);
        out.push_str("\n```\n\n");
    }

    if !command.arguments.is_empty() {
        out.push_str("**Arguments:**\n\n");
        for arg in &command.arguments {
            out.push_str(&format!("- `{}`", arg.name));
            if arg.required {
                out.push_str(" *(required)*");
            }
            if let Some(default) = &arg.default_value {
                out.push_str(&format!(" — default: `{default}`"));
            }
            if !arg.choices.is_empty() {
                out.push_str(&format!(" — choices: `{}`", arg.choices.join(", ")));
            }
            if !arg.help.is_empty() {
                out.push_str(&format!(" — {help}", help = arg.help));
            }
            out.push('\n');
        }
        out.push('\n');
    }

    if !command.options.is_empty() {
        out.push_str("**Options:**\n\n");
        for option in &command.options {
            let mut flag = String::new();
            if let Some(long) = &option.long {
                flag.push_str(long);
            }
            if let Some(short) = &option.short {
                if !flag.is_empty() {
                    flag.push_str(", ");
                }
                flag.push_str(short);
            }
            if let Some(value_name) = &option.value_name {
                flag.push_str(&format!(" <{value_name}>"));
            }
            out.push_str(&format!("- `{flag}`"));
            if option.required {
                out.push_str(" *(required)*");
            }
            if let Some(default) = &option.default_value {
                out.push_str(&format!(" — default: `{default}`"));
            }
            if !option.choices.is_empty() {
                out.push_str(&format!(" — choices: `{}`", option.choices.join(", ")));
            }
            let text = if option.long_help.is_empty() {
                &option.help
            } else {
                &option.long_help
            };
            if !text.is_empty() {
                out.push_str(&format!(" — {text}"));
            }
            out.push('\n');
        }
        out.push('\n');
    }

    render_sections(command, depth, out);

    if !command.see_also.is_empty() {
        let heading = "#".repeat((depth + 3).min(6));
        out.push_str(&format!("{heading} See also\n\n"));
        for item in &command.see_also {
            let owned_label = std::iter::once(item.cli.as_deref().unwrap_or(root_name))
                .chain(item.command.iter().map(String::as_str))
                .collect::<Vec<_>>()
                .join(" ");
            let label = item
                .label
                .as_deref()
                .or(item.href.as_deref())
                .unwrap_or(&owned_label);
            if let Some(href) = item.href.as_deref() {
                out.push_str(&format!(
                    "- [{}]({})\n",
                    markdown_cell(label),
                    markdown_url(href),
                ));
            } else {
                out.push_str(&format!("- {}\n", markdown_cell(label)));
            }
        }
        out.push('\n');
    }

    if !command.epilogue.is_empty() {
        out.push_str(&command.epilogue);
        out.push_str("\n\n");
    }

    for sub in &command.subcommands {
        render_command(
            sub,
            depth + 1,
            &format!("{full_name} {}", sub.name),
            root_name,
            out,
        );
    }
}

fn render_sections(command: &CliModel, depth: usize, out: &mut String) {
    let heading = "#".repeat((depth + 3).min(6));
    if !command.sections.environment.is_empty() {
        out.push_str(&format!("{heading} Environment\n\n"));
        out.push_str("| Name | Description | Option |\n| --- | --- | --- |\n");
        for item in &command.sections.environment {
            out.push_str(&format!(
                "| {} | {} | {} |\n",
                markdown_cell(&item.name),
                markdown_cell(&item.description),
                markdown_cell(item.option.as_deref().unwrap_or_default()),
            ));
        }
        out.push('\n');
    }
    if !command.sections.exit_codes.is_empty() {
        out.push_str(&format!("{heading} Exit codes\n\n"));
        out.push_str("| Code | Meaning |\n| --- | --- |\n");
        for item in &command.sections.exit_codes {
            out.push_str(&format!(
                "| {} | {} |\n",
                item.code,
                markdown_cell(&item.meaning),
            ));
        }
        out.push('\n');
    }
    if !command.sections.error_codes.is_empty() {
        out.push_str(&format!("{heading} Error codes\n\n"));
        out.push_str("| Code | Meaning | Exit code |\n| --- | --- | --- |\n");
        for item in &command.sections.error_codes {
            out.push_str(&format!(
                "| {} | {} | {} |\n",
                markdown_cell(&item.code),
                markdown_cell(&item.meaning),
                item.exit_code
                    .map(|code| code.to_string())
                    .unwrap_or_default(),
            ));
        }
        out.push('\n');
    }
}

fn markdown_cell(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' | '|' | '*' | '_' | '[' | ']' | '!' | '`' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '\r' => {}
            '\n' => escaped.push(' '),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn markdown_url(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('(', "\\(")
        .replace(')', "\\)")
        .replace('<', "\\<")
        .replace('>', "\\>")
}

#[cfg(test)]
mod tests {
    use super::render;
    use crate::schema::CliModel;

    #[test]
    fn see_also_uses_text_for_local_and_escaped_links_for_external_targets() {
        let model: CliModel = serde_json::from_str(
            r##"{"name":"demo","see_also":[{"cli":"demo","command":["run"]},{"href":"https://example.test/a(b)","label":"<Guide>"}]}"##,
        )
        .expect("model");
        let markdown = render(&model);
        assert!(markdown.contains(
            "### See also\n\n- demo run\n- [&lt;Guide&gt;](https://example.test/a\\(b\\))\n"
        ));
        assert!(!markdown.contains("[demo run]"));
        assert!(!markdown.contains("<Guide>"));
    }
}
