//! Spec templates — the section catalogue, presets, and skeleton/prompt
//! builders behind the "New Spec" dialog.
//!
//! A spec note is ordinary markdown; this module only decides *which* `##`
//! sections a fresh one starts with and what one-line hint sits under each, so
//! both a human and an AI agent (Claude Code, Devin, …) know what belongs
//! where. Nothing here persists — a created spec is just a [`crate::notes::Note`]
//! whose body is the assembled markdown.

/// One section a spec can contain. `key` is the stable id presets and the
/// dialog's checklist reference; `heading` is the markdown line emitted; `hint`
/// is the italic placeholder written beneath it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpecSection {
    pub key:     &'static str,
    pub heading: &'static str,
    pub hint:    &'static str,
    /// Which checklist grid the section sits in. Physical-part sections get
    /// their own grid so software specs don't wade through them.
    pub group:   SectionGroup,
}

/// The checklist grid a [`SpecSection`] belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionGroup {
    /// Sections for any spec — software features, bugfixes, refactors.
    General,
    /// Sections for a physical 3D part — CAD, 3D printing, machining.
    Part3d,
}

/// Every section the checklist can show, in the canonical order a built spec
/// emits them (selected ones keep this order regardless of when they were
/// ticked). Presets and the dialog both index into this one list.
use SectionGroup::General as G;
use SectionGroup::Part3d as P;

pub const SECTIONS: &[SpecSection] = &[
    SpecSection { key: "overview",     heading: "Overview",                 hint: "One paragraph: what this is and why it's needed.", group: G },
    SpecSection { key: "motivation",   heading: "Motivation",               hint: "Why this change is worth making now.", group: G },
    SpecSection { key: "goals",        heading: "Goals",                    hint: "The outcomes this should achieve.", group: G },
    SpecSection { key: "non_goals",    heading: "Non-Goals / Out of Scope", hint: "What this explicitly does not cover.", group: G },
    SpecSection { key: "scope",        heading: "Scope",                    hint: "Which code is in scope for this change.", group: G },
    SpecSection { key: "context",      heading: "Context / Background",     hint: "Current behavior, constraints, and relevant links.", group: G },
    SpecSection { key: "requirements", heading: "Requirements",             hint: "Functional requirements, as a checklist.", group: G },
    SpecSection { key: "repro",        heading: "Reproduction",             hint: "Exact steps to reproduce the bug.", group: G },
    SpecSection { key: "root_cause",   heading: "Root Cause",               hint: "Why the bug happens.", group: G },
    SpecSection { key: "approach",     heading: "Proposed Approach / Design", hint: "How this should be built.", group: G },
    SpecSection { key: "fix",          heading: "The Fix",                  hint: "What change resolves the issue.", group: G },
    SpecSection { key: "affected",     heading: "Affected Areas / Files",   hint: "Where in the codebase this touches.", group: G },
    SpecSection { key: "data_model",   heading: "Data Model / API / Interfaces", hint: "Schemas, signatures, and message shapes.", group: G },
    // ── Physical 3D part (CAD / printing / machining) ──
    SpecSection { key: "units",          heading: "Units & Coordinate System",     hint: "Unit system (mm/in), the model origin, and which axis is up.", group: P },
    SpecSection { key: "dimensions",     heading: "Envelope & Key Dimensions",     hint: "Overall size limits and the dimensions that matter; link a sketch or drawing.", group: P },
    SpecSection { key: "tolerances",     heading: "Tolerances & Fits",             hint: "General tolerance, the tight ones, and clearance/press fits and hole sizes.", group: P },
    SpecSection { key: "interfaces",     heading: "Mating Parts & Interfaces",     hint: "What it attaches to: hardware, mounting holes, threads, inserts, connectors.", group: P },
    SpecSection { key: "material",       heading: "Material & Finish",             hint: "Material, colour, surface finish, and any post-processing.", group: P },
    SpecSection { key: "loads",          heading: "Loads & Environment",           hint: "Forces, heat, UV, moisture, and chemicals it must survive.", group: P },
    SpecSection { key: "process",        heading: "Manufacturing Process",         hint: "FDM / SLA / SLS printing, machining, or molding, and why.", group: P },
    SpecSection { key: "print_settings", heading: "Print Settings & Orientation",  hint: "Layer height, infill, walls, supports, and build orientation.", group: P },
    SpecSection { key: "dfm",            heading: "Design for Manufacture & Assembly", hint: "Minimum walls, overhangs, part splits, and assembly order.", group: P },
    SpecSection { key: "cad_files",      heading: "CAD Files & Deliverables",      hint: "Source CAD, exports (STEP, STL, 3MF), drawings, naming, and revisions.", group: P },
    SpecSection { key: "inspection",     heading: "Inspection & Fit Check",        hint: "How dimensions and fit get verified: test prints, gauges, trial assembly.", group: P },
    SpecSection { key: "acceptance",   heading: "Acceptance Criteria",      hint: "Testable conditions that define done.", group: G },
    SpecSection { key: "testing",      heading: "Testing Plan",             hint: "Unit, integration, and manual checks.", group: G },
    SpecSection { key: "risks",        heading: "Risks & Open Questions",   hint: "Unknowns to flag rather than guess.", group: G },
    SpecSection { key: "rollout",      heading: "Rollout / Migration",      hint: "Flags, backward compatibility, deploy steps.", group: G },
    SpecSection { key: "references",   heading: "References",               hint: "Tickets, docs, and prior art.", group: G },
];

