//! HTML template packs.
//!
//! The bundled `default` and `cli-doc` packs are compiled into the binary with
//! [`include_dir`]. [`resolve_pack`] also loads a pack directory from disk.
//! [`render_pack`] fills `page.html.j2` and `style.css.j2` with MiniJinja.
//! `templates/html/_skeleton/` is an author starter: it validates from disk and
//! is not a bundled id.
//!
//! Embedded-default failures are `DOCLI.INTERNAL` (the pack is not read from
//! disk). A filesystem read failure is `DOCLI.IO`. A filesystem pack whose
//! manifest or templates do not compile, or that fails while rendering, is
//! `DOCLI.TEMPLATE_INVALID`. An unknown bundled id is `DOCLI.TEMPLATE_NOT_FOUND`.
//! [`PackResolveError::suggested_action`] and [`RenderError::suggested_action`]
//! name list/validate recovery. An embedded pack that fails while rendering
//! stays `DOCLI.INTERNAL`.
//! The embedded-default path stores [`PackResolveError::cause`] and does not
//! copy [`Display`] into that cause.
//!
//! # Examples
//!
//! ```
//! use docli::schema::CliModel;
//! use docli::templates::{render_pack, resolve_pack, RenderContext, TemplateRef, ThemeMap};
//!
//! let model: CliModel = serde_json::from_str(r#"{"name":"demo"}"#)?;
//! let pack = resolve_pack(&TemplateRef::bundled_default())?;
//! let theme = ThemeMap::defaults(&pack);
//! let html = render_pack(&pack, &model, &theme, &RenderContext::default())?;
//! assert!(html.contains("demo CLI Reference"));
//! Ok::<(), Box<dyn std::error::Error>>(())
//! ```

pub(crate) mod page;

pub(crate) fn embed_json(value: &impl serde::Serialize) -> Result<String, serde_json::Error> {
    page::embed_json(value)
}

use std::backtrace::Backtrace;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};
use std::path::{Path, PathBuf};

use include_dir::{include_dir, Dir};
use minijinja::syntax::SyntaxConfig;
use minijinja::value::{Serde, Value};
use minijinja::{context, Environment, UndefinedBehavior};
use serde::{Deserialize, Serialize};

use crate::schema::{CliModel, SeeAlso};

const DEFAULT_PACK_ID: &str = "default";
const CLI_DOC_PACK_ID: &str = "cli-doc";

/// Recovery sentence for a damaged embedded pack (`DOCLI.INTERNAL`).
pub(crate) const EMBEDDED_PACK_RECOVERY: &str =
    "Retry or report a bug — an embedded template pack failed to load";
const MANIFEST_FILE: &str = "template.toml";
const PAGE_FILE: &str = "page.html.j2";
const STYLE_FILE: &str = "style.css.j2";
const SCRIPT_FILE: &str = "script.js";

static DEFAULT_PACK: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/templates/html/default");
static CLI_DOC_PACK: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/templates/html/cli-doc");

/// A bundled pack id compiled into this binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BundledPackId {
    /// The embedded `default` pack.
    Default,
    /// The embedded `cli-doc` pack.
    CliDoc,
}

impl BundledPackId {
    /// Stable id string for this pack.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => DEFAULT_PACK_ID,
            Self::CliDoc => CLI_DOC_PACK_ID,
        }
    }

    /// Bundled packs in `templates list` order.
    ///
    /// `default` is first, then `cli-doc`. `_skeleton` is not a bundled id.
    pub const fn all() -> [Self; 2] {
        [Self::Default, Self::CliDoc]
    }

    /// Accept only ids that are compiled into this binary.
    ///
    /// Parses [`PackId`] once. Callers that already hold a [`PackId`] use
    /// [`PackId::to_bundled`] instead of parsing again.
    ///
    /// # Errors
    ///
    /// Returns [`PackResolveError`] when `id` is not a pack id or is not embedded.
    pub fn try_from_str(id: &str) -> Result<Self, PackResolveError> {
        let pack_id = PackId::new(id).map_err(|_| PackResolveError::not_bundled(id))?;
        pack_id
            .to_bundled()
            .ok_or_else(|| PackResolveError::not_bundled(id))
    }

    fn embedded_dir(self) -> &'static Dir<'static> {
        match self {
            Self::Default => &DEFAULT_PACK,
            Self::CliDoc => &CLI_DOC_PACK,
        }
    }
}

/// A validated template pack id.
///
/// Parsed once from a non-path `--template` selector or from `template.toml`.
/// An id that starts with `_` stays valid so `templates validate` can load an
/// author starter. [`Self::excluded_from_list`] is the only list filter for
/// that prefix.
///
/// # Examples
///
/// ```
/// use docli::templates::PackId;
///
/// let id = PackId::new("cli-doc")?;
/// assert!(!id.excluded_from_list());
/// assert!(PackId::new("_skeleton")?.excluded_from_list());
/// Ok::<(), docli::templates::PackIdError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct PackId(String);

impl PackId {
    /// Parse `id` as a pack id.
    ///
    /// # Errors
    ///
    /// Returns [`PackIdError`] when `id` is empty or is a path (a separator,
    /// `.`, or `..`).
    pub fn new(id: impl Into<String>) -> Result<Self, PackIdError> {
        let id = id.into();
        if id.is_empty() {
            return Err(PackIdError::Empty);
        }
        if id.contains('/') || id.contains('\\') || id == "." || id == ".." {
            return Err(PackIdError::Path);
        }
        Ok(Self(id))
    }

    /// Borrow the id text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether `templates list` omits this id.
    ///
    /// Author starters and any other id that starts with `_` are omitted
    /// (`REQ-DOCLI-HTML-009`).
    pub fn excluded_from_list(&self) -> bool {
        self.0.starts_with('_')
    }

    /// Bundled pack when this id is compiled into the binary.
    pub fn to_bundled(&self) -> Option<BundledPackId> {
        match self.0.as_str() {
            DEFAULT_PACK_ID => Some(BundledPackId::Default),
            CLI_DOC_PACK_ID => Some(BundledPackId::CliDoc),
            _ => None,
        }
    }
}

impl Display for PackId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for PackId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::str::FromStr for PackId {
    type Err = PackIdError;

    fn from_str(id: &str) -> Result<Self, Self::Err> {
        Self::new(id)
    }
}

impl<'de> Deserialize<'de> for PackId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        Self::new(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// Why [`PackId::new`] rejected text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackIdError {
    /// The id was empty.
    Empty,
    /// The id is a path (separator, `.`, or `..`).
    Path,
}

impl Display for PackIdError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => f.write_str("pack id must not be empty"),
            Self::Path => f.write_str("pack id must not be a path"),
        }
    }
}

