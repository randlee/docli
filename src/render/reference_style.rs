//! Shared styling for generated reference pages.

/// Extra reference-page rules; the shell and palette come from the selected pack.
pub(crate) const BASE: &str = r#"
#tree a{display:flex;gap:.4rem;justify-content:space-between;padding:.28rem .5rem;border-radius:6px;color:inherit;text-decoration:none;overflow-wrap:anywhere}
#tree a:hover{background:var(--hover)}#tree a[aria-current=page]{background:var(--accent);color:var(--bg);font-weight:600}
aside.pane{position:sticky;top:0;max-height:calc(100vh - 3.2rem)}h1 code,.message code,.error-index-table code{overflow-wrap:anywhere}#tree h2{margin:1rem 0 .5rem}article.pane{min-width:0}article.pane table{table-layout:fixed}article.pane td,article.pane th{overflow-wrap:anywhere;word-break:break-word}article.pane pre{white-space:pre-wrap;overflow-wrap:anywhere}
[hidden]{display:none!important}.meta,.muted,.eyebrow{color:var(--muted)}
"#;

pub(crate) fn default_style() -> String {
    let pack = crate::templates::resolve_pack(&crate::templates::TemplateRef::bundled_default())
        .expect("embedded default pack");
    crate::templates::render_style(&pack, &crate::templates::ThemeMap::new())
        .expect("embedded default style")
}

pub(crate) const ERROR: &str = r#".error-crate{margin:1.25rem auto}.error-crate>h2{margin:0 0 .5rem}.error-class{margin:.75rem 0 1rem}.error-index-table{width:100%;table-layout:fixed;border-collapse:collapse}.error-index-table th,.error-index-table td{padding:.4rem .5rem;text-align:left;vertical-align:top;border-bottom:1px solid var(--border)}.error-index-table th:nth-child(1),.error-index-table td:nth-child(1){width:7rem}.error-index-table th:nth-child(2),.error-index-table td:nth-child(2){width:15rem}.severity{display:inline-block;width:5.5rem;border:1px solid currentColor;border-radius:1rem;padding:.05rem .5rem;font-size:.78rem;font-weight:650;text-align:left}.severity-error{color:var(--accent)}.severity-warning{color:var(--accent)}.severity-info{color:var(--accent)}.error-description code{overflow-wrap:anywhere}#no-error-matches{color:var(--muted)}.message{font-size:1.15rem}.error-placeholder{border-radius:.2rem;background:color-mix(in srgb,var(--accent),transparent 88%);padding:.08rem .25rem}section,aside{border-bottom:1px solid var(--border);padding-bottom:1rem}
"#;

pub(crate) const DEFAULT_MOBILE_BOUNDARY: &str = "@media screen and (max-width:760px)";
pub(crate) const SELECTED_PACK_BOUNDARY: &str = "/*docli-selected-pack*/";
pub(crate) const DEFAULT_STACKING_BREAKPOINT_PX: u16 = 900;
pub(crate) const DOCUMENT_END: &str = "</body></html>";

pub(crate) const NAV_END: &str = "</nav></aside>";

/// Wrap previously rendered, escaped page content in the same two-pane shell as CLI pages.
pub(crate) fn shell(
    html: &str,
    css: &str,
    extra: &str,
    navigation: &str,
    crumb: &str,
    header_extra: &str,
) -> Result<String, crate::contract::ErrorBody> {
    let stacking_rule = format!(
        "@media(max-width:{DEFAULT_STACKING_BREAKPOINT_PX}px){{aside.pane{{position:static;max-height:none}}}}"
    );
    let title = html
        .split_once("<title>")
        .and_then(|(_, rest)| rest.split_once("</title>"))
        .map(|(value, _)| value)
        .ok_or_else(|| crate::contract::ErrorBody::internal("reference title slot missing"))?;
    let body = html
        .split_once("<main>")
        .and_then(|(_, rest)| rest.split_once("</main>"))
        .map(|(value, _)| value)
        .ok_or_else(|| {
            crate::contract::ErrorBody::internal("reference body or script slot missing")
        })?;
    let scripts = html
        .split_once("</main>")
        .and_then(|(_, rest)| rest.strip_suffix(DOCUMENT_END))
        .ok_or_else(|| {
            crate::contract::ErrorBody::internal("reference body or script slot missing")
        })?;
    Ok(format!("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{title}</title><style>{css}{BASE}{stacking_rule}{extra}</style></head><body><header><a class=\"crumb\" href=\"{crumb}\">Documentation</a><h1>{title}</h1><span class=\"meta\">Reference</span>{header_extra}</header><main><aside class=\"pane\"><nav id=\"tree\">{navigation}{NAV_END}<article class=\"pane\">{body}</article></main>{scripts}{DOCUMENT_END}"))
}

#[cfg(test)]
mod tests {
    use super::{shell, DEFAULT_STACKING_BREAKPOINT_PX};

    #[test]
    fn default_stacking_breakpoint_matches_the_default_pack() {
        let page = "<title>Reference</title><main><article>Details</article></main><script></script></body></html>";
        let style = super::default_style();
        assert!(style.contains(&format!(
            "@media (max-width:{DEFAULT_STACKING_BREAKPOINT_PX}px)"
        )));

        let extra = "/*extra-shell-marker*/";
        let rendered = shell(page, &style, extra, "", "index.html", "").unwrap();
        let base_at = rendered.find(super::BASE).expect("shared base shell rules");
        let stacking_rule = "@media(max-width:900px){aside.pane{position:static;max-height:none}}";
        let stacking_at = rendered
            .find(stacking_rule)
            .expect("literal default stacking rule");
        let extra_at = rendered.find(extra).expect("extra shell rules");
        assert!(base_at < stacking_at && stacking_at < extra_at);
    }

    #[test]
    fn missing_slots_are_typed_errors() {
        for (html, cause) in [
            ("<main>content</main>", "reference title slot missing"),
            (
                "<title>title</title>",
                "reference body or script slot missing",
            ),
            (
                "<title>title</title><main>body</main>",
                "reference body or script slot missing",
            ),
        ] {
            let err = super::shell(html, "", "", "", "", "").unwrap_err();
            assert_eq!(err.code, crate::contract::ErrorCode::Internal);
            assert_eq!(err.details["cause"], cause);
        }
    }
}
