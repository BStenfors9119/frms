//! "New Spec" dialog — pick the sections a spec starts with (optionally let
//! Claude draft it from a synopsis), then create it as a `Spec` note.
//!
//! The created note is ordinary markdown; this dialog only shapes its starting
//! body. See [`crate::spec`] for the section catalogue, presets, and the
//! skeleton/prompt builders, and [`crate::app::SpecDialog`] for the live state.

use iced::{Alignment, Background, Border, Color, Element, Length, Theme};
use iced::widget::{
    button, center, container, mouse_area, opaque, row, scrollable, text, text_input,
    Column, Row, Space,
};

use crate::app::{Message, SpecDialog};
use crate::fonts::{ICON_FONT, UI_FONT};
use crate::spec::{SectionGroup, SpecPreset, SpecSection, SECTIONS};

/// The catalogue sections in one checklist grid, in catalogue order.
fn sections_in(group: SectionGroup) -> impl Iterator<Item = &'static SpecSection> {
    SECTIONS.iter().filter(move |s| s.group == group)
}
use crate::theme::ThemeColors;
use crate::ui::buttons;

const DRAFT_PREVIEW_HEIGHT: f32 = 150.0;
/// Card width — wide enough for a two-column section grid and a one-row footer.
const CARD_WIDTH: f32 = 760.0;

/// Widget id of the title field, so opening the dialog can drop the caret into
/// it (see `Message::SpecDialogOpened`).
pub fn title_input_id() -> text_input::Id {
    text_input::Id::new("spec-title")
}
fn custom_input_id()  -> text_input::Id { text_input::Id::new("spec-custom") }
fn synopsis_input_id() -> text_input::Id { text_input::Id::new("spec-synopsis") }
fn project_dir_input_id() -> text_input::Id { text_input::Id::new("spec-project-dir") }

/// One stop on the spec dialog's keyboard focus ring. The ring is an ordered
/// list of these (see [`focus_targets`]); the app moves an index across them and
/// activates the current one. Kept here so the render path and the key handler
/// read the same source of truth.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpecFocus {
    Title,
    Preset(SpecPreset),
    Clear,
    Section(&'static str),
    CustomInput,
    CustomAdd,
    Synopsis,
    ProjectAccess,
    ProjectDir,
    Browse,
    Draft,
    Cancel,
    Create,
    CreateFromDraft,
    UseBlank,
}

impl SpecFocus {
    /// The text-input id to focus when the ring lands here, or `None` for a
    /// button (which is then reached by blurring every field — see
    /// [`crate::ui::focus`]).
    pub fn text_input_id(self) -> Option<text_input::Id> {
        match self {
            SpecFocus::Title       => Some(title_input_id()),
            SpecFocus::CustomInput => Some(custom_input_id()),
            SpecFocus::Synopsis    => Some(synopsis_input_id()),
            SpecFocus::ProjectDir  => Some(project_dir_input_id()),
            _ => None,
        }
    }

    /// The message activating this control — the same one its button sends, so
    /// the keyboard and mouse paths are identical. Text fields return `None`
    /// (they handle their own keys). Needs `d` for the toggles whose message
    /// depends on current state.
    pub fn activate(self, d: &SpecDialog) -> Option<Message> {
        match self {
            SpecFocus::Title | SpecFocus::CustomInput
            | SpecFocus::Synopsis | SpecFocus::ProjectDir => None,
            SpecFocus::Preset(p)      => Some(Message::SpecPresetToggled(p)),
            SpecFocus::Clear          => Some(Message::SpecSectionsCleared),
            SpecFocus::Section(k)      => Some(Message::SpecSectionToggled(k.to_string())),
            SpecFocus::CustomAdd      => Some(Message::SpecCustomAdded),
            SpecFocus::ProjectAccess  => Some(Message::SpecProjectAccessToggled(!d.project_access)),
            SpecFocus::Browse         => Some(Message::SpecBrowseProjectDir),
            // Mirror the mouse gating: Draft and the create actions are inert
            // while a draft is streaming (a stray Enter shouldn't discard it).
            SpecFocus::Draft          => (!d.drafting).then_some(Message::SpecDraftRequested),
            SpecFocus::Cancel         => Some(Message::SpecDialogClosed),
            SpecFocus::Create | SpecFocus::UseBlank =>
                (!d.drafting).then_some(Message::SpecCreated(false)),
            SpecFocus::CreateFromDraft =>
                (!d.drafting).then_some(Message::SpecCreated(true)),
        }
    }
}