impl std::error::Error for PackIdError {}

/// Bundled pack id or a filesystem pack directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateRef {
    /// Pack compiled into this binary. Phase B embeds `default` and `cli-doc`.
    Bundled(BundledPackId),
    /// Directory that contains `template.toml`, `page.html.j2`, `style.css.j2`,
    /// and `script.js`.
    Dir(PathBuf),
}

impl TemplateRef {
    /// The embedded `default` pack.
    pub fn bundled_default() -> Self {
        Self::Bundled(BundledPackId::Default)
    }

    /// A compiled-in pack.
    pub fn bundled(id: BundledPackId) -> Self {
        Self::Bundled(id)
    }

    /// A bundled pack id such as `default` or `cli-doc`.
    ///
    /// # Errors
    ///
    /// Returns [`PackResolveError`] when `id` is not embedded.
    pub fn try_bundled(id: &str) -> Result<Self, PackResolveError> {
        Ok(Self::Bundled(BundledPackId::try_from_str(id)?))
    }

    /// A bundled pack from an id already parsed at the CLI or manifest boundary.
    ///
    /// # Errors
    ///
    /// Returns [`PackResolveError`] when `id` is not embedded.
    pub fn from_pack_id(id: &PackId) -> Result<Self, PackResolveError> {
        id.to_bundled()
            .map(Self::Bundled)
            .ok_or_else(|| PackResolveError::not_bundled(id.as_str()))
    }

    /// A pack directory on disk.
    pub fn dir(path: impl Into<PathBuf>) -> Self {
        Self::Dir(path.into())
    }
}

/// One `theme_schema` entry from `template.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeKeySpec {
    /// Schema type, for example `color` or `string`.
    #[serde(rename = "type")]
    pub value_type: String,
    /// Value used when the caller does not override this key.
    pub default: String,
    /// Human description of the key.
    #[serde(default)]
    pub description: String,
}

/// Parsed `template.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateManifest {
    /// Stable pack id.
    pub id: PackId,
    /// Display name.
    pub name: String,
    /// Pack version string.
    pub version: String,
    /// One-line description of the pack.
    pub description: String,
    /// Oldest docli version this pack claims to support.
    #[serde(default)]
    pub min_docli: Option<String>,
    /// Theme keys in AUTHOR.md object form.
    pub theme_schema: BTreeMap<String, ThemeKeySpec>,
}

/// Where a pack's templates were loaded.
///
/// Render failures use this so a directory pack is `DOCLI.TEMPLATE_INVALID`
/// and an embedded pack stays `DOCLI.INTERNAL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PackOrigin {
    Embedded,
    Directory,
}

/// A loaded pack ready to render.
///
/// `page.html.j2` and `style.css.j2` are compiled into a MiniJinja environment
/// once, when the pack is loaded. [`render_pack`] reuses that environment.
/// Theme defaults are captured at the same time so an empty override map can
/// borrow them.
#[derive(Clone)]
pub struct Pack {
    /// Parsed manifest.
    pub manifest: TemplateManifest,
    /// `page.html.j2` source.
    pub page_template: String,
    /// `style.css.j2` source.
    pub style_template: String,
    /// Optional index template source.
    pub index_template: Option<String>,
    /// `script.js` source, inserted verbatim.
    pub script: String,
    single_script: Option<String>,
    env: Environment<'static>,
    /// `theme_schema` defaults, fixed when the pack was loaded.
    defaults: ThemeMap,
    origin: PackOrigin,
}

impl std::fmt::Debug for Pack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pack")
            .field("manifest", &self.manifest)
            .field("page_template", &self.page_template)
            .field("style_template", &self.style_template)
            .field("script", &self.script)
            .field("single_script", &self.single_script)
            .field("origin", &self.origin)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Pack {
    fn eq(&self, other: &Self) -> bool {
        self.manifest == other.manifest
            && self.page_template == other.page_template
            && self.style_template == other.style_template
            && self.index_template == other.index_template
            && self.script == other.script
            && self.single_script == other.single_script
            && self.origin == other.origin
    }
}

impl Eq for Pack {}

/// Theme values passed to `style.css.j2`.
///
/// Keys match `theme_schema`. Missing keys are filled from schema defaults
/// when the pack is rendered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct ThemeMap(BTreeMap<String, String>);

impl ThemeMap {
    /// An empty override map. Render fills every key from the pack defaults.
    pub fn new() -> Self {
        Self(BTreeMap::new())
    }

    /// Defaults captured from `pack`'s `theme_schema` when the pack was loaded.
    pub fn defaults(pack: &Pack) -> Self {
        pack.defaults.clone()
    }

    fn from_schema(schema: &BTreeMap<String, ThemeKeySpec>) -> Self {
        Self(
            schema
                .iter()
                .map(|(key, spec)| (key.clone(), spec.default.clone()))
                .collect(),
        )
    }

    /// Set one theme key.
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.0.insert(key.into(), value.into());
    }

    /// Borrow the value for `key` when the caller set it.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }
}

impl Default for ThemeMap {
    fn default() -> Self {
        Self::new()
    }
}

/// Failure loading a pack.
///
/// Filesystem reads are `DOCLI.IO`. Invalid filesystem manifests and templates
/// that do not compile are `DOCLI.TEMPLATE_INVALID`. Unknown bundled ids are
/// `DOCLI.TEMPLATE_NOT_FOUND`. A damaged embedded pack stays `DOCLI.INTERNAL`.
/// [`suggested_action`] names the recovery step.
#[derive(Debug)]
pub struct PackResolveError {
    kind: PackResolveKind,
    backtrace: Backtrace,
}

#[derive(Debug)]
enum PackResolveKind {
    NotBundled {
        id: String,
    },
    Embedded {
        cause: String,
    },
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Invalid {
        path: PathBuf,
        cause: String,
    },
}

impl PackResolveError {
    /// Selector that is not an embedded pack id.
    ///
    /// Callers that already parsed a [`PackId`] use [`TemplateRef::from_pack_id`].
    pub(crate) fn unknown_id(id: impl Into<String>) -> Self {
        Self::not_bundled(id)
    }

    fn not_bundled(id: impl Into<String>) -> Self {
        Self {
            kind: PackResolveKind::NotBundled { id: id.into() },
            backtrace: Backtrace::capture(),
        }
    }

    fn embedded(cause: impl Into<String>) -> Self {
        Self {
            kind: PackResolveKind::Embedded {
                cause: cause.into(),
            },
            backtrace: Backtrace::capture(),
        }
    }

    fn io(path: PathBuf, source: std::io::Error) -> Self {
        Self {
            kind: PackResolveKind::Io { path, source },
            backtrace: Backtrace::capture(),
        }
    }