/// A starting set of sections for a kind of spec. Each just pre-ticks a subset
/// of [`SECTIONS`]; the user tweaks from there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecPreset {
    Feature,
    Bugfix,
    Refactor,
    /// A physical part to be modelled in CAD and printed or machined.
    Part3d,
}

impl SpecPreset {
    pub const ALL: &'static [SpecPreset] =
        &[SpecPreset::Feature, SpecPreset::Bugfix, SpecPreset::Refactor, SpecPreset::Part3d];

    /// The preset applied when the dialog first opens.
    pub const DEFAULT: SpecPreset = SpecPreset::Feature;

    pub fn label(self) -> &'static str {
        match self {
            SpecPreset::Feature  => "Feature",
            SpecPreset::Bugfix   => "Bugfix",
            SpecPreset::Refactor => "Refactor",
            SpecPreset::Part3d   => "3D Part",
        }
    }

    /// The section keys this preset ticks, in no particular order (the built
    /// spec re-sorts them into [`SECTIONS`] order regardless).
    pub fn keys(self) -> &'static [&'static str] {
        match self {
            SpecPreset::Feature => &[
                "overview", "goals", "non_goals", "context", "requirements",
                "approach", "affected", "acceptance", "testing", "risks",
            ],
            SpecPreset::Bugfix => &[
                "overview", "repro", "root_cause", "fix", "affected",
                "acceptance", "testing",
            ],
            SpecPreset::Refactor => &[
                "overview", "motivation", "scope", "approach", "affected",
                "risks", "testing",
            ],
            SpecPreset::Part3d => &[
                "overview", "requirements", "units", "dimensions", "tolerances",
                "interfaces", "material", "loads", "process", "print_settings",
                "dfm", "cad_files", "inspection", "risks",
            ],
        }
    }
}

/// Assemble the markdown skeleton for a spec: a `# title`, then each selected
/// section (in [`SECTIONS`] order) as a `## heading` with its italic hint, then
/// any custom sections the user added, in the order they added them.
///
/// `selected` holds section keys; unknown keys are skipped. `custom` holds raw
/// heading text for user-added sections.
pub fn build_skeleton(title: &str, selected: &[String], custom: &[String]) -> String {
    let title = if title.trim().is_empty() { "Untitled Spec" } else { title.trim() };
    let mut out = format!("# {title}\n");

    for s in SECTIONS.iter().filter(|s| selected.iter().any(|k| k == s.key)) {
        out.push_str(&format!("\n## {}\n_{}_\n", s.heading, s.hint));
    }
    for heading in custom.iter().map(|h| h.trim()).filter(|h| !h.is_empty()) {
        out.push_str(&format!("\n## {heading}\n_Describe this section._\n"));
    }
    out
}