/// Whether the draft is finished and non-empty — i.e. the footer shows the
/// "use draft / blank template" pair instead of a single "Create spec".
fn has_draft(d: &SpecDialog) -> bool {
    !d.drafting && d.draft.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false)
}

/// The dialog's focus ring, in visual (Tab) order. Must mirror exactly what
/// [`overlay`] renders, or the highlight and the index would disagree.
pub fn focus_targets(d: &SpecDialog, _claude_available: bool) -> Vec<SpecFocus> {
    let mut v = vec![SpecFocus::Title];
    v.extend(SpecPreset::ALL.iter().map(|&p| SpecFocus::Preset(p)));
    v.push(SpecFocus::Clear);
    // General grid first, then the 3D Part grid when it's showing — the order
    // the two grids render in.
    v.extend(sections_in(SectionGroup::General).map(|s| SpecFocus::Section(s.key)));
    if d.show_3d {
        v.extend(sections_in(SectionGroup::Part3d).map(|s| SpecFocus::Section(s.key)));
    }
    v.push(SpecFocus::CustomInput);
    v.push(SpecFocus::CustomAdd);
    v.push(SpecFocus::Synopsis);
    // Visual order: the access toggle and the Draft button share one row (toggle
    // left, Draft right), and the project-folder row sits below them — so the
    // ring runs access → draft → (folder, browse), matching the eye.
    v.push(SpecFocus::ProjectAccess);
    v.push(SpecFocus::Draft);
    if d.project_access {
        v.push(SpecFocus::ProjectDir);
        v.push(SpecFocus::Browse);
    }
    v.push(SpecFocus::Cancel);
    if has_draft(d) {
        v.push(SpecFocus::UseBlank);
        v.push(SpecFocus::CreateFromDraft);
    } else {
        v.push(SpecFocus::Create);
    }
    v
}

/// Whether every one of this preset's sections is currently ticked. Presets are
/// additive, so "on" means fully contained in the selection (several can be on
/// at once); that's also what lights the button.
fn preset_on(d: &SpecDialog, preset: SpecPreset) -> bool {
    preset.keys().iter().all(|k| d.selected.iter().any(|s| s == k))
}