    fn invalid(path: PathBuf, cause: impl Into<String>) -> Self {
        Self {
            kind: PackResolveKind::Invalid {
                path,
                cause: cause.into(),
            },
            backtrace: Backtrace::capture(),
        }
    }

    /// Whether this failure is a filesystem read.
    pub fn is_io(&self) -> bool {
        matches!(self.kind, PackResolveKind::Io { .. })
    }

    /// Whether `id` is not one of the packs compiled into the binary.
    pub fn is_not_bundled(&self) -> bool {
        matches!(self.kind, PackResolveKind::NotBundled { .. })
    }

    /// Stable `DOCLI.*` code for envelope mapping.
    ///
    /// Invalid filesystem packs are `DOCLI.TEMPLATE_INVALID`. Reads stay
    /// `DOCLI.IO`. Unknown bundled ids are `DOCLI.TEMPLATE_NOT_FOUND`.
    /// Embedded damage stays `DOCLI.INTERNAL`.
    pub fn machine_code(&self) -> &'static str {
        match self.kind {
            PackResolveKind::Io { .. } => "DOCLI.IO",
            PackResolveKind::Invalid { .. } => "DOCLI.TEMPLATE_INVALID",
            PackResolveKind::NotBundled { .. } => "DOCLI.TEMPLATE_NOT_FOUND",
            PackResolveKind::Embedded { .. } => "DOCLI.INTERNAL",
        }
    }

    /// Pack id when this failure is an unknown bundled id.
    pub fn not_bundled_id(&self) -> Option<&str> {
        match &self.kind {
            PackResolveKind::NotBundled { id } => Some(id),
            PackResolveKind::Embedded { .. }
            | PackResolveKind::Io { .. }
            | PackResolveKind::Invalid { .. } => None,
        }
    }

    /// Path of a filesystem read or invalid-pack failure.
    pub fn failed_path(&self) -> Option<&Path> {
        match &self.kind {
            PackResolveKind::Io { path, .. } | PackResolveKind::Invalid { path, .. } => Some(path),
            PackResolveKind::NotBundled { .. } | PackResolveKind::Embedded { .. } => None,
        }
    }

    /// Underlying I/O error text, without the path prefix [`Self::cause`] adds.
    pub fn io_message(&self) -> Option<String> {
        match &self.kind {
            PackResolveKind::Io { source, .. } => Some(source.to_string()),
            PackResolveKind::NotBundled { .. }
            | PackResolveKind::Embedded { .. }
            | PackResolveKind::Invalid { .. } => None,
        }
    }

    /// One recovery sentence for operators and automation.
    pub fn suggested_action(&self) -> String {
        match &self.kind {
            PackResolveKind::NotBundled { id } => format!(
                "Run `docli templates list --json` and pass a bundled id such as default or cli-doc instead of {id}"
            ),
            PackResolveKind::Invalid { path, .. } => format!(
                "Run `docli templates validate {} --json` and fix template.toml and the pack templates",
                path.display()
            ),
            PackResolveKind::Io { path, .. } => {
                format!("Check that {} exists and is readable", path.display())
            }
            PackResolveKind::Embedded { .. } => EMBEDDED_PACK_RECOVERY.to_owned(),
        }
    }

    /// Captured backtrace from the point of failure.
    pub fn backtrace(&self) -> &Backtrace {
        &self.backtrace
    }

    /// One-line cause suitable for an envelope `details.cause`.
    pub fn cause(&self) -> String {
        match &self.kind {
            PackResolveKind::NotBundled { id } => format!("bundled template pack not found: {id}"),
            PackResolveKind::Embedded { cause } => cause.clone(),
            PackResolveKind::Invalid { path, cause } => {
                format!("{}: {cause}", path.display())
            }
            PackResolveKind::Io { path, source } => {
                format!("failed to read {}: {source}", path.display())
            }
        }
    }
}

impl Display for PackResolveError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        // Recovery stays on [`Self::suggested_action`]. [`Self::cause`] is the
        // envelope `details.cause` and must stay free of that sentence.
        f.write_str(&self.cause())
    }
}

impl std::error::Error for PackResolveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.kind {
            PackResolveKind::Io { source, .. } => Some(source),
            PackResolveKind::NotBundled { .. }
            | PackResolveKind::Embedded { .. }
            | PackResolveKind::Invalid { .. } => None,
        }
    }
}

/// Failure rendering a pack that already resolved.
///
/// Directory packs are `DOCLI.TEMPLATE_INVALID` and name `templates validate`.
/// Embedded packs stay `DOCLI.INTERNAL`. The recovery sentence stays on
/// [`Self::suggested_action`] so [`Self::cause`] can be copied into
/// `details.cause`.
#[derive(Debug)]
pub struct RenderError {
    cause: String,
    kind: RenderFailureKind,
    backtrace: Backtrace,
}

#[derive(Debug)]
enum RenderFailureKind {
    Embedded,
    Directory { pack_id: PackId },
}

impl RenderError {
    /// Classify `cause` from the pack that was loaded.
    pub(crate) fn from_pack(pack: &Pack, cause: impl Into<String>) -> Self {
        let kind = match pack.origin {
            PackOrigin::Embedded => RenderFailureKind::Embedded,
            PackOrigin::Directory => RenderFailureKind::Directory {
                pack_id: pack.manifest.id.clone(),
            },
        };
        Self {
            cause: cause.into(),
            kind,
            backtrace: Backtrace::capture(),
        }
    }

    /// Stable `DOCLI.*` code for envelope mapping.
    ///
    /// Directory packs are `DOCLI.TEMPLATE_INVALID`. Embedded packs are
    /// `DOCLI.INTERNAL`.
    pub fn machine_code(&self) -> &'static str {
        match self.kind {
            RenderFailureKind::Embedded => "DOCLI.INTERNAL",
            RenderFailureKind::Directory { .. } => "DOCLI.TEMPLATE_INVALID",
        }
    }

    /// Template engine message.
    pub fn cause(&self) -> &str {
        &self.cause
    }

    /// One recovery sentence for operators and automation.
    ///
    /// Directory packs name `docli templates validate` for this pack id.
    /// Embedded packs use the same sentence as a damaged embedded pack.
    pub fn suggested_action(&self) -> String {
        match &self.kind {
            RenderFailureKind::Embedded => EMBEDDED_PACK_RECOVERY.to_owned(),
            RenderFailureKind::Directory { pack_id } => format!(
                "Run `docli templates validate` on the `{pack_id}` template pack and fix the reported issue"
            ),
        }
    }

    /// Captured backtrace from the point of failure.
    pub fn backtrace(&self) -> &Backtrace {
        &self.backtrace
    }
}

impl Display for RenderError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.cause)
    }
}

impl std::error::Error for RenderError {}

