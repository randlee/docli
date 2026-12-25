use serde::{ser::SerializeStruct, Serialize, Serializer};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Compatibility {
    Compatible,
    Breaking,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ChangeOp {
    Added,
    Removed,
    Modified,
}

#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct RuleRow {
    pub id: &'static str,
    pub compatibility: Compatibility,
    pub summary: &'static str,
}
impl RuleRow {
    pub const fn new(
        id: &'static str,
        compatibility: Compatibility,
        summary: &'static str,
    ) -> Self {
        Self {
            id,
            compatibility,
            summary,
        }
    }
}

#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Change {
    path: Vec<String>,
    op: ChangeOp,
    attribute: Option<String>,
    before: Option<Value>,
    after: Option<Value>,
    rule: &'static RuleRow,
}
impl Change {
    pub(super) fn build(
        path: Vec<String>,
        op: ChangeOp,
        attribute: Option<String>,
        before: Option<Value>,
        after: Option<Value>,
        rule: &'static RuleRow,
    ) -> Self {
        Self {
            path,
            op,
            attribute,
            before,
            after,
            rule,
        }
    }
    pub fn path(&self) -> &[String] {
        &self.path
    }
    pub fn op(&self) -> ChangeOp {
        self.op
    }
    pub fn attribute(&self) -> Option<&str> {
        self.attribute.as_deref()
    }
    pub fn before(&self) -> Option<&Value> {
        self.before.as_ref()
    }
    pub fn after(&self) -> Option<&Value> {
        self.after.as_ref()
    }
    pub fn rule_id(&self) -> &'static str {
        self.rule.id
    }
    pub fn compatibility(&self) -> Compatibility {
        self.rule.compatibility
    }
}
impl Serialize for Change {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("Change", 7)?;
        state.serialize_field("path", &self.path)?;
        state.serialize_field("op", &self.op)?;
        state.serialize_field("attribute", &self.attribute)?;
        state.serialize_field("before", &self.before)?;
        state.serialize_field("after", &self.after)?;
        state.serialize_field("rule", &self.rule.id)?;
        state.serialize_field("compatibility", &self.rule.compatibility)?;
        state.end()
    }
}

#[derive(Clone, Debug, Serialize, Default)]
#[non_exhaustive]
pub struct DiffSummary {
    pub breaking: usize,
    pub unknown: usize,
    pub compatible: usize,
}
impl DiffSummary {
    pub fn new(breaking: usize, unknown: usize, compatible: usize) -> Self {
        Self {
            breaking,
            unknown,
            compatible,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[non_exhaustive]
pub struct DiffReport {
    pub old: String,
    pub new: String,
    pub changes: Vec<Change>,
    pub summary: DiffSummary,
}
impl DiffReport {
    pub fn new(old: String, new: String, changes: Vec<Change>) -> Self {
        let mut summary = DiffSummary::default();
        for change in &changes {
            match change.compatibility() {
                Compatibility::Breaking => summary.breaking += 1,
                Compatibility::Unknown => summary.unknown += 1,
                Compatibility::Compatible => summary.compatible += 1,
            }
        }
        Self {
            old,
            new,
            changes,
            summary,
        }
    }
}
