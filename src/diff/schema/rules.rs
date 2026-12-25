use super::super::report::{Compatibility, RuleRow};
macro_rules! rule {
    ($name:ident, $id:literal, $compat:ident, $summary:literal) => {
        pub const $name: RuleRow = RuleRow {
            id: $id,
            compatibility: Compatibility::$compat,
            summary: $summary,
        };
    };
}
rule!(
    DATABASE_ADDED,
    "SCHEMA.DATABASE.ADDED",
    Compatible,
    "database added"
);
rule!(
    DATABASE_REMOVED,
    "SCHEMA.DATABASE.REMOVED",
    Breaking,
    "database removed"
);
rule!(
    ENGINE_ADDED,
    "SCHEMA.ENGINE.ADDED",
    Compatible,
    "engine added"
);
rule!(
    ENGINE_REMOVED,
    "SCHEMA.ENGINE.REMOVED",
    Breaking,
    "engine removed"
);
rule!(TABLE_ADDED, "SCHEMA.TABLE.ADDED", Compatible, "table added");
rule!(
    TABLE_REMOVED,
    "SCHEMA.TABLE.REMOVED",
    Breaking,
    "table removed"
);
rule!(
    TABLE_TYPE_CHANGED,
    "SCHEMA.TABLE.TYPE_CHANGED",
    Unknown,
    "table type changed"
);
rule!(
    COLUMN_ADDED_NULLABLE,
    "SCHEMA.COLUMN.ADDED_NULLABLE",
    Compatible,
    "nullable column added"
);
rule!(
    COLUMN_ADDED_DEFAULTED,
    "SCHEMA.COLUMN.ADDED_DEFAULTED",
    Compatible,
    "required column added with default"
);
rule!(
    COLUMN_ADDED_REQUIRED,
    "SCHEMA.COLUMN.ADDED_REQUIRED",
    Breaking,
    "required column added without default"
);
rule!(
    COLUMN_REMOVED,
    "SCHEMA.COLUMN.REMOVED",
    Breaking,
    "column removed"
);
rule!(
    COLUMN_NULLABLE_RELAXED,
    "SCHEMA.COLUMN.NULLABLE_RELAXED",
    Compatible,
    "column nullability relaxed"
);
rule!(
    COLUMN_NULLABLE_TIGHTENED,
    "SCHEMA.COLUMN.NULLABLE_TIGHTENED",
    Breaking,
    "column nullability tightened"
);
rule!(
    COLUMN_TYPE_CHANGED,
    "SCHEMA.COLUMN.TYPE_CHANGED",
    Unknown,
    "column type changed"
);
rule!(
    COLUMN_DEFAULT_CHANGED,
    "SCHEMA.COLUMN.DEFAULT_CHANGED",
    Unknown,
    "column default changed"
);
rule!(
    COLUMN_COMMENT_CHANGED,
    "SCHEMA.COLUMN.COMMENT_CHANGED",
    Compatible,
    "column comment changed"
);
rule!(
    TABLE_COMMENT_CHANGED,
    "SCHEMA.TABLE.COMMENT_CHANGED",
    Compatible,
    "table comment changed"
);
rule!(INDEX_ADDED, "SCHEMA.INDEX.ADDED", Compatible, "index added");
rule!(
    INDEX_REMOVED,
    "SCHEMA.INDEX.REMOVED",
    Compatible,
    "index removed"
);
rule!(
    INDEX_MODIFIED,
    "SCHEMA.INDEX.MODIFIED",
    Compatible,
    "index definition changed"
);
rule!(
    UNIQUE_ADDED,
    "SCHEMA.UNIQUE.ADDED",
    Breaking,
    "unique key added"
);
rule!(
    UNIQUE_REMOVED,
    "SCHEMA.UNIQUE.REMOVED",
    Compatible,
    "unique key removed"
);
rule!(
    CONSTRAINT_ADDED,
    "SCHEMA.CONSTRAINT.ADDED",
    Breaking,
    "constraint added"
);
rule!(
    CONSTRAINT_REMOVED,
    "SCHEMA.CONSTRAINT.REMOVED",
    Compatible,
    "constraint removed"
);
rule!(
    CONSTRAINT_MODIFIED,
    "SCHEMA.CONSTRAINT.MODIFIED",
    Unknown,
    "constraint definition changed"
);
rule!(
    TRIGGER_ADDED,
    "SCHEMA.TRIGGER.ADDED",
    Unknown,
    "trigger added"
);
rule!(
    TRIGGER_REMOVED,
    "SCHEMA.TRIGGER.REMOVED",
    Unknown,
    "trigger removed"
);
rule!(
    TRIGGER_MODIFIED,
    "SCHEMA.TRIGGER.MODIFIED",
    Unknown,
    "trigger definition changed"
);
rule!(
    OTHER,
    "SCHEMA.OTHER",
    Unknown,
    "unclassified compared attribute changed"
);

pub const RULES: &[&RuleRow] = &[
    &DATABASE_ADDED,
    &DATABASE_REMOVED,
    &ENGINE_ADDED,
    &ENGINE_REMOVED,
    &TABLE_ADDED,
    &TABLE_REMOVED,
    &TABLE_TYPE_CHANGED,
    &COLUMN_ADDED_NULLABLE,
    &COLUMN_ADDED_DEFAULTED,
    &COLUMN_ADDED_REQUIRED,
    &COLUMN_REMOVED,
    &COLUMN_NULLABLE_RELAXED,
    &COLUMN_NULLABLE_TIGHTENED,
    &COLUMN_TYPE_CHANGED,
    &COLUMN_DEFAULT_CHANGED,
    &COLUMN_COMMENT_CHANGED,
    &TABLE_COMMENT_CHANGED,
    &INDEX_ADDED,
    &INDEX_REMOVED,
    &INDEX_MODIFIED,
    &UNIQUE_ADDED,
    &UNIQUE_REMOVED,
    &CONSTRAINT_ADDED,
    &CONSTRAINT_REMOVED,
    &CONSTRAINT_MODIFIED,
    &TRIGGER_ADDED,
    &TRIGGER_REMOVED,
    &TRIGGER_MODIFIED,
    &OTHER,
];