/// Embedded-default render failure.
///
/// The bundled pack does not touch the filesystem, so this is always
/// `DOCLI.INTERNAL`.
#[derive(Debug)]
pub struct EmbeddedDefaultError {
    cause: String,
    backtrace: Backtrace,
}

impl EmbeddedDefaultError {
    pub(crate) fn internal(cause: impl Into<String>) -> Self {
        Self {
            cause: cause.into(),
            backtrace: Backtrace::capture(),
        }
    }

    /// Keeps [`PackResolveError::cause`], not the [`Display`] text.
    fn from_resolve(err: PackResolveError) -> Self {
        Self::internal(err.cause())
    }

    /// Always `DOCLI.INTERNAL`.
    pub fn code(&self) -> &'static str {
        "DOCLI.INTERNAL"
    }

    /// Why the embedded pack could not render.
    pub fn cause(&self) -> &str {
        &self.cause
    }

    /// Recovery sentence for `DOCLI.INTERNAL`.
    pub fn suggested_action(&self) -> &'static str {
        EMBEDDED_PACK_RECOVERY
    }

    /// Captured backtrace from the point of failure.
    pub fn backtrace(&self) -> &Backtrace {
        &self.backtrace
    }
}

impl Display for EmbeddedDefaultError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.cause)
    }
}

impl std::error::Error for EmbeddedDefaultError {}

/// Load a bundled pack or a filesystem pack directory.
///
/// # Errors
///
/// Returns [`PackResolveError`] when a required file cannot be read,
/// `template.toml` is not the expected manifest, or a template fails to compile.
///
/// Unknown bundled ids fail in [`TemplateRef::try_bundled`] as
/// `DOCLI.TEMPLATE_NOT_FOUND`. Invalid filesystem packs are
/// `DOCLI.TEMPLATE_INVALID`.
pub fn resolve_pack(template: &TemplateRef) -> Result<Pack, PackResolveError> {
    match template {
        TemplateRef::Bundled(id) => load_embedded(*id),
        TemplateRef::Dir(path) => load_dir(path),
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SwitcherPage {
    pub name: String,
    pub file: String,
    pub current: bool,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SwitcherSite {
    pub pages: Vec<SwitcherPage>,
}

/// Context reserved for page navigation in subsequent layers.
#[derive(Debug, Clone)]
pub struct RenderContext {
    /// Header navigation link, or `None` to suppress it.
    pub up: Option<UpLink>,
    /// Optional page-template `site.pages` switcher context.
    pub(crate) site: Option<SwitcherSite>,
    /// Emit static anchor ids for index links.
    pub(crate) anchor_ids: bool,
    /// Whether multiple models are being rendered.
    pub(crate) multi_input: bool,
    /// Resolved links keyed by the source command path, in `see_also` order.
    pub(crate) links: BTreeMap<Vec<String>, Vec<ResolvedLink>>,
}

/// Render-only target for one `see_also` entry.
#[derive(Debug, Clone, Default)]
pub struct ResolvedLink {
    /// Local or cross-page anchor or external URL; `None` means unresolved.
    pub href: Option<String>,
    /// Unresolved target details, when no target can be found.
    pub unresolved: Option<UnresolvedLink>,
}

/// An internal link target that could not be found.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct UnresolvedLink {
    /// Space-joined source command path.
    pub from: String,
    /// Explicit target CLI, when supplied.
    pub cli: Option<String>,
    /// Target command path.
    pub command: Vec<String>,
}

/// Header navigation target supplied by the generate operation.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct UpLink {
    /// URL or relative reference.
    pub href: String,
    /// Visible link text.
    pub label: String,
    /// Whether either up flag was explicitly supplied.
    pub explicit: bool,
}

impl Default for RenderContext {
    fn default() -> Self {
        Self {
            up: Some(UpLink {
                href: "../".into(),
                label: "Documentation".into(),
                explicit: false,
            }),
            site: None,
            anchor_ids: false,
            multi_input: false,
            links: BTreeMap::new(),
        }
    }
}

#[derive(Serialize)]
struct ProjectedCliModel<'a> {
    name: &'a str,
    version: &'a Option<String>,
    description: &'a str,
    long_description: &'a str,
    epilogue: &'a str,
    usage: &'a str,
    options: &'a [crate::schema::OptionSpec],
    arguments: &'a [crate::schema::ArgumentSpec],
    subcommands: Vec<ProjectedCliModel<'a>>,
    sections: &'a crate::schema::Sections,
    see_also: Vec<ProjectedSeeAlso<'a>>,
    error_catalog: &'a [crate::schema::ErrorCodeSpec],
    #[serde(flatten)]
    extra: BTreeMap<&'a str, &'a serde_json::Value>,
}

#[derive(Serialize)]
struct ProjectedSeeAlso<'a> {
    cli: &'a Option<String>,
    command: &'a [String],
    href: &'a Option<String>,
    label: &'a Option<String>,
    resolved_href: Option<&'a str>,
    #[serde(flatten)]
    extra: BTreeMap<&'a str, &'a serde_json::Value>,
}

fn project_model<'a>(model: &'a CliModel, context: &'a RenderContext) -> ProjectedCliModel<'a> {
    fn project_at<'a>(
        model: &'a CliModel,
        path: &mut Vec<String>,
        links: &'a BTreeMap<Vec<String>, Vec<ResolvedLink>>,
    ) -> ProjectedCliModel<'a> {
        path.push(model.name.clone());
        let resolved = links.get(path);
        let see_also = model
            .see_also
            .iter()
            .enumerate()
            .map(|(index, item)| project_link(item, resolved.and_then(|items| items.get(index))))
            .collect();
        let subcommands = model
            .subcommands
            .iter()
            .map(|child| project_at(child, path, links))
            .collect();
        let extra = model
            .extra
            .iter()
            .map(|(key, value)| (key.as_str(), value))
            .collect();
        path.pop();
        ProjectedCliModel {
            name: &model.name,
            version: &model.version,
            description: &model.description,
            long_description: &model.long_description,
            epilogue: &model.epilogue,
            usage: &model.usage,
            options: &model.options,
            arguments: &model.arguments,
            subcommands,
            sections: &model.sections,
            see_also,
            error_catalog: &model.error_catalog,
            extra,
        }
    }

    fn project_link<'a>(
        item: &'a SeeAlso,
        resolved: Option<&'a ResolvedLink>,
    ) -> ProjectedSeeAlso<'a> {
        ProjectedSeeAlso {
            cli: &item.cli,
            command: &item.command,
            href: &item.href,
            label: &item.label,
            resolved_href: resolved.and_then(|link| link.href.as_deref()),
            extra: item
                .extra
                .iter()
                .filter(|(key, _)| key.as_str() != "resolved_href")
                .map(|(key, value)| (key.as_str(), value))
                .collect(),
        }
    }

    project_at(model, &mut Vec::new(), &context.links)
}

