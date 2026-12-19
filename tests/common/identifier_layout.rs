//! Preserve historical byte snapshots while allowing the explicitly tested identifier layout delta.

fn replace_once(input: &mut String, from: &str, to: &str) {
    assert_eq!(
        input.matches(from).count(),
        1,
        "expected one layout change: {from}"
    );
    *input = input.replacen(from, to, 1);
}

pub fn without_identifier_layout(html: &str, argument_table: bool) -> String {
    let mut out = html.to_owned();
    replace_once(
        &mut out,
        r#"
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
"#,
        "",
    );
    replace_once(
        &mut out,
        r#"  function identifierCell(text) {
    const cell = el("td");
    const span = el("span");
    span.className = "docli-identifier";
    const parts = String(text == null ? "" : text).split(/([=-])/);
    for (let index = 0; index < parts.length; index += 2) {
      span.append(el("span", parts[index] + (parts[index + 1] || "")));
      if (index + 1 < parts.length) span.append(el("wbr"));
    }
    cell.append(span);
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
    if argument_table {
        replace_once(
            &mut out,
            r#"
@media screen and (min-width:761px) and (max-width:900px) {
  .card:has(> .docli-argument-table) {overflow-x:auto}
}
"#,
            "",
        );
        replace_once(
            &mut out,
            r#"
@media screen and (min-width:1001px) {
  .docli-argument-table th:last-child, .docli-argument-table td:last-child {min-width:16rem}
}
"#,
            "",
        );
        replace_once(
            &mut out,
            r#"
@media screen and (min-width:761px) and (max-width:1000px) {
  .docli-argument-table {table-layout:fixed}
  .docli-argument-table th:nth-child(1) {width:12ch}
  .docli-argument-table th:nth-child(2) {width:4ch}
  .docli-argument-table th:nth-child(3) {width:6ch}
  .docli-argument-table th:nth-child(n+4):not(:last-child) {width:5ch}
  .docli-argument-table th:last-child {width:16rem}
  .docli-argument-table .docli-identifier {max-width:min(24ch,100%)}
}
"#,
            "",
        );
        for (new, old) in [
            (r#"identifierCell(arg.name)"#, r#"el("td", arg.name)"#),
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