/// The prompt handed to Claude for AI-assisted drafting: the synopsis plus the
/// exact sections to fill, so the returned markdown matches the skeleton the
/// user chose. Kept here (not in the UI) so the wording is testable.
pub fn draft_prompt(
    title:    &str,
    synopsis: &str,
    selected: &[String],
    custom:   &[String],
    grounded: bool,
) -> String {
    let title = if title.trim().is_empty() { "Untitled Spec" } else { title.trim() };

    let mut headings: Vec<String> = SECTIONS.iter()
        .filter(|s| selected.iter().any(|k| k == s.key))
        .map(|s| format!("## {} — {}", s.heading, s.hint))
        .collect();
    headings.extend(
        custom.iter().map(|h| h.trim()).filter(|h| !h.is_empty())
            .map(|h| format!("## {h}")),
    );

    let ground = if grounded {
        "You may read the project's files to ground the spec in the real codebase, \
         especially for the \"Affected Areas / Files\" section. "
    } else {
        ""
    };

    // A physical part needs numbers a reader can build from — and the worst
    // failure is a plausible-looking dimension the model made up.
    let physical = SECTIONS.iter()
        .any(|s| s.group == SectionGroup::Part3d && selected.iter().any(|k| k == s.key));
    let physical = if physical {
        "This spec describes a physical part to be modelled in CAD and \
         manufactured (e.g. 3D printed). Give every dimension and tolerance with \
         its units, and never invent a measurement the synopsis doesn't support \
         — list it as an open question instead. "
    } else {
        ""
    };

    format!(
        "Write a technical specification in GitHub-flavored Markdown for another \
         AI coding agent to implement. {physical}{ground}Start with a single `# {title}` \
         heading, then include exactly these sections as `##` headings, in this \
         order, each filled in concretely — no placeholder text:\n\n{}\n\n\
         Base it on this synopsis:\n\n{}\n\n\
         Return only the Markdown spec, nothing else. Where you are unsure, put a \
         note under \"Risks & Open Questions\" rather than inventing detail.",
        headings.join("\n"),
        synopsis.trim(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_reference_only_real_sections() {
        for preset in SpecPreset::ALL {
            for key in preset.keys() {
                assert!(
                    SECTIONS.iter().any(|s| s.key == *key),
                    "{} preset key {key} missing from SECTIONS", preset.label(),
                );
            }
        }
    }

    #[test]
    fn part3d_preset_draws_on_the_physical_sections() {
        let keys = SpecPreset::Part3d.keys();
        let physical: Vec<_> = SECTIONS.iter().filter(|s| s.group == SectionGroup::Part3d).collect();
        assert!(!physical.is_empty());
        for s in physical {
            assert!(keys.contains(&s.key), "3D Part preset should tick {}", s.key);
        }
        // …and no software-only preset ticks a physical section.
        for preset in [SpecPreset::Feature, SpecPreset::Bugfix, SpecPreset::Refactor] {
            for k in preset.keys() {
                let s = SECTIONS.iter().find(|s| s.key == *k).unwrap();
                assert_eq!(s.group, SectionGroup::General, "{} ticks {k}", preset.label());
            }
        }
    }

    #[test]
    fn section_keys_are_unique() {
        for (i, a) in SECTIONS.iter().enumerate() {
            assert!(SECTIONS[i + 1..].iter().all(|b| b.key != a.key), "duplicate key {}", a.key);
        }
    }

    #[test]
    fn skeleton_emits_selected_sections_in_canonical_order() {
        // Pass keys out of canonical order; the output must still be ordered.
        let selected = vec!["approach".to_string(), "overview".to_string()];
        let md = build_skeleton("My Feature", &selected, &[]);
        let overview_at = md.find("## Overview").unwrap();
        let approach_at = md.find("## Proposed Approach").unwrap();
        assert!(overview_at < approach_at, "Overview should precede Approach");
        assert!(md.starts_with("# My Feature\n"));
    }

    #[test]
    fn skeleton_appends_custom_sections() {
        let md = build_skeleton("S", &["overview".to_string()], &["Deployment".to_string(), "  ".to_string()]);
        assert!(md.contains("## Deployment"));
        // A blank custom heading is dropped.
        assert_eq!(md.matches("## ").count(), 2);
    }

    #[test]
    fn empty_title_falls_back() {
        let md = build_skeleton("   ", &[], &[]);
        assert!(md.starts_with("# Untitled Spec\n"));
    }

    #[test]
    fn draft_prompt_lists_selected_headings_and_synopsis() {
        let p = draft_prompt("T", "do a thing", &["goals".to_string()], &[], false);
        assert!(p.contains("## Goals"));
        assert!(p.contains("do a thing"));
        assert!(!p.contains("read the project's files"));
        let g = draft_prompt("T", "s", &[], &[], true);
        assert!(g.contains("read the project's files"));
        assert!(!p.contains("physical part"));
        let d3 = draft_prompt("T", "s", &["tolerances".to_string()], &[], false);
        assert!(d3.contains("physical part") && d3.contains("## Tolerances & Fits"));
    }
}