/// One page in a generated index.
#[derive(Debug, Clone, Serialize)]
pub struct IndexEntry {
    /// Display name.
    pub name: String,
    /// Relative page filename.
    pub file: String,
    /// Version when supplied.
    pub version: Option<String>,
    /// Short description.
    pub description: String,
    /// Top-level usage.
    pub usage: String,
    /// Top-level subcommands.
    pub subcommands: Vec<IndexSubcommand>,
}
/// Link to a top-level subcommand.
#[derive(Debug, Clone, Serialize)]
pub struct IndexSubcommand {
    /// Command name.
    pub name: String,
    /// Anchor on its page.
    pub anchor: String,
}

/// Render an index using the selected pack and theme.
///
/// # Errors
/// Returns a pack render error if the template cannot render.
pub fn render_index_pack(
    pack: &Pack,
    entries: &[IndexEntry],
    theme: &ThemeMap,
    title: &str,
    index: &str,
) -> Result<String, RenderError> {
    let theme = merge_theme(pack, theme);
    let style = pack
        .env
        .get_template("style.css.j2")
        .and_then(|t| t.render(context! { theme => Serde(theme.as_ref()) }))
        .map_err(|e| RenderError::from_pack(pack, e.to_string()))?;
    let pages: Vec<_> = entries.iter().map(|e| serde_json::json!({"name":e.name,"file":e.file,"version":e.version,"description":e.description})).collect();
    let data = serde_json::json!({"index": index, "pages": pages});
    let site_json = embed_json(&data).map_err(|e| RenderError::from_pack(pack, e.to_string()))?;
    pack.env
        .get_template("index.html.j2")
        .and_then(|t| {
            t.render(context! {
                site => context! { title => title, index => index, pages => Serde(entries) },
                site_json => Value::from_safe_string(site_json),
                style => Value::from_safe_string(style), theme => Serde(theme.as_ref()),
            })
        })
        .map_err(|e| RenderError::from_pack(pack, e.to_string()))
}

/// Render the selected pack's stylesheet for reference pages using the same theme merge as CLI pages.
pub(crate) fn render_style(pack: &Pack, overrides: &ThemeMap) -> Result<String, RenderError> {
    let theme = merge_theme(pack, overrides);
    pack.env
        .get_template("style.css.j2")
        .and_then(|template| template.render(context! { theme => Serde(theme.as_ref()) }))
        .map_err(|error| RenderError::from_pack(pack, error.to_string()))
}

/// Render `pack` for `model` with `theme` overrides on top of schema defaults.
///
/// The context includes `model`, `model_json`, `search_json`, `theme`,
/// `title`, `generator`, `version`, the rendered stylesheet, the pack script,
/// and the static command tree.
///
/// # Errors
///
/// Returns [`RenderError`] when rendering fails, for example a theme key that
/// is still missing after defaults are applied. A directory pack reports
/// `DOCLI.TEMPLATE_INVALID` and [`RenderError::suggested_action`] names
/// `templates validate`. An embedded pack reports `DOCLI.INTERNAL`. Parse
/// failures are reported by [`resolve_pack`].
pub fn render_pack(
    pack: &Pack,
    model: &CliModel,
    theme: &ThemeMap,
    context: &RenderContext,
) -> Result<String, RenderError> {
    let theme = merge_theme(pack, theme);
    let env = &pack.env;

    let style = env
        .get_template("style.css.j2")
        .map_err(|err| RenderError::from_pack(pack, err.to_string()))?
        .render(context! { theme => Serde(theme.as_ref()) })
        .map_err(|err| RenderError::from_pack(pack, err.to_string()))?;

    let version = model.version.clone().unwrap_or_default();
    let generator = format!("docli {}", env!("CARGO_PKG_VERSION"));
    let model_json = embed_json(&project_model(model, context))
        .map_err(|e| RenderError::from_pack(pack, e.to_string()))?;
    let search_json = embed_json(&crate::search::search_index_with_reserved(
        model,
        context.anchor_ids,
    ))
    .map_err(|e| RenderError::from_pack(pack, e.to_string()))?;
    // page.html.j2 is HTML-escaped. Prebuilt markup, CSS, JS, and JSON are
    // already in their final form.
    env.get_template("page.html.j2")
        .map_err(|err| RenderError::from_pack(pack, err.to_string()))?
        .render(context! {
            model => Serde(model),
            model_json => Value::from_safe_string(model_json),
            search_json => Value::from_safe_string(search_json),
            theme => Serde(theme.as_ref()),
            title => model.name.as_str(),
            generator => generator,
            version => version,
            up => Serde(&context.up),
            site => Serde(&context.site),
            multi_input => context.multi_input,
            static_tree => context.anchor_ids,
            tree => Value::from_safe_string(if context.anchor_ids { page::render_tree_with_ids(model, true) } else { page::render_tree(model) }),
            style => Value::from_safe_string(style),
            script => Value::from_safe_string(if context.anchor_ids { format!("globalThis.__docliReserveAnchors = true;\n{}", pack.script) } else { pack.single_script.as_ref().unwrap_or(&pack.script).clone() }),
        })
        .map_err(|err| RenderError::from_pack(pack, err.to_string()))
}

/// Render the embedded `default` pack with its default theme.
///
/// # Errors
///
/// Returns [`EmbeddedDefaultError`] (`DOCLI.INTERNAL`) when the compiled-in
/// pack cannot be resolved or rendered.
pub(crate) fn render_embedded_default(model: &CliModel) -> Result<String, EmbeddedDefaultError> {
    let pack = resolve_pack(&TemplateRef::bundled_default())
        .map_err(EmbeddedDefaultError::from_resolve)?;
    // No overrides: [`render_pack`] borrows the defaults captured at load.
    render_pack(&pack, model, &ThemeMap::new(), &RenderContext::default())
        .map_err(|err| EmbeddedDefaultError::internal(err.cause()))
}

/// Directory for optional extra packs: `<prefix>/share/docli/templates`.
///
/// `prefix` is the parent of the directory that contains this executable
/// (`…/bin/docli` → `…/share/docli/templates`). The embedded `default` pack is
/// not loaded from this directory. The path is absolute when the executable
/// path is known; it does not need to exist.
pub fn install_root() -> PathBuf {
    let relative = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|bin| bin.join("../share/docli/templates")))
        .unwrap_or_else(|| PathBuf::from("share/docli/templates"));
    std::path::absolute(&relative).unwrap_or(relative)
}