/// Full-window overlay: dimmed backdrop with the centered dialog card.
/// `claude_available` greys the AI-draft button (with a hint) when the `claude`
/// CLI isn't on `PATH`, since drafting shells out to it.
pub fn overlay<'a>(
    d:                &'a SpecDialog,
    claude_available: bool,
    colors:           ThemeColors,
) -> Element<'a, Message> {
    // Fixed header — the title + one-line explainer stay put above the scroll.
    let header = Column::new()
        .spacing(8)
        .push(text("New Spec").font(UI_FONT).size(16))
        .push(
            text("Pick the sections this spec starts with. Each becomes a \
                  heading with a one-line hint you fill in.")
                .font(UI_FONT)
                .size(12),
        )
        .push(
            text_input("Spec title", &d.title)
                .id(title_input_id())
                .on_input(Message::SpecTitleEdited)
                .on_submit(Message::SpecCreated(false))
                .font(UI_FONT)
                .size(buttons::TEXT_SIZE)
                .padding(buttons::PADDING)
                .width(Length::Fill),
        );

    // The sections label carries a running count so the selection is legible
    // even when several presets overlap.
    let section_caption = format!("SECTIONS — {} selected", d.selected.len());

    // The control the keyboard focus ring currently points at — drives the
    // focus outline on each button below (text fields show iced's native focus).
    let targets = focus_targets(d, claude_available);
    let cur = targets.get(d.focus.min(targets.len().saturating_sub(1))).copied();
    let ring = |t: SpecFocus| cur == Some(t);

    // Middle — presets, the two-column checklist, custom sections, and the AI
    // draft. No scroll: the grid keeps it short enough to fit the card.
    let middle = Column::new()
        .spacing(10)
        .push(label_row("PRESETS — combine freely", colors))
        .push(preset_row(d, cur, colors))
        .push(label_row(&section_caption, colors))
        .push(section_grid(d, SectionGroup::General, cur, colors));
    // Physical-part sections, revealed by the 3D Part preset.
    let middle = if d.show_3d {
        middle
            .push(label_row("3D PART — CAD / PRINTING", colors))
            .push(section_grid(d, SectionGroup::Part3d, cur, colors))
    } else {
        middle
    };
    let middle = middle
        .push(label_row("CUSTOM SECTIONS", colors))
        .push(custom_row(d, cur, colors))
        .push(label_row("AI DRAFT (OPTIONAL)", colors))
        .push(ai_block(d, claude_available, cur, colors));

    // Pinned footer — always visible, never behind the scroll.
    let cancel = crate::ui::focus::highlight(
        button(text("Cancel").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::SpecDialogClosed)
            .padding(buttons::PADDING)
            .style(buttons::secondary),
        ring(SpecFocus::Cancel),
        colors,
    );
    let mut footer = Row::new()
        .spacing(8)
        .align_y(Alignment::Center)
        .push(Space::with_width(Length::Fill))
        .push(cancel);
    if has_draft(d) {
        footer = footer
            .push(crate::ui::focus::highlight(
                button(text("Use blank template").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::SpecCreated(false))
                    .padding(buttons::PADDING)
                    .style(buttons::secondary),
                ring(SpecFocus::UseBlank),
                colors,
            ))
            .push(crate::ui::focus::highlight(
                button(text("Create from draft").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::SpecCreated(true))
                    .padding(buttons::PADDING)
                    .style(buttons::primary),
                ring(SpecFocus::CreateFromDraft),
                colors,
            ));
    } else {
        let mut create = button(text("Create spec").font(UI_FONT).size(buttons::TEXT_SIZE))
            .padding(buttons::PADDING)
            .style(buttons::primary);
        // Don't let a click land mid-draft — the draft would be discarded.
        if !d.drafting {
            create = create.on_press(Message::SpecCreated(false));
        }
        footer = footer.push(crate::ui::focus::highlight(create, ring(SpecFocus::Create), colors));
    }

    let card_body = Column::new()
        .spacing(12)
        .push(header)
        .push(middle)
        .push(footer);

    let card = container(card_body)
        .padding(20)
        .width(Length::Fixed(CARD_WIDTH))
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(colors.surface)),
            border:     Border { color: colors.tertiary, width: 1.0, radius: 8.0.into() },
            text_color: Some(colors.text),
            ..Default::default()
        });

    opaque(
        mouse_area(
            center(opaque(card)).style(|_theme: &Theme| container::Style {
                background: Some(Background::Color(Color { a: 0.55, ..Color::BLACK })),
                ..Default::default()
            }),
        )
        .on_press(Message::SpecDialogClosed),
    )
}

/// A small uppercase section label, matching the Agents dialog's headers. Owns
/// its text so it can carry a computed caption (e.g. the active preset name).
fn label_row(label: &str, colors: ThemeColors) -> Element<'static, Message> {
    text(label.to_string())
        .font(UI_FONT)
        .size(10)
        .style(move |_: &Theme| text::Style { color: Some(colors.primary) })
        .into()
}

/// One toggle per preset — each adds or removes its whole section set, and
/// lights while all its sections are ticked. Several can be lit at once, so a
/// spec can draw on more than one preset. A "Clear" button sits far to the right
/// — away from the presets so it isn't clicked by accident — to deselect every
/// section at once; it's inert when nothing is selected.
fn preset_row<'a>(
    d:      &'a SpecDialog,
    cur:    Option<SpecFocus>,
    colors: ThemeColors,
) -> Element<'a, Message> {
    let mut r = Row::new().spacing(6).align_y(Alignment::Center);
    for &preset in SpecPreset::ALL {
        let on = preset_on(d, preset);
        r = r.push(crate::ui::focus::highlight(
            button(text(preset.label()).font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::SpecPresetToggled(preset))
                .padding(buttons::PADDING)
                .style(buttons::toggle(on)),
            cur == Some(SpecFocus::Preset(preset)),
            colors,
        ));
    }

    let mut clear = button(text("Clear").font(UI_FONT).size(buttons::TEXT_SIZE))
        .padding(buttons::PADDING)
        .style(buttons::secondary);
    if !d.selected.is_empty() {
        clear = clear.on_press(Message::SpecSectionsCleared);
    }

    r.push(Space::with_width(Length::Fill))
        .push(crate::ui::focus::highlight(clear, cur == Some(SpecFocus::Clear), colors))
        .into()
}

