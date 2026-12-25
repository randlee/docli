---
id: f.6b
title: Schema page UX redesign and site style parity
status: ready-for-qa
branch: feature/phase-f-f6b-schema-ux
worktree: ../docli-worktrees/feature/phase-f-f6b-schema-ux
target: integrate/phase-f
---

# Sprint f.6b — Schema page UX redesign and site style parity

## Goal

The operator's f.6 review found the schema pages confusing: comments and table
names were mixed together and the navigation was unclear. This sprint makes the
schema pages, the CLI page and the errors/ pages look like one site. The data
layer (snapshots, diff, rules, history) does not change.

Design reference: [f6b-mock/mock.html](f6b-mock/mock.html), which the operator
approved. It was generated from fixtures/schema/atm-core and real
`docli diff --json` output. Consumer: the f.6b developer. Delete it when f.6b closes.

## Deliverables

1. **One shell.** Schema pages and errors/ pages use the CLI page's shell
   (header with crumb, h1, meta and search; `aside.pane` tree; `article.pane`)
   and its theme tokens from the selected template pack. Shell CSS has one
   source of truth. `reference_style.rs` stops defining its own palette
   (`--surface/--ink/--line/#176b87`). A theme override changes all three
   page families.
2. **Navigation.** The left tree has three groups: Tables, Releases (with
   breaking/review/compatible dots) and Removed tables. The current page is
   marked with `aria-current`. Every page is reachable from the tree.
3. **Overview.** It shows summary stats and a table list with the primary key
   and the release that last changed each table. It also has a relationship
   block diagram: a static, deterministic inline SVG laid out by foreign-key
   depth. Each block is a table name that links to its page, and each arrow
   runs from the referenced table to the table holding the key. Tables with no
   relationships are left out, and if there are no relationships the whole
   section is omitted. The diagram is tested for determinism, escaping and the
   width sweep.
4. **Table page.** It has:
   - a lifecycle pill (since / re-created in);
   - a columns grid with PK/FK/UQ tags and nullability;
   - readable constraints, with unnamed `-` names and sqlite autoindexes hidden;
   - indexes;
   - references and referenced-by;
   - collapsed DDL;
   - a history timeline.
   Empty sections are omitted. Comments render as descriptions, never next to
   table names as if they were names.
5. **Release page.** Changes are grouped as Breaking, Needs review and
   Compatible, then by table. Each change is a plain sentence, with the rule id
   as small secondary text.
6. **Removed-table page.** It shows the last snapshot in which the table
   existed.
7. **Notes only for missing information.** The page shows no generic
   explanatory text (for example "docli could not tell…"). A note is shown
   only where the input lacks information the page needs, and it names what
   is missing, for example "no comment recorded for column X" or "CHECK has
   no definition text".
8. **Input-completeness warnings (operator request).** When a snapshot is
   missing information, `docli` emits a warning. The person or agent who
   prepared the snapshots should be able to fix the input from that warning.
   - Covered gaps: tables or columns without comments; unnamed constraints;
     missing definitions; no history labels.
   - Format: a stable warning code, the location (snapshot, table, field)
     and the fix ("add a COMMENT…", "pass --schema-label").
   - Output: human output on stderr, and a `warnings` array in `--json`.
   - Warnings never change the exit code.

## Acceptance

- Escaping, determinism and the 761/960/1440 width sweep still pass for the
  CLI, schema and errors/ pages. No golden is regenerated to force green.
  Every changed golden is justified in the PR as an intended style change, and
  errors/ filenames stay pinned.
- A test renders the CLI page, a schema page and an errors/ page under one
  theme override, and asserts that all three carry the overridden tokens.
- Warnings are tested in both directions. A planted fixture with each gap
  emits its code; the complete atm-core fixtures emit no false warnings for
  the gaps they don't have.
- atm-core history renders with the change counts pinned in f.3/f.4.

No-Claim: green tests do not prove that the pages look good. That judgment
comes from the operator's review of the rendered atm-core and sc-runtime
pages, and it is the exit gate.