/// Schema defaults, with `theme` overrides applied.
///
/// An empty override map borrows the defaults captured at load. A non-empty
/// map clones those defaults and replaces the keys the caller set.
fn merge_theme<'a>(pack: &'a Pack, theme: &'a ThemeMap) -> Cow<'a, ThemeMap> {
    if theme.0.is_empty() {
        return Cow::Borrowed(&pack.defaults);
    }
    let mut merged = pack.defaults.clone();
    for (key, value) in &theme.0 {
        merged.0.insert(key.clone(), value.clone());
    }
    Cow::Owned(merged)
}

fn load_embedded(id: BundledPackId) -> Result<Pack, PackResolveError> {
    let manifest_text = embedded_file(id, MANIFEST_FILE)?;
    let manifest = parse_manifest(&manifest_text, Path::new(MANIFEST_FILE), true)?;
    if manifest.id.as_str() != id.as_str() {
        return Err(PackResolveError::embedded(format!(
            "embedded pack id is {}, expected {}",
            manifest.id,
            id.as_str()
        )));
    }
    pack_from_sources(
        manifest,
        embedded_file(id, PAGE_FILE)?,
        embedded_file(id, STYLE_FILE)?,
        embedded_file(id, SCRIPT_FILE)?,
        Some(embedded_file(id, "single-script.js")?),
        Some(embedded_file(id, "index.html.j2")?),
        CompileSite::Embedded,
    )
}

fn load_dir(dir: &Path) -> Result<Pack, PackResolveError> {
    let manifest_path = dir.join(MANIFEST_FILE);
    let manifest_text = read_required(&manifest_path)?;
    let manifest = parse_manifest(&manifest_text, &manifest_path, false)?;
    pack_from_sources(
        manifest,
        read_required(&dir.join(PAGE_FILE))?,
        read_required(&dir.join(STYLE_FILE))?,
        read_required(&dir.join(SCRIPT_FILE))?,
        match std::fs::read_to_string(dir.join("single-script.js")) {
            Ok(value) => Some(value),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(PackResolveError::io(dir.join("single-script.js"), error)),
        },
        match std::fs::read_to_string(dir.join("index.html.j2")) {
            Ok(value) => Some(value),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(PackResolveError::io(dir.join("index.html.j2"), error)),
        },
        CompileSite::Dir(dir),
    )
}

/// Where a pack's templates were loaded, so compile failures keep the right code.
enum CompileSite<'a> {
    Embedded,
    Dir(&'a Path),
}

fn pack_from_sources(
    manifest: TemplateManifest,
    page_template: String,
    style_template: String,
    script: String,
    single_script: Option<String>,
    index_template: Option<String>,
    site: CompileSite<'_>,
) -> Result<Pack, PackResolveError> {
    let env = compile_environment(&page_template, &style_template, index_template.as_deref())
        .map_err(|cause| match site {
            CompileSite::Embedded => PackResolveError::embedded(cause),
            CompileSite::Dir(dir) => PackResolveError::invalid(dir.to_path_buf(), cause),
        })?;
    let origin = match site {
        CompileSite::Embedded => PackOrigin::Embedded,
        CompileSite::Dir(_) => PackOrigin::Directory,
    };
    let defaults = ThemeMap::from_schema(&manifest.theme_schema);
    Ok(Pack {
        manifest,
        page_template,
        style_template,
        index_template,
        script,
        single_script,
        env,
        defaults,
        origin,
    })
}

fn compile_environment(
    page_template: &str,
    style_template: &str,
    index_template: Option<&str>,
) -> Result<Environment<'static>, String> {
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.set_syntax(
        SyntaxConfig::builder()
            .keep_trailing_newline(true)
            .build()
            .map_err(|err| err.to_string())?,
    );
    env.add_filter("docli_escape", page::docli_escape);
    // Owned copies live in the environment for its `'static` lifetime. This
    // happens once per load, not on each [`render_pack`] call.
    env.add_template_owned("style.css.j2", style_template.to_owned())
        .map_err(|err| err.to_string())?;
    env.add_template_owned("page.html.j2", page_template.to_owned())
        .map_err(|err| err.to_string())?;
    env.add_template_owned(
        "index.html.j2",
        index_template
            .unwrap_or(include_str!("../../templates/html/default/index.html.j2"))
            .to_owned(),
    )
    .map_err(|err| err.to_string())?;
    Ok(env)
}

fn embedded_file(id: BundledPackId, name: &str) -> Result<String, PackResolveError> {
    let file = id.embedded_dir().get_file(name).ok_or_else(|| {
        PackResolveError::embedded(format!("embedded {} pack is missing {name}", id.as_str()))
    })?;
    file.contents_utf8()
        .map(str::to_owned)
        .ok_or_else(|| PackResolveError::embedded(format!("{name} is not valid UTF-8")))
}

fn read_required(path: &Path) -> Result<String, PackResolveError> {
    std::fs::read_to_string(path).map_err(|source| PackResolveError::io(path.to_path_buf(), source))
}