/// The full section catalogue as a two-column grid of toggles — ticked ones
/// lit, for one [`SectionGroup`]. Two columns keep each group visible without
/// scrolling.
///
/// While an AI draft is streaming, the selected sections double as a progress
/// readout: a section already written in the draft shows fully lit, the one
/// currently being written pulses, and those still to come sit dim — so the
/// grid tracks the draft section by section.
fn section_grid<'a>(
    d:      &'a SpecDialog,
    group:  SectionGroup,
    cur:    Option<SpecFocus>,
    colors: ThemeColors,
) -> Element<'a, Message> {
    // Progress state, only while drafting: which selected sections (in catalogue
    // order) have appeared in the draft so far, and which is the latest (the one
    // being written right now).
    let draft = d.draft.as_deref().unwrap_or("");
    let sel_order: Vec<&'static str> = SECTIONS.iter()
        .map(|s| s.key)
        .filter(|k| d.selected.iter().any(|sel| sel == k))
        .collect();
    let present: Vec<bool> = SECTIONS.iter()
        .filter(|s| sel_order.contains(&s.key))
        .map(|s| heading_written(draft, s.heading))
        .collect();
    let current_key: Option<&str> = if d.drafting {
        present.iter().rposition(|&p| p).map(|i| sel_order[i])
    } else {
        None
    };
    // 0..1 pulse for the section being written.
    let pulse_t = (d.pulse.sin() + 1.0) / 2.0;

    let toggle = |s: &'static SpecSection| -> Element<'a, Message> {
        let on = d.selected.iter().any(|k| k == s.key);
        let mark = text(if on { "\u{2713}" } else { "" })
            .font(ICON_FONT)
            .size(buttons::TEXT_SIZE)
            .width(Length::Fixed(16.0));
        let content = row![mark, text(s.heading).font(UI_FONT).size(buttons::TEXT_SIZE)]
            .spacing(6)
            .align_y(Alignment::Center);

        let mut btn = button(content)
            .on_press(Message::SpecSectionToggled(s.key.to_string()))
            .width(Length::Fill)
            .padding([4, 8]);
        // During drafting, selected sections switch from the plain toggle look to
        // a written/pulsing/dim fill that mirrors the draft's progress.
        btn = if d.drafting && on {
            let fill = if current_key == Some(s.key) {
                0.6 + 0.4 * pulse_t                 // being written → pulse
            } else if heading_written(draft, s.heading) {
                1.0                                 // already written → lit
            } else {
                0.15                                // still to come → dim
            };
            btn.style(buttons::draft_progress(fill))
        } else {
            btn.style(buttons::toggle(on))
        };
        crate::ui::focus::highlight(btn, cur == Some(SpecFocus::Section(s.key)), colors)
    };

    // Fill column-major so the left column holds the first half in catalogue
    // order and the right column the second — easier to scan than zig-zag.
    let grid: Vec<&'static SpecSection> = sections_in(group).collect();
    let mid = grid.len().div_ceil(2);
    let mut left  = Column::new().spacing(3).width(Length::Fill);
    let mut right = Column::new().spacing(3).width(Length::Fill);
    for (i, s) in grid.into_iter().enumerate() {
        if i < mid { left = left.push(toggle(s)); } else { right = right.push(toggle(s)); }
    }

    row![left, right].spacing(8).into()
}

/// Whether a `## heading` for `heading` has appeared in the draft so far — a
/// markdown header line whose text matches (case-insensitively), allowing the
/// model to append to it. Drives the per-section progress in [`section_grid`].
fn heading_written(draft: &str, heading: &str) -> bool {
    let want = heading.to_lowercase();
    draft.lines().any(|l| {
        let t = l.trim();
        if !t.starts_with('#') { return false; }
        let t = t.trim_start_matches('#').trim().to_lowercase();
        t == want || t.starts_with(&want)
    })
}

