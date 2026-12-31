//! Preserve historical byte snapshots while allowing the explicitly tested identifier layout delta.

fn replace_once(input: &mut String, from: &str, to: &str) {
    assert_eq!(
        input.matches(from).count(),
        1,
        "expected one layout change: {from}"
    );
    *input = input.replacen(from, to, 1);
}

pub fn without_identifier_layout(html: &str, argument_table: bool, two_pane_pack: bool) -> String {
    let mut out = html.to_owned();
    let table_layout = r#"
@media screen and (min-width:761px) {
  .docli-argument-table td:nth-child(-n+3), .docli-section-table td:first-child {width:1%}
  .docli-argument-table td:last-child {overflow-wrap:anywhere}
  .docli-identifier {display:inline-block; width:max-content; max-width:24ch; white-space:normal; overflow-wrap:normal; word-break:normal; overflow-x:auto; vertical-align:top}
  .docli-identifier > span {white-space:nowrap}
}
@media screen and (min-width:761px) and (max-width:1000px) {
  .docli-argument-table th, .docli-argument-table td {padding-left:.3rem; padding-right:.3rem}
  .docli-argument-table th:nth-child(n+4):not(:last-child) {font-size:.7rem}
}
@media print, screen and (max-width:760px) {.docli-identifier wbr {display:none}}
"#;
    let cli_doc_layout = r#"
@media screen and (min-width:761px) {
  .docli-identifier {display:inline-block; width:max-content; max-width:24ch; white-space:normal; overflow-wrap:normal; word-break:normal; overflow-x:auto; vertical-align:top}
  .docli-identifier > span {white-space:nowrap}
}
@media print, screen and (max-width:760px) {.docli-identifier wbr {display:none}}
"#;
    if argument_table {
        replace_once(
            &mut out,
            table_layout,
            if two_pane_pack { "\n" } else { "" },
        );
    } else {
        replace_once(&mut out, cli_doc_layout, "");
    }
    replace_once(
        &mut out,
        r#"  function identifierSpan(text) {
    const span = el("span");
    span.className = "docli-identifier";
    const parts = String(text == null ? "" : text).split(/([=|-])/);
    for (let index = 0; index < parts.length; index += 2) {
      span.append(el("span", parts[index] + (parts[index + 1] || "")));
      if (index + 1 < parts.length) span.append(el("wbr"));
    }
    return span;
  }

  function identifierCell(text) {
    const cell = el("td");
    cell.append(identifierSpan(text));
    return cell;
  }

  function choicesCell(choices) {
    const cell = el("td");
    cell.className = "docli-choices";
    choices.forEach((choice, index) => {
      if (index > 0) cell.append(el("span", ", "));
      cell.append(identifierSpan(choice));
    });
    return cell;
  }

"#,
        "",
    );
    replace_once(
        &mut out,
        r#"        definition.columns.forEach(([label, field], index) => {
          const value = item[field] == null ? "" : String(item[field]);
          const cell = index === 0 ? identifierCell(value) : el("td", value);"#,
        r#"        definition.columns.forEach(([label, field]) => {
          const cell = el("td", item[field] == null ? "" : String(item[field]));"#,
    );
    if !argument_table {
        // The cli-doc section-table containment fix is an intentional, exact CSS delta.
        replace_once(
            &mut out,
            r#"
@media screen and (min-width:761px) {
  .docli-section-table {table-layout:fixed}
  .docli-section-table th:first-child {width:35%}
  .docli-section-table td:first-child {width:auto}
  .docli-section-table th,.docli-section-table td {overflow-wrap:anywhere}
  .docli-section-table .docli-identifier {max-width:100%}
}
"#,
            "",
        );
    }
    if argument_table {
        replace_once(
            &mut out,
            r#"
@media screen and (min-width:761px) {
  .docli-argument-table td:nth-child(5) {overflow-wrap:anywhere}
  .docli-argument-table td:nth-child(6) {width:1%}
  .docli-argument-table td:nth-child(1) .docli-identifier {max-width:clamp(9.3ch,calc(9.3ch + 25vw - 240px),24ch)}
  .docli-argument-table td:nth-child(3) .docli-identifier,
  .docli-argument-table td:nth-child(6) .docli-identifier {max-width:clamp(8ch,calc(8ch + 25vw - 240px),24ch)}
  .docli-argument-table td.docli-choices > .docli-identifier {display:inline; width:auto; max-width:none; overflow:visible}
}
"#,
            "",
        );
        replace_once(
            &mut out,
            r#"
@media screen and (min-width:761px) and (max-width:1240px) {
  .docli-argument-table td:nth-child(3) .docli-identifier {width:min-content; min-width:0; max-width:16ch}
}
"#,
            "",
        );
        if two_pane_pack {
            replace_once(
                &mut out,
                r#"
@media screen and (min-width:761px) and (max-width:900px) {
  .docli-argument-table th, .docli-argument-table td, .docli-section-table th, .docli-section-table td {padding-left:0; padding-right:0}
  .card:has(> .docli-argument-table) {padding-left:0; padding-right:0}
  .docli-argument-table td:nth-child(1), .docli-argument-table td:nth-child(3), .docli-argument-table td:nth-child(6) {width:auto}
  .docli-argument-table th:nth-child(2), .docli-argument-table th:nth-child(4), .docli-argument-table th:nth-child(5),
  .docli-argument-table td:nth-child(2), .docli-argument-table td:nth-child(4), .docli-argument-table td:nth-child(5) {width:1%}
  .docli-argument-table td:not(.docli-choices) .docli-identifier {width:auto; max-width:24ch}
}
"#,
                "",
            );
        }
        for (new, old) in [
            (r#"identifierCell(arg.name)"#, r#"el("td", arg.name)"#),
            (
                r#"choicesCell(arg.choices || [])"#,
                r#"el("td", (arg.choices || []).join(", "))"#,
            ),
            (
                r#"choicesCell(option.choices || [])"#,
                r#"el("td", (option.choices || []).join(", "))"#,
            ),
            (
                r#"identifierCell(option.long || option.name || "")"#,
                r#"el("td", option.long || option.name || "")"#,
            ),
            (
                r#"identifierCell(option.short || "")"#,
                r#"el("td", option.short || "")"#,
            ),
            (
                r#"identifierCell(option.value_name || "")"#,
                r#"el("td", option.value_name || "")"#,
            ),
        ] {
            replace_once(&mut out, new, old);
        }
    }
    out
}