fn parse_manifest(
    text: &str,
    path: &Path,
    embedded: bool,
) -> Result<TemplateManifest, PackResolveError> {
    toml::from_str(text).map_err(|err| {
        let cause = format!("template.toml: {err}");
        if embedded {
            PackResolveError::embedded(cause)
        } else {
            PackResolveError::invalid(path.to_path_buf(), cause)
        }
    })
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::*;

    fn demo_model() -> CliModel {
        serde_json::from_str(r#"{"name":"a&b<c>d\"e'f/g","version":"1.0"}"#).expect("model")
    }

    #[test]
    fn filesystem_pack_matches_embedded_default() {
        let bundled = resolve_pack(&TemplateRef::bundled_default()).expect("embedded");
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/html/default");
        let from_disk = resolve_pack(&TemplateRef::dir(&dir)).expect("disk");
        let model = demo_model();
        let theme = ThemeMap::defaults(&bundled);
        let bundled_html = render_pack(&bundled, &model, &theme, &RenderContext::default())
            .expect("render embedded");
        let disk_html = render_pack(&from_disk, &model, &theme, &RenderContext::default())
            .expect("render disk");
        assert_eq!(bundled_html, disk_html);
        assert!(bundled_html.contains("id=\"docli-default-pack\""));
        assert!(bundled_html.contains("a&amp;b&lt;c&gt;d&quot;e&#39;f/g"));
        assert!(!bundled_html.contains("&#x27;"));
        assert!(!bundled_html.contains("&#x2f;"));
    }

    #[test]
    fn render_projection_drops_reserved_extra() {
        use crate::ops::{generate, GenerateRequest, InputSource};

        let mut direct: CliModel = serde_json::from_str(
            r##"{"name":"demo","subcommands":[{"name":"a","subcommands":[{"name":"b"}]},{"name":"a-b"}],"see_also":[{"cli":"demo","command":["a","b"],"vendor":"kept"}]}"##,
        )
        .expect("direct model");
        direct.see_also[0].extra.insert(
            "resolved_href".into(),
            serde_json::Value::String("#must-not-leak".into()),
        );
        let direct_html = crate::render::html::render(&direct);
        let direct_json = embedded_model(&direct_html);
        let direct_link = &direct_json["see_also"][0];
        assert_eq!(direct_link["resolved_href"], serde_json::Value::Null);
        assert_eq!(direct_link["vendor"], "kept");
        let embedded = embedded_json_source(&direct_html);
        assert_eq!(embedded.matches("\"resolved_href\"").count(), 1);
        let see_also = embedded.find("\"see_also\"").unwrap();
        let cli = embedded[see_also..].find("\"cli\"").unwrap() + see_also;
        let command = embedded[see_also..].find("\"command\"").unwrap() + see_also;
        let href = embedded[see_also..].find("\"href\"").unwrap() + see_also;
        let label = embedded[see_also..].find("\"label\"").unwrap() + see_also;
        let resolved = embedded[see_also..].find("\"resolved_href\"").unwrap() + see_also;
        let vendor = embedded[see_also..].find("\"vendor\"").unwrap() + see_also;
        assert!(
            cli < command
                && command < href
                && href < label
                && label < resolved
                && resolved < vendor
        );
        assert!(!embedded.contains("#must-not-leak"));

        let temp = tempfile::tempdir().unwrap();
        let input = temp.path().join("model.json");
        let html_dir = temp.path().join("html");
        std::fs::write(
            &input,
            r##"{"name":"demo","subcommands":[{"name":"a","subcommands":[{"name":"b"}]},{"name":"a-b"}],"see_also":[{"cli":"demo","command":["a","b"]},{"command":["a-b"]},{"cli":"demo"},{"href":"https://example.test/guide"}]}"##,
        )
        .unwrap();
        let generated = generate(GenerateRequest {
            strict_links: false,
            html_file: None,
            up_href: None,
            up_label: None,
            no_up_link: false,
            inputs: vec![InputSource::File(input)],
            html_dir: Some(html_dir.clone()),
            preview: false,
            template: None,
            theme: None,
            markdown: None,
            index_name: None,
            index_title: None,
            no_index: false,
            cross_links: false,
            error_catalogs: Vec::new(),
            error_overlays: Vec::new(),
            error_catalog_dir: None,
            schema_dir: None,
            schema_files: Vec::new(),
            schema_membership: None,
            schema_history: Vec::new(),
            schema_label: None,
        });
        assert!(generated.ok);
        let html = std::fs::read_to_string(html_dir.join("index.html")).unwrap();
        let json = embedded_model(&html);
        assert_eq!(json["see_also"][0]["resolved_href"], "#demo-a-b");
        assert_eq!(json["see_also"][1]["resolved_href"], "#demo-a-b-2");
        assert_eq!(json["see_also"][2]["resolved_href"], "#demo");
        assert_eq!(
            json["see_also"][3]["resolved_href"],
            "https://example.test/guide"
        );
    }

    fn embedded_model(html: &str) -> serde_json::Value {
        serde_json::from_str(&embedded_json_source(html)).expect("embedded model JSON")
    }

    fn embedded_json_source(html: &str) -> String {
        let opening = "<script id=\"docli-data\" type=\"application/json\">";
        let start = html.find(opening).expect("docli-data script") + opening.len();
        let end = start + html[start..].find("</script>").expect("closing script");
        html[start..end].to_owned()
    }

    #[test]
    fn theme_override_replaces_default_accent() {
        let pack = resolve_pack(&TemplateRef::bundled_default()).expect("embedded");
        let mut theme = ThemeMap::new();
        theme.insert("accent", "#ff00aa");
        let model = demo_model();
        let html = render_pack(&pack, &model, &theme, &RenderContext::default()).expect("render");
        assert!(html.contains("--accent:#ff00aa"));
        assert!(!html.contains("--accent:#007acc"));
        assert!(html.contains("--accent:#4da3ff"));
    }

    #[test]
    fn empty_theme_borrows_pack_defaults() {
        let pack = resolve_pack(&TemplateRef::bundled_default()).expect("embedded");
        let model = demo_model();
        let empty = ThemeMap::new();
        let merged = merge_theme(&pack, &empty);
        assert!(matches!(merged, Cow::Borrowed(_)));
        assert_eq!(
            render_pack(&pack, &model, &empty, &RenderContext::default()).expect("empty"),
            render_pack(
                &pack,
                &model,
                &ThemeMap::defaults(&pack),
                &RenderContext::default()
            )
            .expect("defaults")
        );
        let mut overrides = ThemeMap::new();
        overrides.insert("accent", "#ff00aa");
        let merged = merge_theme(&pack, &overrides);
        assert!(matches!(merged, Cow::Owned(_)));
        assert_eq!(merged.get("accent"), Some("#ff00aa"));
        assert_eq!(merged.get("accent_dark"), Some("#4da3ff"));
    }

    #[test]
    fn directory_render_failure_is_template_invalid() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let dir = scratch.path();
        std::fs::write(
            dir.join("template.toml"),
            "id = \"custom\"\nname = \"custom\"\nversion = \"1\"\ndescription = \"custom\"\ntheme_schema = {}\n",
        )
        .expect("manifest");
        std::fs::write(dir.join("page.html.j2"), "{{ missing_render_value }}").expect("page");
        std::fs::write(dir.join("style.css.j2"), "body{}\n").expect("style");
        std::fs::write(dir.join("script.js"), "").expect("script");
        let pack = resolve_pack(&TemplateRef::dir(dir)).expect("load");
        let err = render_pack(
            &pack,
            &demo_model(),
            &ThemeMap::new(),
            &RenderContext::default(),
        )
        .expect_err("render");
        assert_eq!(err.machine_code(), "DOCLI.TEMPLATE_INVALID");
        assert!(err.suggested_action().contains("templates validate"));
        assert!(err.suggested_action().contains("custom"));
        assert!(!err.cause().contains("templates validate"));
        assert!(!err.to_string().contains("templates validate"));
        let embedded = resolve_pack(&TemplateRef::bundled_default()).expect("embedded");
        let embedded_err = RenderError::from_pack(&embedded, "missing value");
        assert_eq!(embedded_err.machine_code(), "DOCLI.INTERNAL");
        assert_eq!(embedded_err.suggested_action(), EMBEDDED_PACK_RECOVERY);
        let cli_doc = resolve_pack(&TemplateRef::bundled(BundledPackId::CliDoc)).expect("cli-doc");
        assert_eq!(
            RenderError::from_pack(&cli_doc, "missing value").machine_code(),
            "DOCLI.INTERNAL"
        );
    }

    #[test]
    fn missing_directory_is_io_not_template_code() {
        let missing = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/html/missing-pack");
        let err = resolve_pack(&TemplateRef::dir(missing)).expect_err("missing");
        assert!(err.is_io());
        assert_eq!(err.machine_code(), "DOCLI.IO");
        assert!(!err.to_string().contains("TEMPLATE"));
    }

    #[test]
    fn invalid_manifest_maps_to_template_invalid() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let dir = scratch.path();
        std::fs::write(dir.join("template.toml"), "id = [\n").expect("write");
        let err = resolve_pack(&TemplateRef::dir(dir)).expect_err("invalid");
        assert_eq!(err.machine_code(), "DOCLI.TEMPLATE_INVALID");
        assert!(err.suggested_action().contains("templates validate"));
        assert!(err.cause().contains("template.toml"));
        assert!(!err.cause().contains("templates validate"));
        assert!(err.failed_path().is_some());
    }

    #[test]
    fn uncompilable_directory_template_maps_to_template_invalid() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let dir = scratch.path();
        std::fs::write(
            dir.join("template.toml"),
            "id = \"broken\"\nname = \"broken\"\nversion = \"1\"\ndescription = \"broken\"\ntheme_schema = {}\n",
        )
        .expect("manifest");
        std::fs::write(dir.join("page.html.j2"), "{{ unclosed").expect("page");
        std::fs::write(dir.join("style.css.j2"), "body{}\n").expect("style");
        std::fs::write(dir.join("script.js"), "").expect("script");
        let err = resolve_pack(&TemplateRef::dir(dir)).expect_err("compile");
        assert_eq!(err.machine_code(), "DOCLI.TEMPLATE_INVALID");
        assert!(err.suggested_action().contains("templates validate"));
    }

    #[test]
    fn unknown_bundled_id_maps_to_template_not_found() {
        let err = TemplateRef::try_bundled("not-a-bundled-pack").expect_err("missing id");
        assert!(err.is_not_bundled());
        assert_eq!(err.not_bundled_id(), Some("not-a-bundled-pack"));
        assert_eq!(err.machine_code(), "DOCLI.TEMPLATE_NOT_FOUND");
        assert!(err.suggested_action().contains("templates list"));
        assert!(err.suggested_action().contains("not-a-bundled-pack"));
        let cause = err.cause();
        let wrapped = EmbeddedDefaultError::from_resolve(err);
        assert_eq!(wrapped.cause(), cause);
        assert!(!wrapped.cause().contains("templates list"));
        assert!(matches!(
            TemplateRef::try_bundled("default"),
            Ok(TemplateRef::Bundled(BundledPackId::Default))
        ));
        assert!(matches!(
            TemplateRef::try_bundled("cli-doc"),
            Ok(TemplateRef::Bundled(BundledPackId::CliDoc))
        ));
    }

    #[test]
    fn cli_doc_render_has_layout_markers_absent_from_default() {
        let model = demo_model();
        let cli_doc = resolve_pack(&TemplateRef::bundled(BundledPackId::CliDoc)).expect("cli-doc");
        let default = resolve_pack(&TemplateRef::bundled_default()).expect("default");
        let cli_html = render_pack(
            &cli_doc,
            &model,
            &ThemeMap::defaults(&cli_doc),
            &RenderContext::default(),
        )
        .expect("render");
        let default_html = render_pack(
            &default,
            &model,
            &ThemeMap::defaults(&default),
            &RenderContext::default(),
        )
        .expect("render");
        assert!(cli_html.contains("data-layout=\"two-column\""));
        assert!(cli_html.contains("class=\"option-card\""));
        assert!(cli_html.contains("id=\"docli-data\""));
        assert!(cli_html.contains("id=\"docli-search\""));
        assert!(cli_html.contains("id=\"docli-cli-doc-pack\""));
        assert!(!default_html.contains("data-layout=\"two-column\""));
        assert!(!default_html.contains("option-card"));
        assert!(default_html.contains("id=\"docli-default-pack\""));
        assert_eq!(
            BundledPackId::all().map(BundledPackId::as_str),
            ["default", "cli-doc"]
        );
    }

    #[test]
    fn embedded_default_error_is_internal() {
        let err = EmbeddedDefaultError::internal("broken pack");
        assert_eq!(err.code(), "DOCLI.INTERNAL");
        assert!(!err.code().contains("TEMPLATE"));
        assert!(err.cause().contains("broken pack"));
        assert_eq!(err.suggested_action(), EMBEDDED_PACK_RECOVERY);
        assert!(!err.suggested_action().contains("templates validate"));
    }

    #[test]
    fn pack_id_parses_once_and_owns_list_exclusion() {
        let bundled = PackId::new("default").expect("default");
        assert_eq!(bundled.to_bundled(), Some(BundledPackId::Default));
        assert!(!bundled.excluded_from_list());
        let cli_doc = PackId::new("cli-doc").expect("cli-doc");
        assert_eq!(cli_doc.to_bundled(), Some(BundledPackId::CliDoc));
        let starter = PackId::new("_skeleton").expect("starter");
        assert!(starter.excluded_from_list());
        assert!(starter.to_bundled().is_none());
        let extra = PackId::new("brand").expect("extra");
        assert!(!extra.excluded_from_list());
        assert!(extra.to_bundled().is_none());
        assert_eq!(PackId::new("").unwrap_err(), PackIdError::Empty);
        assert_eq!(PackId::new("a/b").unwrap_err(), PackIdError::Path);
        assert_eq!(PackId::new(r"a\b").unwrap_err(), PackIdError::Path);
        assert_eq!(PackId::new(".").unwrap_err(), PackIdError::Path);
        assert_eq!(PackId::new("..").unwrap_err(), PackIdError::Path);
        assert_eq!(
            BundledPackId::try_from_str("default").expect("bundled"),
            BundledPackId::Default
        );
        assert!(BundledPackId::try_from_str("").is_err());
        assert!(BundledPackId::try_from_str("a/b").is_err());
    }

    #[test]
    fn empty_manifest_id_is_template_invalid() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let dir = scratch.path();
        std::fs::write(
            dir.join("template.toml"),
            "id = \"\"\nname = \"x\"\nversion = \"1\"\ndescription = \"x\"\ntheme_schema = {}\n",
        )
        .expect("manifest");
        std::fs::write(dir.join("page.html.j2"), "ok").expect("page");
        std::fs::write(dir.join("style.css.j2"), "body{}\n").expect("style");
        std::fs::write(dir.join("script.js"), "").expect("script");
        let err = resolve_pack(&TemplateRef::dir(dir)).expect_err("empty id");
        assert_eq!(err.machine_code(), "DOCLI.TEMPLATE_INVALID");
        assert!(err.cause().contains("pack id must not be empty"));
    }
}