/// The user's added custom sections, each with a ✕ to drop it, plus the
/// "add a heading" field.
fn custom_row<'a>(
    d:      &'a SpecDialog,
    cur:    Option<SpecFocus>,
    colors: ThemeColors,
) -> Element<'a, Message> {
    let mut col = Column::new().spacing(4);

    for (i, heading) in d.custom.iter().enumerate() {
        col = col.push(
            row![
                text(heading.clone()).font(UI_FONT).size(buttons::TEXT_SIZE),
                Space::with_width(Length::Fill),
                button(text("\u{2715}").font(ICON_FONT).size(10))
                    .on_press(Message::SpecCustomRemoved(i))
                    .padding([2, 6])
                    .style(buttons::secondary),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }

    let field = text_input("Add a section heading…", &d.custom_input)
        .id(custom_input_id())
        .on_input(Message::SpecCustomInput)
        .on_submit(Message::SpecCustomAdded)
        .font(UI_FONT)
        .size(buttons::TEXT_SIZE)
        .padding(buttons::PADDING)
        .width(Length::Fill);
    col = col.push(
        row![
            field,
            crate::ui::focus::highlight(
                button(text("Add").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::SpecCustomAdded)
                    .padding(buttons::PADDING)
                    .style(buttons::secondary),
                cur == Some(SpecFocus::CustomAdd),
                colors,
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    );
    col.into()
}

/// Synopsis field + project-access toggle + the draft button, and the streamed
/// draft preview once one exists.
fn ai_block<'a>(
    d:                &'a SpecDialog,
    claude_available: bool,
    cur:              Option<SpecFocus>,
    colors:           ThemeColors,
) -> Element<'a, Message> {
    let mut col = Column::new().spacing(6);

    col = col.push(
        text_input("One-line synopsis for Claude to draft from…", &d.synopsis)
            .id(synopsis_input_id())
            .on_input(Message::SpecSynopsisEdited)
            .on_submit(Message::SpecDraftRequested)
            .font(UI_FONT)
            .size(buttons::TEXT_SIZE)
            .padding(buttons::PADDING)
            .width(Length::Fill),
    );

    // "Let AI read the project" — a toggle button, lit when on.
    let access = crate::ui::focus::highlight(
        button(
            row![
                text(if d.project_access { "\u{2713}" } else { "" })
                    .font(ICON_FONT).size(buttons::TEXT_SIZE).width(Length::Fixed(14.0)),
                text("Let the draft read the project files")
                    .font(UI_FONT).size(buttons::TEXT_SIZE),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::SpecProjectAccessToggled(!d.project_access))
        .padding(buttons::PADDING)
        .style(buttons::toggle(d.project_access)),
        cur == Some(SpecFocus::ProjectAccess),
        colors,
    );

    // Draft button — gated on the CLI being present and a synopsis being typed.
    let can_draft = claude_available && !d.drafting && !d.synopsis.trim().is_empty();
    let draft_label = if d.drafting { "Drafting…" } else { "Draft with AI" };
    let mut draft_btn = button(text(draft_label).font(UI_FONT).size(buttons::TEXT_SIZE))
        .padding(buttons::PADDING)
        .style(buttons::primary);
    if can_draft {
        draft_btn = draft_btn.on_press(Message::SpecDraftRequested);
    }

    col = col.push(
        row![
            access,
            Space::with_width(Length::Fill),
            crate::ui::focus::highlight(draft_btn, cur == Some(SpecFocus::Draft), colors),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    );

    // When project access is on, show which folder will be read and let the
    // user browse to a different one (or edit the path directly). A path that
    // isn't a real directory is flagged, and drafting then runs ungrounded.
    if d.project_access {
        col = col.push(
            row![
                text_input("Project folder to read…", &d.project_dir)
                    .id(project_dir_input_id())
                    .on_input(Message::SpecProjectDirEdited)
                    .font(UI_FONT)
                    .size(buttons::TEXT_SIZE)
                    .padding(buttons::PADDING)
                    .width(Length::Fill),
                crate::ui::focus::highlight(
                    button(text("Browse…").font(UI_FONT).size(buttons::TEXT_SIZE))
                        .on_press(Message::SpecBrowseProjectDir)
                        .padding(buttons::PADDING)
                        .style(buttons::secondary),
                    cur == Some(SpecFocus::Browse),
                    colors,
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
        let path = d.project_dir.trim();
        if path.is_empty() || !std::path::Path::new(path).is_dir() {
            col = col.push(
                text("Pick a folder — the draft will run without project access until you do.")
                    .font(UI_FONT)
                    .size(10)
                    .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
            );
        }
    }

    if !claude_available {
        col = col.push(
            text("Install the Claude CLI to draft specs with AI.")
                .font(UI_FONT)
                .size(10)
                .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
        );
    }

    if let Some(status) = &d.status {
        col = col.push(
            text(status.clone())
                .font(UI_FONT)
                .size(10)
                .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
        );
    }

    // Draft preview once there's text to show.
    if let Some(draft) = &d.draft {
        if !draft.trim().is_empty() {
            col = col.push(
                container(
                    scrollable(
                        text(draft.clone())
                            .font(UI_FONT)
                            .size(buttons::TEXT_SIZE.saturating_sub(1)),
                    )
                    .id(crate::app::spec_draft_scroll_id())
                    .height(Length::Shrink),
                )
                .max_height(DRAFT_PREVIEW_HEIGHT)
                .width(Length::Fill)
                .padding(8)
                .style(move |_theme: &Theme| container::Style {
                    border: Border { color: colors.border, width: 1.0, radius: 6.0.into() },
                    ..Default::default()
                }),
            );
        }
    }

    col.into()
}

#[cfg(test)]
mod tests {
    use super::heading_written;

    #[test]
    fn heading_written_matches_markdown_headers_only() {
        let draft = "# Spec\n\n## Overview\nText.\n\n## Non-Goals / Out of Scope\n";
        // Exact header lines match, case-insensitively.
        assert!(heading_written(draft, "Overview"));
        assert!(heading_written(draft, "Non-Goals / Out of Scope"));
        // A heading only mentioned in prose (no leading #) does not match.
        assert!(!heading_written("We'll cover testing plan later.", "Testing Plan"));
        // A heading not present yet is not written.
        assert!(!heading_written(draft, "Acceptance Criteria"));
    }

    #[test]
    fn heading_written_tolerates_trailing_text() {
        // The model appending to the heading still counts as written.
        assert!(heading_written("## Goals (MVP)", "Goals"));
    }

    use super::{focus_targets, SpecFocus};
    use crate::app::SpecDialog;
    use crate::spec::{SectionGroup, SECTIONS};

    #[test]
    fn focus_ring_starts_on_title_and_covers_sections() {
        let d = SpecDialog::new();
        let t = focus_targets(&d, true);
        assert_eq!(t.first(), Some(&SpecFocus::Title), "title leads the ring");
        for s in SECTIONS.iter().filter(|s| s.group == SectionGroup::General) {
            assert!(t.contains(&SpecFocus::Section(s.key)), "section {} is reachable", s.key);
        }
        // The 3D Part grid is hidden until its preset reveals it…
        assert!(!t.contains(&SpecFocus::Section("tolerances")));
        let mut d3 = SpecDialog::new();
        d3.show_3d = true;
        let t3 = focus_targets(&d3, true);
        for s in SECTIONS {
            assert!(t3.contains(&SpecFocus::Section(s.key)), "section {} is reachable", s.key);
        }
        // No project access by default → no folder controls in the ring.
        assert!(!t.contains(&SpecFocus::ProjectDir));
        assert!(!t.contains(&SpecFocus::Browse));
    }

    #[test]
    fn focus_ring_reflects_project_access_and_draft_state() {
        let mut d = SpecDialog::new();
        d.project_access = true;
        let t = focus_targets(&d, true);
        assert!(t.contains(&SpecFocus::ProjectDir));
        assert!(t.contains(&SpecFocus::Browse));
        // No finished draft → a single Create, no draft-create pair.
        assert!(t.contains(&SpecFocus::Create));
        assert!(!t.contains(&SpecFocus::CreateFromDraft));

        // A finished, non-empty draft swaps the footer to the pair.
        d.drafting = false;
        d.draft = Some("# S\n\n## Overview\n".to_string());
        let t = focus_targets(&d, true);
        assert!(t.contains(&SpecFocus::UseBlank));
        assert!(t.contains(&SpecFocus::CreateFromDraft));
        assert!(!t.contains(&SpecFocus::Create));
    }
}
