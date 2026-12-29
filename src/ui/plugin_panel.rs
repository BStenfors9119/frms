//! Right-side plugin panel UI — tab control hosting DB / Profile / Notes.

use iced::{padding, Alignment, Background, Border, Color, Element, Font, Length, Theme};
use iced::widget::{
    button, column, container, mouse_area, pick_list, row, scrollable, slider, stack, text,
    text_editor, text_input, Column, Space,
};

use crate::agent::AiTool;
use crate::app::Message;
use crate::db::TableRef;
use crate::docs::DocsState;
use crate::fonts::{ICON_FONT, UI_FONT};
use crate::notes::{CategoryChoice, Note, NoteFormat, NoteKind, NoteViewMode, NotesState, UNCATEGORIZED_LABEL};
use crate::plugin_panel::{DockSide, PluginPanel, PluginSlot, PluginTab};
use crate::prefs::{PickedColor, Prefs};
use crate::receivers::ReceiversState;
use crate::terminals::TerminalsState;
use crate::theme::{FontScale, Mode, Palette, TerminalFontScale};
use crate::ui::{buttons, with_tip};
use crate::ui::color_picker;
use crate::ui::docs_panel;
use crate::ui::preview;
use crate::ui::receivers_panel;
use crate::ui::terminal as terminal_ui;

/// Context the Receivers tab needs from the active session: whether a DB is
/// connected and its tables (for the import picker).
pub struct ReceiverCtx<'a> {
    pub state:        &'a ReceiversState,
    pub db_connected: bool,
    pub db_tables:    &'a [TableRef],
    pub font_scale:   TerminalFontScale,
}

/// What the Profile tab needs from the app beyond `Prefs`: whether usage
/// telemetry is on, and any half-typed color picker hex. Per-tool install
/// status is probed live in the tools section ([`AiTool::on_path`]) since the
/// tab only renders while open.
pub struct ProfileCtx {
    pub telemetry_enabled:  bool,
    pub color_draft:        Option<(PickedColor, String)>,
    /// Which Profile sections are expanded. A section not in the set is
    /// collapsed to just its header, keeping the long tab scannable.
    pub expanded_sections:  std::collections::HashSet<ProfileSection>,
    /// The focus-ring index into the open ring-section's [`section_controls`],
    /// or `None` when the keyboard ring isn't active. Highlights that control.
    pub focus:              Option<usize>,
}

/// The collapsible sections of the Profile tab, in display order. Their
/// expanded/collapsed state lives in [`crate::app::Frms`] and toggles via
/// [`Message::ProfileSectionToggled`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProfileSection {
    Appearance,
    MoveHighlight,
    Notes,
    Shell,
    AiTools,
    BookStack,
    Shortcuts,
    Notifications,
    Privacy,
}

impl ProfileSection {
    /// Display order — the accordion order in [`profile_body`], and the order
    /// the Alt+1…9 jump chords map onto (Alt+1 = the first section). Keep this
    /// in step with the `collapsible(...)` list in `profile_body`.
    pub const ORDER: &'static [ProfileSection] = &[
        ProfileSection::Appearance,
        ProfileSection::MoveHighlight,
        ProfileSection::Notes,
        ProfileSection::Shell,
        ProfileSection::AiTools,
        // BookStack omitted while the sync UI is hidden (see `profile_body`);
        // the variant is kept so the section can be slotted back in.
        ProfileSection::Shortcuts,
        ProfileSection::Notifications,
        ProfileSection::Privacy,
    ];
}

/// One keyboard-focusable control in the Profile accordion.
///
/// iced 0.13 only makes `text_input`/`text_editor` reachable by `focus_next`,
/// so the pick_lists, checkboxes, sliders and buttons the Profile is built from
/// get a hand-rolled focus ring instead: [`section_controls`] is the single
/// ordered list the ring walks, the view highlights the focused entry, and
/// `Frms::profile_activate` / `profile_adjust` turn a key press on one back into
/// the ordinary `Prefs*` message. The BookStack text fields and the read-only
/// Shortcuts table aren't here — the former uses iced's native text focus, the
/// latter has nothing to operate. Color pickers are left out too: the HSL popup
/// is a nested widget the ring can't drive, so it stays mouse-only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileControl {
    // Appearance
    Theme,
    Mode,
    FontSize,
    TermFont,
    // Tab move highlight
    FlashBrightness,
    FlashWidth,
    FlashSeconds,
    // Shell
    ImmutableSystem,
    LsFlag(char),
    // AI tools
    DefaultTool,
    FilterInstalled,
    ChatAccess,
    Install(AiTool),
    AddTool,
    EditTool(AiTool),
    RemoveTool(AiTool),
    // Notifications / Privacy
    Notifications,
    Telemetry,
}

/// The focus-ring controls of `section`, in the order they render — the list
/// Tab/Shift+Tab walks and the focus index points into. Must stay in step with
/// the widgets `profile_body` builds for that section. Variable-length sections
/// (Shell's `ls` flags, the per-tool Install buttons) are expanded from the same
/// sources the view uses, so the two never drift.
pub fn section_controls(section: ProfileSection, _prefs: &Prefs) -> Vec<ProfileControl> {
    use ProfileControl as C;
    match section {
        ProfileSection::Appearance    => vec![C::Theme, C::Mode, C::FontSize, C::TermFont],
        ProfileSection::MoveHighlight => vec![C::FlashBrightness, C::FlashWidth, C::FlashSeconds],
        ProfileSection::Shell => {
            let mut v = vec![C::ImmutableSystem];
            v.extend(crate::prefs::LS_FLAGS.iter().map(|(flag, _)| C::LsFlag(*flag)));
            v
        }
        ProfileSection::AiTools => {
            let mut v = vec![C::DefaultTool, C::FilterInstalled, C::ChatAccess];
            // Only uninstalled tools show an Install button — mirror that here so
            // the ring never lands on a button that isn't drawn.
            v.extend(AiTool::all().into_iter().filter(|t| !t.on_path()).map(C::Install));
            // One Edit + Remove pair per custom tool, then the "+ Add tool"
            // button, so the ring can reach every tool-management control.
            for t in AiTool::all().into_iter().filter(|t| t.is_custom()) {
                v.push(C::EditTool(t));
                v.push(C::RemoveTool(t));
            }
            v.push(C::AddTool);
            v
        }
        ProfileSection::Notifications => vec![C::Notifications],
        ProfileSection::Privacy       => vec![C::Telemetry],
        // No ring: BookStack uses native text focus, Shortcuts is read-only,
        // and Notes is color pickers, whose HSL popup the ring can't drive.
        ProfileSection::BookStack | ProfileSection::Shortcuts | ProfileSection::Notes => vec![],
    }
}

/// The section the focus ring currently operates on: the first expanded section
/// (in display order) that actually has focusable controls. `None` when nothing
/// ring-able is open, which is how the app knows to leave the keyboard alone.
pub fn ring_section(
    expanded: &std::collections::HashSet<ProfileSection>,
    prefs:    &Prefs,
) -> Option<ProfileSection> {
    ProfileSection::ORDER
        .iter()
        .copied()
        .find(|s| expanded.contains(s) && !section_controls(*s, prefs).is_empty())
}

/// Draw the focus ring around `el` when `on`. The 3px inset is kept in both
/// states so a row doesn't shift sideways as focus moves onto it.
fn ring<'a>(on: bool, el: Element<'a, Message>) -> Element<'a, Message> {
    // Shares the app-wide focus outline (`ui::focus::outline`); the Profile ring
    // just wants it full-width with roomier padding than the modal rings, and in
    // the theme's strong-primary shade it has always used.
    container(el)
        .padding(3)
        .width(Length::Fill)
        .style(move |theme: &Theme| {
            crate::ui::focus::outline(theme.extended_palette().primary.strong.color, on)
        })
        .into()
}

/// Widget id for the Terminals-plugin Name field — used to focus it after
/// `+ New` so the user can name the terminal, then Tab/Enter into the shell.
pub const TERMINAL_NAME_INPUT: &str = "terminal-plugin-name";

/// Widget id for the Notes-plugin Title field — used to focus it after
/// `+ New` so the user can title the note, then Tab/Enter into the body.
pub const NOTES_TITLE_INPUT: &str = "notes-title-input";

/// Widget id for the Notes-plugin search field, so the Ctrl+Shift+G chord can
/// open the tab with the caret already in it.
pub const NOTES_SEARCH_INPUT: &str = "notes-search-input";

/// Widget id for the "+ New category…" name field — focused when the user picks
/// that entry from the category dropdown so they can type straight away.
pub const NOTES_CATEGORY_INPUT: &str = "notes-category-input";

/// Widget id for the first BookStack credential field — the Alt+5 Profile
/// section jump drops focus here so the user can type straight into it.
pub const BOOKSTACK_URL_INPUT: &str = "bookstack-url-input";

const HANDLE_WIDTH: f32 = 5.0;

pub fn view<'a>(
    panel:     &'a PluginPanel,
    prefs:     &'a Prefs,
    notes:     &'a NotesState,
    docs:      &'a DocsState,
    project:   Option<&'a str>,
    terminals: &'a TerminalsState,
    receivers: &'a ReceiversState,
    db_connected: bool,
    db_tables: &'a [TableRef],
    telemetry_enabled: bool,
    color_draft: Option<&(PickedColor, String)>,
    expanded_sections: &std::collections::HashSet<ProfileSection>,
    profile_focus: Option<usize>,
    notes_focus: Option<usize>,
    docs_focus: Option<usize>,
    recv_focus: Option<usize>,
    term_focus: Option<usize>,
) -> Element<'a, Message> {
    let rctx = ReceiverCtx {
        state:        receivers,
        db_connected,
        db_tables,
        font_scale:   prefs.terminal_font_scale,
    };
    let pctx = ProfileCtx {
        telemetry_enabled,
        color_draft: color_draft.cloned(),
        expanded_sections: expanded_sections.clone(),
        focus: profile_focus,
    };
    let content: Element<'_, Message> = if panel.split {
        let top    = slot_view(panel, PluginSlot::Top,    prefs, notes, docs, project, terminals, &rctx, &pctx, notes_focus, docs_focus, recv_focus, term_focus);
        let bottom = slot_view(panel, PluginSlot::Bottom, prefs, notes, docs, project, terminals, &rctx, &pctx, notes_focus, docs_focus, recv_focus, term_focus);
        let divider = mouse_area(
            container(Space::new(Length::Fill, Length::Fixed(HANDLE_WIDTH)))
                .width(Length::Fill)
                .style(handle_bg),
        )
        .interaction(iced::mouse::Interaction::ResizingVertically)
        .on_press(Message::PluginSplitResizeStart);

        column![
            container(top).height(Length::Fixed(panel.top_height)).width(Length::Fill),
            divider,
            container(bottom).height(Length::Fill).width(Length::Fill),
        ]
        .spacing(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    } else {
        slot_view(panel, PluginSlot::Top, prefs, notes, docs, project, terminals, &rctx, &pctx, notes_focus, docs_focus, recv_focus, term_focus)
    };

    let panel_body = container(content).width(Length::Fill).height(Length::Fill);

    // Expanded to full width: there's no neighbouring pane to resize against, so
    // drop the drag handle and let the body fill the window.
    let base: Element<'a, Message> = if panel.expanded {
        container(panel_body)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(panel_bg)
            .into()
    } else {
        let handle = mouse_area(
            container(Space::new(Length::Fixed(HANDLE_WIDTH), Length::Fill))
                .height(Length::Fill)
                .style(handle_bg),
        )
        .interaction(iced::mouse::Interaction::ResizingHorizontally)
        .on_press(Message::PluginPanelResizeStart);

        // The drag handle lives on the panel's *inner* edge: right of the body
        // when docked left, left of the body when docked right.
        let inner = match panel.dock {
            DockSide::Left  => row![panel_body, handle],
            DockSide::Right => row![handle, panel_body],
        };

        container(inner.spacing(0).width(Length::Fill).height(Length::Fill))
            .width(Length::Fixed(panel.width))
            .height(Length::Fill)
            .style(panel_bg)
            .into()
    };

    // `⋯` overflow menu floats over the panel; a transparent backdrop catches
    // clicks outside it to dismiss.
    if !panel.controls_menu {
        return base;
    }
    let backdrop = mouse_area(
        container(text("")).width(Length::Fill).height(Length::Fill),
    )
    .on_press(Message::PluginPanelControlsToggled);

    stack![base, backdrop, controls_menu(panel)].into()
}

/// One slot of the panel — its tab bar plus the active plugin body. The top
/// slot also carries the dock / split / hide controls.
fn slot_view<'a>(
    panel:     &'a PluginPanel,
    slot:      PluginSlot,
    prefs:     &'a Prefs,
    notes:     &'a NotesState,
    docs:      &'a DocsState,
    project:   Option<&'a str>,
    terminals: &'a TerminalsState,
    rctx:      &ReceiverCtx<'a>,
    pctx:      &ProfileCtx,
    notes_focus: Option<usize>,
    docs_focus: Option<usize>,
    recv_focus: Option<usize>,
    term_focus: Option<usize>,
) -> Element<'a, Message> {
    let tab = panel.tab(slot);
    // The Notes/Docs/Receivers/Terminals rings only apply to the top slot (the
    // keyboard ring targets a single view); the same tab in the bottom slot
    // renders without highlights.
    let notes_focus = if matches!(slot, PluginSlot::Top) { notes_focus } else { None };
    let docs_focus  = if matches!(slot, PluginSlot::Top) { docs_focus  } else { None };
    let recv_focus  = if matches!(slot, PluginSlot::Top) { recv_focus  } else { None };
    let term_focus  = if matches!(slot, PluginSlot::Top) { term_focus  } else { None };
    let body: Element<'_, Message> = match tab {
        PluginTab::Profile   => profile_body(prefs, pctx),
        PluginTab::Notes     => notes_body(
            notes,
            project,
            prefs.accent_tint,
            prefs.picked_color(PickedColor::NotePinned),
            prefs.picked_color(PickedColor::NoteGlobal),
            prefs.bookstack_configured(),
            notes_focus,
        ),
        PluginTab::Docs      => docs_panel::view(docs, prefs.accent_tint, docs_focus),
        PluginTab::Terminals => terminals_body(
            terminals, prefs.terminal_font_scale, prefs.immutable_system, term_focus,
        ),
        PluginTab::Receivers => receivers_panel::view(rctx, recv_focus),
    };

    column![
        tab_bar(panel, slot),
        container(body)
            .padding(10)
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .spacing(0)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn tab_bar(panel: &PluginPanel, slot: PluginSlot) -> Element<'static, Message> {
    let active = panel.tab(slot);
    // Suppress the per-tab ✕ when only one plugin remains so the strip can't be
    // emptied — the lone tab then has no close affordance.
    let closable = panel.shown_count() > 1;

    let mut r = row![].spacing(4).align_y(Alignment::Center);
    for t in panel.shown_tabs() {
        let selected = active == t;
        let label = text(t.label().to_string()).font(UI_FONT).size(buttons::TEXT_SIZE);
        // The ✕ lives inside the tab button, tucked into its top-right corner, so
        // a tab reads as one clean control rather than a button-plus-button pair.
        // Nested buttons work because the inner ✕ captures clicks within its own
        // bounds while the rest of the tab still selects the plugin.
        let inner: Element<'static, Message> = if closable {
            let close = button(text("\u{2715}").font(ICON_FONT).size(9))
                .on_press(Message::PluginTabHidden(t))
                .padding([0, 3])
                .style(buttons::toggle_icon(selected));
            row![label, close]
                .spacing(6)
                .align_y(Alignment::Start)
                .into()
        } else {
            label.into()
        };
        r = r.push(
            button(inner)
                .on_press(Message::PluginTabClicked(slot, t))
                .padding(buttons::PADDING)
                .style(buttons::toggle(selected)),
        );
    }

    // `+` reveals a picker of the hidden plugins; clicking one re-adds it. Only
    // shown when something is actually hidden.
    if panel.hidden_tabs().next().is_some() {
        r = r.push(
            button(text("+").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::PluginAddPickerToggled)
                .padding([7, 10])
                .style(buttons::toggle(panel.adding)),
        );
        if panel.adding {
            for t in panel.hidden_tabs() {
                r = r.push(
                    button(text(t.label().to_string()).font(UI_FONT).size(buttons::TEXT_SIZE))
                        .on_press(Message::PluginTabShown(t))
                        .padding(buttons::PADDING)
                        .style(buttons::secondary),
                );
            }
        }
    }

    r = r.push(iced::widget::Space::with_width(Length::Fill));

    // Only the top slot carries the panel-wide controls so they aren't doubled.
    // The layout controls live behind a single `☰` menu button (opening the
    // overflow menu below) so they never squish as the panel narrows; closing
    // the toolbox is common enough to earn its own `✕` button beside it.
    if slot == PluginSlot::Top {
        r = r.push(
            button(text("\u{2630}").font(ICON_FONT).size(16)) // ☰ menu
                .on_press(Message::PluginPanelControlsToggled)
                .padding(buttons::PADDING)
                .style(buttons::toggle(panel.controls_menu)),
        );
        r = r.push(with_tip(
            button(text("\u{2715}").font(ICON_FONT).size(14)) // ✕ close
                .on_press(Message::PluginPanelHide)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            "Close toolbox",
        ));
    }

    container(r)
        .padding([6, 8])
        .width(Length::Fill)
        .style(tab_bar_bg)
        .into()
}

/// The `⋯` overflow menu of panel-wide controls, floated over the panel body
/// and anchored top-right under the `⋯` button. Labels reflect the current
/// state (e.g. "Merge to one" while split) so one entry toggles each action.
fn controls_menu<'a>(panel: &PluginPanel) -> Element<'a, Message> {
    let dock_label = match panel.dock {
        DockSide::Right => "Dock left",
        DockSide::Left  => "Dock right",
    };
    let split_label  = if panel.split { "Merge to one" } else { "Split in two" };
    // The expand entry carries its chord, the one control here that has one.
    let expand_label = if panel.expanded {
        "Restore main area (Ctrl+Shift+F)"
    } else {
        "Expand full width (Ctrl+Shift+F)"
    };

    let item = |label: &str, msg: Message| {
        button(text(label.to_string()).font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(msg)
            .width(Length::Fill)
            .padding(buttons::PADDING)
            .style(buttons::menu_item)
    };

    let items = column![
        item(dock_label,   Message::PluginPanelDockToggled),
        item(split_label,  Message::PluginPanelSplitToggled),
        item(expand_label, Message::PluginPanelExpandToggled),
    ]
    .spacing(2);

    // Wide enough for the longest entry — the expand toggle with its chord.
    let card = container(items)
        .padding(4)
        .width(Length::Fixed(230.0))
        .style(menu_card_bg);

    // Anchored just under the tab bar on the right, where the `⋯` button lives.
    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::End)
        .padding(iced::Padding::ZERO.top(42.0).right(8.0))
        .into()
}

fn menu_card_bg(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(34, 34, 44))),
        border:     Border { color: Color::from_rgb8(70, 70, 86), width: 1.0, radius: 6.0.into() },
        ..Default::default()
    }
}

// ── Profile plugin ────────────────────────────────────────────────────────────

fn profile_body<'a>(prefs: &'a Prefs, pctx: &ProfileCtx) -> Element<'a, Message> {
    use ProfileControl as C;
    // The one control the keyboard ring is on, if any — shared by every section
    // builder below so exactly one row draws the ring (control variants are
    // unique to a section, so passing it to all of them is unambiguous).
    let focused: Option<ProfileControl> = pctx.focus.and_then(|i| {
        ring_section(&pctx.expanded_sections, prefs)
            .and_then(|s| section_controls(s, prefs).get(i).copied())
    });
    let f = |c: C| focused == Some(c);

    let palette_picker = labeled_row(
        "Theme:",
        pick_list(Palette::ALL, Some(prefs.palette), Message::PrefsPaletteChanged)
            .text_size(13)
            .into(),
    );
    let mode_picker = labeled_row(
        "Light / Dark:",
        pick_list(Mode::ALL, Some(prefs.mode), Message::PrefsModeChanged)
            .text_size(13)
            .into(),
    );
    let font_picker = labeled_row(
        "Font size:",
        pick_list(FontScale::ALL, Some(prefs.font_scale), Message::PrefsFontScaleChanged)
            .text_size(13)
            .into(),
    );
    let term_font_picker = labeled_row(
        "Terminal font:",
        pick_list(
            TerminalFontScale::ALL,
            Some(prefs.terminal_font_scale),
            Message::PrefsTerminalFontScaleChanged,
        )
        .text_size(13)
        .into(),
    );

    let accent_picker = color_row(
        "Accent tint:",
        PickedColor::Accent,
        "Submodule folders in the file browser, and note and doc categories.",
        prefs,
        pctx,
    );
    let active_picker = color_row(
        "Active color:",
        PickedColor::Active,
        "Selected tab's underline, and the names of agent tabs whose tool is running.",
        prefs,
        pctx,
    );

    let appearance_body = column![
        ring(f(C::Theme),    palette_picker),
        ring(f(C::Mode),     mode_picker),
        ring(f(C::FontSize), font_picker),
        ring(f(C::TermFont), term_font_picker),
        accent_picker,
        active_picker,
    ]
    .spacing(6);

    // Notes list colors — the fill of a note row by scope, so pinned and global
    // notes are told apart by color, not just the pushpin. Each defaults to a
    // theme shade (Reset returns to it); a pick overrides it in every theme.
    let note_pinned_picker = color_row(
        "Pinned note:",
        PickedColor::NotePinned,
        "Fill of a note pinned to this project. Defaults to the theme's primary.",
        prefs,
        pctx,
    );
    let note_global_picker = color_row(
        "Global note:",
        PickedColor::NoteGlobal,
        "Fill of a global note, shown in every project. Defaults to the theme's faintest shade.",
        prefs,
        pctx,
    );
    let notes_body_section = column![note_pinned_picker, note_global_picker].spacing(6);

    let exp = |s: ProfileSection| pctx.expanded_sections.contains(&s);

    // The whole tab is an accordion now: a short header per section, its body
    // shown only when expanded, so the Profile stays scannable however many
    // settings it grows. The version stamp stays pinned and always visible.
    let content = column![
        about_section(),
        Space::new(Length::Shrink, Length::Fixed(6.0)),
        collapsible(ProfileSection::Appearance, "Appearance", exp(ProfileSection::Appearance), appearance_body.into()),
        collapsible(ProfileSection::MoveHighlight, "Tab move highlight", exp(ProfileSection::MoveHighlight), flash_section(prefs, pctx, focused)),
        collapsible(ProfileSection::Notes, "Notes", exp(ProfileSection::Notes), notes_body_section.into()),
        collapsible(ProfileSection::Shell, "Shell", exp(ProfileSection::Shell), shell_section(prefs, focused)),
        collapsible(ProfileSection::AiTools, "AI tools", exp(ProfileSection::AiTools), tools_section(prefs.default_tool, prefs.filter_tools_to_installed, prefs.chat_access, focused)),
        // BookStack sync hidden for now — the section and `bookstack_section`
        // builder are kept intact (just not rendered or in ORDER) so re-enabling
        // is a one-line restore. Also dropped from `ProfileSection::ORDER`.
        // collapsible(ProfileSection::BookStack, "BookStack sync", exp(ProfileSection::BookStack), bookstack_section(prefs)),
        collapsible(ProfileSection::Shortcuts, "Keyboard shortcuts", exp(ProfileSection::Shortcuts), keyboard_shortcuts_section()),
        collapsible(ProfileSection::Notifications, "Notifications", exp(ProfileSection::Notifications), notifications_section(prefs, focused)),
        collapsible(ProfileSection::Privacy, "Privacy", exp(ProfileSection::Privacy), privacy_section(pctx, focused)),
    ]
    .spacing(10);

    // Scroll the whole tab: at larger font sizes the callout sections outgrow the
    // panel, so without this the lower sections (keyboard shortcuts) get clipped.
    // Pad the right so the scrollbar doesn't sit on top of the content.
    scrollable(content.width(Length::Fill).padding(iced::Padding::ZERO.right(8.0)))
        .height(Length::Fill)
        .into()
}

/// Which build this is. Sits at the top of the Profile tab because "what
/// version am I on?" is the first thing a user needs when reporting something,
/// and the bottom of a scrollable tab is where that question goes to die.
///
/// The build stamp line (commit, date, target) is what makes the version
/// actionable — two builds of `0.1.2` from different commits look identical
/// without it. Everything here comes from [`crate::version`]; `frms --version`
/// prints the same values.
fn about_section() -> Element<'static, Message> {
    let name = text(format!("frms {}", crate::version::VERSION))
        .font(UI_FONT)
        .size(15);

    let stamp = container(
        text(crate::version::build_details())
            .font(Font::MONOSPACE)
            .size(10),
    )
    .style(|theme: &Theme| {
        let p = theme.extended_palette();
        container::Style {
            // Muted against the panel: present when looked for, quiet otherwise.
            text_color: Some(mix(p.background.base.text, p.background.base.color, 0.45)),
            ..Default::default()
        }
    });

    column![name, stamp].spacing(2).into()
}

/// A Profile color setting: a full [`color_picker`] showing the color in
/// effect, a Reset back to its default once the user has picked their own,
/// and a line on what the color marks.
fn color_row<'a>(
    label: &'a str,
    which: PickedColor,
    hint:  &'a str,
    prefs: &Prefs,
    pctx:  &ProfileCtx,
) -> Element<'a, Message> {
    let color = prefs.picked_color(which);
    let hex = match &pctx.color_draft {
        Some((w, draft)) if *w == which => draft.clone(),
        _                               => crate::prefs::color_to_hex(color),
    };

    let reset = button(text("Reset").font(UI_FONT).size(buttons::TEXT_SIZE))
        .padding([4, 10])
        .on_press_maybe(
            prefs.picked_color_is_custom(which).then_some(Message::PrefsColorReset(which)),
        )
        .style(buttons::secondary);
    let picker = color_picker::view(
        color,
        hex,
        move |c| Message::PrefsColorChanged(which, c),
        Message::PrefsColorCommitted,
        move |s| Message::PrefsColorHexEdited(which, s),
        reset.into(),
    );

    row![
        text(label).size(13).width(Length::Fixed(110.0)),
        column![picker, text(hint).size(11)].spacing(6),
    ]
    .spacing(8)
    .into()
}

/// Controls for the move-highlight — the flash on a tab a keyboard shortcut
/// just slid to a new slot. Taste varies a lot (one user's "obvious" is
/// another's "seizure"), so brightness, flair width, pulse length and colour
/// are all here rather than hard-coded.
fn flash_section<'a>(
    prefs:   &'a Prefs,
    pctx:    &ProfileCtx,
    focused: Option<ProfileControl>,
) -> Element<'a, Message> {
    let f = |c: ProfileControl| focused == Some(c);
    let brightness = ring(f(ProfileControl::FlashBrightness), flash_slider(
        "Brightness:", 0.1..=1.0, 0.01, prefs.flash_brightness,
        Message::PrefsFlashBrightnessChanged,
    ));
    let width = ring(f(ProfileControl::FlashWidth), flash_slider(
        "Flair width:", 0.0..=1.0, 0.01, prefs.flash_width,
        Message::PrefsFlashWidthChanged,
    ));
    let seconds = ring(f(ProfileControl::FlashSeconds), flash_slider(
        "Pulse length:",
        crate::prefs::FLASH_SECONDS_MIN..=crate::prefs::FLASH_SECONDS_MAX,
        0.1, prefs.flash_seconds,
        Message::PrefsFlashSecondsChanged,
    ));
    let color = color_row(
        "Flash color:",
        PickedColor::Flash,
        "Defaults to the theme's active color; pick your own to make a move stand out more.",
        prefs,
        pctx,
    );

    column![
        text("The flash on a tab you slide with the keyboard — Alt+←/→ for \
              projects, Alt+Shift+←/→ for agents. Turn it up to make a move \
              obvious, or down for a subtle nudge.")
            .size(11),
        brightness,
        width,
        seconds,
        color,
    ]
    .spacing(6)
    .into()
}

/// One labelled slider in the move-highlight section: applies live on drag
/// (`on_change`) and saves once on release, matching the colour picker's feel.
fn flash_slider<'a>(
    label:     &'a str,
    range:     std::ops::RangeInclusive<f32>,
    step:      f32,
    value:     f32,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    row![
        text(label).size(13).width(Length::Fixed(110.0)),
        slider(range, value, on_change)
            .step(step)
            .on_release(Message::PrefsFlashCommitted),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

/// Linearly blend `a` toward `b` by `t` (0.0 = all `a`, 1.0 = all `b`), keeping
/// full opacity. Used to derive theme-aware callout tints and readable headings.
fn mix(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.0,
    }
}

/// Accent hues for the profile callouts. Warm coral for Claude Code, teal for
/// Windsurf, cool blue for the keyboard reference — each gets a tinted box +
/// accent bar via [`callout`].
const CLAUDE_ACCENT:   Color = Color { r: 0.85, g: 0.47, b: 0.34, a: 1.0 };
const WINDSURF_ACCENT: Color = Color { r: 0.18, g: 0.72, b: 0.66, a: 1.0 };
const GEMINI_ACCENT:   Color = Color { r: 0.26, g: 0.52, b: 0.96, a: 1.0 };
const KEYS_ACCENT:     Color = Color { r: 0.36, g: 0.55, b: 0.94, a: 1.0 };

/// The callout accent for a given AI tool.
fn tool_accent(tool: AiTool) -> Color {
    match tool {
        AiTool::Claude    => CLAUDE_ACCENT,
        AiTool::Windsurf  => WINDSURF_ACCENT,
        AiTool::Gemini    => GEMINI_ACCENT,
        // Custom tools share the neutral blue of the keyboard reference.
        AiTool::Custom(_) => KEYS_ACCENT,
    }
}

/// An accent tinted for legibility against the current theme — brightened on
/// dark themes, darkened on light ones — so it never washes out against the
/// panel behind it.
fn readable_accent(accent: Color, theme: &Theme) -> Color {
    if theme.extended_palette().is_dark {
        mix(accent, Color::WHITE, 0.20)
    } else {
        mix(accent, Color::BLACK, 0.35)
    }
}

/// Wrap a section in a highlighted "callout" box: a tinted panel with a colored
/// bar down the left edge and an accent-colored heading, so it reads as a
/// pulled-out note instead of blending into the surrounding body text.
/// A collapsible Profile section: a clickable header (caret + title + a
/// hairline out to the edge) over `body`, which shows only while expanded.
/// Clicking the header toggles it via [`Message::ProfileSectionToggled`]. This
/// is what keeps the Profile tab scannable as it grows — a reader sees the list
/// of sections and opens only the one they came for.
fn collapsible<'a>(
    section:  ProfileSection,
    title:    &'static str,
    expanded: bool,
    body:     Element<'a, Message>,
) -> Element<'a, Message> {
    let caret = if expanded { "\u{25BE}" } else { "\u{25B8}" }; // ▾ / ▸

    // The digit that jumps here from anywhere — Alt+<n>, where n is this
    // section's 1-based spot in `ProfileSection::ORDER` (the very list the
    // Alt-jump indexes, so the label can't drift from the shortcut). Shown as a
    // quiet left column so the reader can see which key reaches each section.
    // Beyond the 9 the number row offers there's no shortcut, so no number.
    let key_hint = ProfileSection::ORDER
        .iter()
        .position(|s| *s == section)
        .filter(|i| *i < 9)
        .map(|i| i + 1);
    let key_hint = container(
        text(key_hint.map(|n| n.to_string()).unwrap_or_default())
            .font(Font::MONOSPACE)
            .size(11),
    )
    .width(Length::Fixed(12.0))
    .style(|theme: &Theme| container::Style {
        // Muted like the hairline: a hint when looked for, quiet otherwise.
        text_color: Some(Color { a: 0.5, ..theme.extended_palette().background.base.text }),
        ..Default::default()
    });

    // A hairline to the right of the title so each header reads as a divider,
    // not just another line of text. Theme foreground at low alpha, so it shows
    // in both light and dark without picking up an accent.
    let rule = container(Space::new(Length::Fill, Length::Fixed(1.0)))
        .width(Length::Fill)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(Color {
                a: 0.18,
                ..theme.extended_palette().background.base.text
            })),
            ..Default::default()
        });

    let header = mouse_area(
        row![
            key_hint,
            text(caret).font(ICON_FONT).size(11),
            text(title).size(15),
            rule,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .interaction(iced::mouse::Interaction::Pointer)
    .on_press(Message::ProfileSectionToggled(section));

    if expanded {
        column![header, body].spacing(8).into()
    } else {
        header.into()
    }
}

fn callout<'a>(
    accent:  Color,
    heading: &'a str,
    body:    Element<'a, Message>,
) -> Element<'a, Message> {
    let heading = container(text(heading).size(14))
        .style(move |theme: &Theme| container::Style {
            text_color: Some(readable_accent(accent, theme)),
            ..Default::default()
        });

    let inner = column![heading, body].spacing(6);

    // Tinted panel; square left corners so it butts flush against the accent bar.
    // The tint and outline are derived from the theme so the panel reads as a
    // dark accent wash in dark mode and a light one in light mode, and the body
    // text inherits the theme's legible foreground color.
    let panel = container(inner)
        .padding([10, 12])
        .width(Length::Fill)
        .style(move |theme: &Theme| {
            let p = theme.extended_palette();
            let bg = mix(p.background.base.color, accent, if p.is_dark { 0.16 } else { 0.12 });
            container::Style {
                background: Some(Background::Color(bg)),
                text_color: Some(p.background.base.text),
                border: Border {
                    color:  Color { a: 0.55, ..accent },
                    width:  1.5,
                    radius: iced::border::Radius {
                        top_left: 0.0, bottom_left: 0.0, top_right: 8.0, bottom_right: 8.0,
                    },
                },
                ..Default::default()
            }
        });

    // The accent bar is the outer container's background, revealed as a 3px
    // stripe by the left padding. Height stays Shrink, so the callout is exactly
    // as tall as its content instead of a `Fill` bar stretching it to the
    // scrollable's full viewport height.
    container(panel)
        .width(Length::Fill)
        .padding(iced::Padding::ZERO.left(3.0))
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(accent)),
            border:     Border { radius: 8.0.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// Reference list of the app's keyboard shortcuts, grouped by the part of the
/// UI each one drives so a user hunting for "the toolbox one" can scan straight
/// to it. Purely informational — the bindings themselves live in
/// `app::app_chord` / `app::handle_key`; keep the two in sync.
fn keyboard_shortcuts_section() -> Element<'static, Message> {
    // (area, [(keys, what it does)]).
    let groups: &[(&str, &[(&str, &str)])] = &[
        ("Projects", &[
            ("Ctrl+Shift+]  /  [",       "Next / previous project session"),
            ("Ctrl+1 … 9",               "Jump to project session N (number row or keypad)"),
            ("Alt+←  /  →",              "Move the active project tab left / right"),
            ("Ctrl+Shift+E",             "Show / hide the file explorer"),
        ]),
        ("Agent panes", &[
            ("Ctrl+Shift+→  /  ←",       "Cycle panes (includes the toolbox)"),
            ("Alt+Shift+←  /  →",        "Move the active agent tab left / right"),
            ("Ctrl+Shift+A",             "Cycle agent panes only (skips the toolbox)"),
            ("Ctrl+Shift+1 … 9",         "Jump straight to agent pane N — the panes it skips are not started"),
            ("Ctrl+Shift+↓  /  ↑",       "Next / previous pane needing attention"),
            ("Ctrl+Shift+T",             "New agent pane"),
            ("Ctrl+Shift+W",             "Close the focused agent pane"),
            ("Ctrl+Shift+M",             "Change the model on one or many agents"),
            ("Ctrl+Shift+L",             "Find in the agent conversation (Enter walks the hits)"),
            ("Ctrl+Shift+Enter  /  R",   "Answer the surfaced prompt (Accept / Reject)"),
        ]),
        ("Database", &[
            ("Ctrl+Shift+D",             "Open this project's Database tool"),
        ]),
        ("Toolbox", &[
            ("Ctrl+Shift+B",             "Toggle the toolbox panel"),
            ("Ctrl+Shift+F",             "Expand to full width / restore the main area"),
            ("Ctrl+Shift+PgDn  /  PgUp", "Cycle the toolbox's tools"),
            ("Alt+P / N / D / T / S",    "Jump to a tool (Profile / Notes / Docs / Terminals / SSH); re-press to close"),
            ("Ctrl+Shift+I",             "SSH tool: hide / show the categories & devices list"),
            ("Ctrl+Shift+S",             "Search this project's _specs / _docs"),
            ("Ctrl+Shift+G",             "Search notes"),
        ]),
        ("Profile", &[
            ("Alt+1 … 8",                "Open the Profile at section N (Appearance → Privacy); re-press to collapse"),
            ("Tab / Shift+Tab, ↑ / ↓",   "Move the focus ring between the open section's controls"),
            ("← / →",                    "Adjust the focused control (cycle a picker, nudge a slider)"),
            ("Enter / Space",            "Activate the focused control (toggle, press, cycle a picker)"),
            ("Esc",                      "Drop the focus ring"),
        ]),
        ("Terminal", &[
            ("Ctrl+Shift+C  /  V",       "Copy / paste in the terminal"),
            ("Ctrl+Shift+N",             "New note (then T = text, S = spec)"),
        ]),
        ("App", &[
            ("Ctrl+Shift+Q",             "Quit frms"),
        ]),
    ];

    let mut col = column![].spacing(4);
    for (i, (area, shortcuts)) in groups.iter().enumerate() {
        // Breathing room above every group but the first, which sits directly
        // under the callout's own heading.
        if i > 0 {
            col = col.push(Space::new(Length::Shrink, Length::Fixed(6.0)));
        }
        col = col.push(shortcut_group_header(area));
        for (keys, desc) in shortcuts.iter() {
            col = col.push(
                row![
                    container(text(*keys).font(Font::MONOSPACE).size(11))
                        .width(Length::Fixed(215.0)),
                    text(*desc).font(UI_FONT).size(11),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
    }
    col.into()
}

/// One group label inside the shortcut reference: an accent-tinted, upper-case
/// name with a hairline running out to the right edge, so the groups read as
/// section dividers rather than just more rows of text.
fn shortcut_group_header(area: &str) -> Element<'static, Message> {
    let label = container(text(area.to_uppercase()).font(UI_FONT).size(10))
        .style(|theme: &Theme| container::Style {
            text_color: Some(readable_accent(KEYS_ACCENT, theme)),
            ..Default::default()
        });

    // A 1px container background rather than `horizontal_rule`, which takes its
    // color from the theme's rule style and so can't carry the accent.
    let rule = container(Space::new(Length::Fill, Length::Fixed(1.0)))
        .width(Length::Fill)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(Color {
                a: 0.35,
                ..readable_accent(KEYS_ACCENT, theme)
            })),
            ..Default::default()
        });

    row![label, rule]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
}

/// Desktop-notification controls. On by default; this is the opt-out for the
/// background toast frms raises when an agent needs attention while frms isn't
/// the focused window.
fn notifications_section(prefs: &Prefs, focused: Option<ProfileControl>) -> Element<'static, Message> {
    let toggle = iced::widget::checkbox("Notify when an agent needs attention", prefs.notifications)
        .on_toggle(Message::PrefsNotificationsToggled)
        .text_size(13);

    column![
        ring(focused == Some(ProfileControl::Notifications), toggle.into()),
        text("Raises a desktop notification when a Build session stops on a \
              question, or a Research/Chat reply finishes, while frms is in the \
              background. Uses your desktop's notification service (notify-send \
              on Linux); nothing is shown while you're looking at that pane.")
            .size(11),
    ]
    .spacing(6)
    .into()
}

/// Privacy / telemetry controls. The optional tier is on by default and this is
/// its opt-out; the install/app-open count always reports and is stated here so
/// the toggle isn't read as covering more than it does. Disclosure of exactly
/// what's collected (anonymous, no PII) either way.
fn privacy_section(pctx: &ProfileCtx, focused: Option<ProfileControl>) -> Element<'static, Message> {
    let toggle = iced::widget::checkbox("Share anonymous usage data", pctx.telemetry_enabled)
        .on_toggle(Message::PrefsTelemetryToggled)
        .text_size(13);

    column![
        ring(focused == Some(ProfileControl::Telemetry), toggle.into()),
        text("Helps improve frms. Sends coarse feature usage and crash reports — \
              never file names, project paths, prompts, keys, or any personal \
              data. Off any time here.")
            .size(11),
        text("frms always reports that it was installed and each time it's \
              opened, with an anonymous install id, app version, and OS. That \
              part isn't covered by the toggle.")
            .size(11),
    ]
    .spacing(6)
    .into()
}

/// Everything about the shells the Terminals tab spawns: the immutable-system
/// toggle that makes them remember their toolbox, and the `ls` flags they alias
/// `ls` to. Both only ever affect *new* shells — pushing either into a terminal
/// that's already open would type into whatever program is running there.
fn shell_section(prefs: &Prefs, focused: Option<ProfileControl>) -> Element<'static, Message> {
    let f = |c: ProfileControl| focused == Some(c);
    let immutable = ring(f(ProfileControl::ImmutableSystem), iced::widget::checkbox(
        "Immutable system (toolbox / distrobox)", prefs.immutable_system,
    )
    .on_toggle(Message::PrefsImmutableSystemToggled)
    .text_size(12)
    .into());

    let immutable_detail = text(
        "For atomic distros like Fedora Silverblue, where the work happens \
         inside a container. A pinned terminal remembers the toolbox it was \
         left in and re-enters it on the next launch, and the Terminals tab \
         shows which one each shell is in. Leave off on a conventional distro."
    ).size(11);

    // One checkbox per flag, stacked. The panel is a narrow dock, so a row of
    // bare `-l`/`-h` boxes would either wrap badly or hide what each one does.
    let mut flags = Column::new().spacing(2);
    for (flag, label) in crate::prefs::LS_FLAGS {
        flags = flags.push(ring(
            f(ProfileControl::LsFlag(flag)),
            iced::widget::checkbox(format!("-{flag}   {label}"), prefs.ls_flag(flag))
                .on_toggle(move |on| Message::PrefsLsFlagToggled(flag, on))
                .text_size(12)
                .into(),
        ));
    }

    // Show the exact command the shells will run, so the flag combination isn't
    // something the user has to assemble in their head.
    let preview = match prefs.ls_command() {
        Some(cmd) => text(format!("ls  →  {cmd}")).font(Font::MONOSPACE).size(11),
        None      => text("No flags added — `ls` is left exactly as your shell has it.").size(11),
    };

    column![
        immutable,
        immutable_detail,
        Space::new(Length::Shrink, Length::Fixed(4.0)),
        text("Automatic `ls` flags").size(13),
        flags,
        preview,
        text("Applied by aliasing `ls` in each new Terminals-tab shell — \
              including inside a toolbox. Terminals already open keep the \
              flags they started with.")
            .size(11),
    ]
    .spacing(6)
    .into()
}

/// AI tools status. Each agentic Build pane runs one of these CLIs in a PTY;
/// every tool owns its own login (a subscription, no API key). Leads with the
/// default-tool picker (which CLI new Build panes launch) and the opt-in
/// "installed only" filter for the "+ Agent" picker, then one callout per tool
/// in [`AiTool::ALL`] showing install state, sign-in, and — when missing — an
/// Install button that runs the tool's install command in a visible terminal.
fn tools_section(
    default_tool:    AiTool,
    filter_installed: bool,
    chat_access:     crate::chat_api::ChatAccess,
    focused:         Option<ProfileControl>,
) -> Element<'static, Message> {
    let f = |c: ProfileControl| focused == Some(c);
    let default_picker = ring(f(ProfileControl::DefaultTool), labeled_row(
        "Default tool:",
        pick_list(AiTool::all(), Some(default_tool), Message::PrefsDefaultToolChanged)
            .text_size(13)
            .into(),
    ));
    let filter_toggle = ring(f(ProfileControl::FilterInstalled), iced::widget::checkbox(
        "Only show installed tools in the + Agent picker", filter_installed,
    )
    .on_toggle(Message::PrefsFilterToolsToggled)
    .text_size(12)
    .into());

    // Research/Chat panes run the same Claude Code harness as a Build pane, in
    // the session's project directory — this is the ceiling on what it's handed.
    let access_picker = ring(f(ProfileControl::ChatAccess), labeled_row(
        "Chat pane access:",
        pick_list(
            crate::chat_api::ChatAccess::ALL,
            Some(chat_access),
            Message::PrefsChatAccessChanged,
        )
        .text_size(13)
        .into(),
    ));
    let access_detail = text(chat_access.detail()).font(UI_FONT).size(11);

    let mut col = column![
        default_picker,
        filter_toggle,
        access_picker,
        access_detail,
    ]
    .spacing(8);
    for tool in AiTool::all() {
        col = col.push(tool_callout(tool, focused));
    }
    // Add a user-defined CLI (e.g. another terminal agent) without a rebuild;
    // it then shows up here and in the "+ Agent" picker like a built-in.
    col = col.push(ring(
        f(ProfileControl::AddTool),
        button(text("+ Add tool").size(12).font(UI_FONT))
            .padding([5, 12])
            .on_press(Message::ToolDialogOpened(None))
            .style(buttons::secondary)
            .into(),
    ));
    col.into()
}

/// One tool's status callout: install state, sign-in hint, and an Install
/// button when the CLI isn't on `PATH`.
fn tool_callout(tool: AiTool, focused: Option<ProfileControl>) -> Element<'static, Message> {
    let installed = tool.on_path();
    let label     = tool.label();

    let status = if installed {
        text(format!("\u{2713} {label} is installed.")).size(12)
    } else {
        text(format!("\u{2717} {label} (the '{}' CLI) was not found.", tool.binary())).size(12)
    };

    let mut body = column![status].spacing(6);

    if installed {
        // Just the sign-in reminder — the tool handles its own auth.
        body = body.push(
            text(format!("Agent panes sign in through {label}. If you haven't yet, {}",
                         tool.login_hint()))
                .size(11),
        );
    } else if tool.has_install_command() {
        // Point at the install command and offer to run it in a terminal.
        body = body.push(
            text(format!("Agent panes need it. Install runs:  {}  — then {}",
                         tool.install_command(), tool.login_hint()))
                .size(11),
        );
        body = body.push(ring(
            focused == Some(ProfileControl::Install(tool)),
            install_button(tool),
        ));
    } else {
        // A custom tool with no install command the user gave — just say where
        // to put it (there's nothing to run).
        body = body.push(
            text(format!("Put the '{}' CLI on your PATH, then {}",
                         tool.binary(), tool.login_hint()))
                .size(11),
        );
    }

    // Custom tools can be edited or removed; built-ins are fixed.
    if tool.is_custom() {
        body = body.push(row![
            ring(
                focused == Some(ProfileControl::EditTool(tool)),
                button(text("Edit").size(12).font(UI_FONT))
                    .padding([4, 10])
                    .on_press(Message::ToolDialogOpened(Some(tool.as_str().to_string())))
                    .style(buttons::secondary)
                    .into(),
            ),
            ring(
                focused == Some(ProfileControl::RemoveTool(tool)),
                button(text("Remove").size(12).font(UI_FONT))
                    .padding([4, 10])
                    .on_press(Message::ToolRemoved(tool.as_str().to_string()))
                    .style(buttons::secondary)
                    .into(),
            ),
        ].spacing(8));
    }

    callout(tool_accent(tool), label, body.into())
}

/// "Install <tool>" button — emits [`Message::InstallTool`], which opens a
/// Terminals-plugin shell running the tool's install command.
fn install_button(tool: AiTool) -> Element<'static, Message> {
    let accent = tool_accent(tool);
    button(text(format!("Install {}", tool.label())).size(12).font(UI_FONT))
        .padding([5, 12])
        .on_press(Message::InstallTool(tool))
        .style(move |_theme, status| {
            let bg = match status {
                button::Status::Hovered => mix(accent, Color::WHITE, 0.12),
                _                       => accent,
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: Color::WHITE,
                border: Border { radius: 5.0.into(), ..Default::default() },
                ..button::Style::default()
            }
        })
        .into()
}

/// Optional BookStack notes-sync config. Everything here is empty by default;
/// until a URL and both token halves are filled in, the "Sync to BookStack"
/// button in the Notes tab stays hidden, so a user without a BookStack instance
/// can leave this untouched. The token is stored in plaintext in `prefs.json`,
/// the same as the Cloud SQL credential path — stated here so that's no surprise.
// Not rendered while the BookStack sync section is hidden in `profile_body`;
// kept so re-enabling is a one-line change.
#[allow(dead_code)]
fn bookstack_section<'a>(prefs: &'a Prefs) -> Element<'a, Message> {
    let status = if prefs.bookstack_configured() {
        text("Configured — the Notes tab shows a “Sync with BookStack” button.")
            .font(UI_FONT).size(11)
    } else {
        text("Fill in the URL and API token to enable syncing notes.")
            .font(UI_FONT).size(11)
    };

    column![
        text("Two-way sync between your notes and a BookStack wiki. Each project \
              becomes a book, each category a chapter, and each note a page — all \
              filed under a shelf. Syncing pushes local edits, pulls pages you \
              wrote in BookStack, and flags notes that changed on both sides for \
              you to resolve. Optional: leave blank if you don't use BookStack.")
            .font(UI_FONT).size(11),
        bookstack_field(BOOKSTACK_URL_INPUT, "URL:", "https://wiki.example.com", &prefs.bookstack_url,
                        false, Message::PrefsBookStackUrlEdited),
        bookstack_field("bookstack-tokenid-input", "Token ID:", "API token id", &prefs.bookstack_token_id,
                        false, Message::PrefsBookStackTokenIdEdited),
        bookstack_field("bookstack-secret-input", "Token secret:", "API token secret", &prefs.bookstack_token_secret,
                        true, Message::PrefsBookStackTokenSecretEdited),
        bookstack_field("bookstack-shelf-input", "Shelf:", crate::prefs::DEFAULT_BOOKSTACK_SHELF, &prefs.bookstack_shelf,
                        false, Message::PrefsBookStackShelfEdited),
        text("Create the token in BookStack under your profile → API Tokens. \
              It's stored in plaintext in prefs.json.")
            .font(UI_FONT).size(11),
        status,
    ]
    .spacing(6)
    .into()
}

/// One labeled config field for [`bookstack_section`]. `secure` masks the input
/// (used for the token secret).
fn bookstack_field<'a>(
    id:          &'static str,
    label:       &'a str,
    placeholder: &'a str,
    value:       &'a str,
    secure:      bool,
    on_input:    fn(String) -> Message,
) -> Element<'a, Message> {
    // The ids give the fields a stable Tab order and let the Alt+5 jump focus
    // the first one; Tab/Shift+Tab then walks them via iced's focus traversal
    // (see the Profile branch of `Message::TabPressed`).
    let input = text_input(placeholder, value)
        .id(text_input::Id::new(id))
        .on_input(on_input)
        .secure(secure)
        .size(12)
        .width(Length::Fill);
    labeled_row(label, input.into())
}

fn labeled_row<'a>(label: &'a str, control: Element<'a, Message>) -> Element<'a, Message> {
    row![
        text(label).size(13).width(Length::Fixed(110.0)),
        control,
    ]
    .align_y(Alignment::Center)
    .spacing(8)
    .into()
}

// ── Notes plugin ──────────────────────────────────────────────────────────────

/// Catalogue order of the note-body format buttons — shared by the format bar
/// and the focus ring so their order matches.
const NOTE_FORMATS: [NoteFormat; 12] = [
    NoteFormat::Bold, NoteFormat::Italic, NoteFormat::Strikethrough, NoteFormat::Code,
    NoteFormat::H1, NoteFormat::H2, NoteFormat::H3,
    NoteFormat::Bullet, NoteFormat::Numbered, NoteFormat::Quote, NoteFormat::CodeBlock,
    NoteFormat::Link,
];

/// One stop on the Notes panel's keyboard focus ring, in the order the panel
/// lays them out (list down the left, then the editor's controls). The free-form
/// body `text_editor` isn't a stop — iced 0.13 can't focus it by id — so it's
/// entered by pressing Enter on [`NotesFocus::Title`] (its `on_submit` →
/// `NotesFocusBody`) and left with Esc.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NotesFocus {
    NewNote,
    Search,
    /// A category group header (its key: the category name, or "" for General).
    Category(String),
    /// A note row, by id.
    Note(u64),
    // Editor side (only when a note is selected and no conflict is open):
    CatPick,
    CatInput,
    CatAdd,
    CatCancel,
    Pin,
    Prompt,
    Delete,
    Title,
    Format(NoteFormat),
    ViewMode(NoteViewMode),
}

impl NotesFocus {
    /// The text-input id to focus when the ring lands here, or `None` for a
    /// button (reached by blurring every field — see [`crate::ui::focus`]).
    pub fn text_input_id(&self) -> Option<text_input::Id> {
        match self {
            NotesFocus::Search   => Some(text_input::Id::new(NOTES_SEARCH_INPUT)),
            NotesFocus::Title    => Some(text_input::Id::new(NOTES_TITLE_INPUT)),
            NotesFocus::CatInput => Some(text_input::Id::new(NOTES_CATEGORY_INPUT)),
            _ => None,
        }
    }

    /// The message this control activates on Enter/Space — the same one its
    /// button/row uses. Text fields return `None` (they handle their own keys).
    /// `selected` is the selected note id, needed by the editor-side controls.
    /// `CatPick` is handled by the caller (it needs the category options).
    pub fn activate(&self, selected: Option<u64>) -> Option<Message> {
        match self {
            NotesFocus::NewNote    => Some(Message::NotesNewOpened),
            NotesFocus::Category(k) => Some(Message::NotesCategoryToggleCollapsed(k.clone())),
            NotesFocus::Note(id)   => Some(Message::NotesSelected(*id)),
            NotesFocus::CatAdd     => Some(Message::NotesCategoryCommit),
            NotesFocus::CatCancel  => Some(Message::NotesCategoryCancel),
            NotesFocus::Pin        => selected.map(Message::NotesPinToggled),
            NotesFocus::Prompt     => Some(Message::NotesPromptAgent),
            NotesFocus::Delete     => selected.map(Message::NotesDelete),
            NotesFocus::Format(f)  => Some(Message::NotesFormat(*f)),
            NotesFocus::ViewMode(m) => Some(Message::NotesViewMode(*m)),
            // Text fields and the pick_list (caller-handled) have no activate msg.
            NotesFocus::Search | NotesFocus::Title | NotesFocus::CatInput
            | NotesFocus::CatPick => None,
        }
    }
}

/// The Notes panel's focus ring in visual (Tab) order — list down the left, then
/// the selected note's editor controls. Must mirror exactly what [`notes_list`]
/// and [`notes_editor`] render, or the highlight and the index would disagree.
pub fn notes_focus_targets(notes: &NotesState, project: Option<&str>) -> Vec<NotesFocus> {
    let mut v = vec![NotesFocus::NewNote, NotesFocus::Search];

    // List — mirror `notes_list`'s grouping.
    let visible = notes.visible_notes(project);
    if !visible.is_empty() {
        let searching = notes.is_searching();
        let categories = notes.categories_in(project);
        if categories.is_empty() {
            v.extend(visible.iter().map(|n| NotesFocus::Note(n.id)));
        } else {
            for cat in &categories {
                let members: Vec<&&Note> = visible.iter()
                    .filter(|n| n.category.as_deref() == Some(cat.as_str()))
                    .collect();
                if members.is_empty() { continue; }
                v.push(NotesFocus::Category(cat.clone()));
                if searching || !notes.is_category_collapsed(cat) {
                    v.extend(members.iter().map(|n| NotesFocus::Note(n.id)));
                }
            }
            let uncat: Vec<&&Note> = visible.iter().filter(|n| n.category.is_none()).collect();
            if !uncat.is_empty() {
                v.push(NotesFocus::Category(String::new()));
                if searching || !notes.is_category_collapsed("") {
                    v.extend(uncat.iter().map(|n| NotesFocus::Note(n.id)));
                }
            }
        }
    }

    // Editor — mirror `notes_editor`, only when a note is selected, visible, and
    // no conflict has taken over the pane.
    let selected = notes.selected
        .and_then(|id| notes.notes.iter().find(|n| n.id == id))
        .filter(|n| n.visible_in(project));
    if notes.open_conflict().is_none() && selected.is_some() {
        if notes.adding_category {
            v.push(NotesFocus::CatInput);
            v.push(NotesFocus::CatAdd);
            v.push(NotesFocus::CatCancel);
        } else {
            v.push(NotesFocus::CatPick);
        }
        v.push(NotesFocus::Pin);
        v.push(NotesFocus::Prompt);
        v.push(NotesFocus::Delete);
        v.push(NotesFocus::Title);
        if notes.view_mode != NoteViewMode::Preview {
            v.extend(NOTE_FORMATS.iter().map(|f| NotesFocus::Format(*f)));
        }
        v.push(NotesFocus::ViewMode(NoteViewMode::Edit));
        v.push(NotesFocus::ViewMode(NoteViewMode::Split));
        v.push(NotesFocus::ViewMode(NoteViewMode::Preview));
    }
    v
}

fn notes_body<'a>(
    notes:           &'a NotesState,
    project:         Option<&'a str>,
    folder:          Color,
    pinned_base:     Color,
    global_base:     Color,
    bookstack_ready: bool,
    focus:           Option<usize>,
) -> Element<'a, Message> {
    // Resolve the ring index to the control it points at, so each builder can
    // light exactly the one it owns.
    let targets = notes_focus_targets(notes, project);
    let cur: Option<NotesFocus> = focus.and_then(|i| targets.get(i).cloned());
    let cur = cur.as_ref();

    let list = notes_list(notes, project, folder, pinned_base, global_base, bookstack_ready, cur);
    let editor = notes_editor(notes, project, folder, cur);

    row![
        container(list)
            .width(Length::Fixed(160.0))
            .height(Length::Fill),
        container(editor)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([0, 8]),
    ]
    .spacing(8)
    .height(Length::Fill)
    .into()
}

fn notes_list<'a>(
    notes:           &'a NotesState,
    project:         Option<&'a str>,
    folder:          Color,
    pinned_base:     Color,
    global_base:     Color,
    bookstack_ready: bool,
    cur:             Option<&NotesFocus>,
) -> Element<'a, Message> {
    // "+ New" opens the type chooser (Text note / Spec) as a modal, so the list
    // never shifts under the cursor the way an inline dropdown would.
    let new_btn = crate::ui::focus::highlight_themed(
        button(text("+ New").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::NotesNewOpened)
            .padding(buttons::PADDING)
            .style(buttons::primary)
            .width(Length::Fill),
        cur == Some(&NotesFocus::NewNote),
    );

    // Searches title, body, and category — see `NotesState::matches_search`.
    // ✕ clears it, and only appears while there's something to clear.
    let search = text_input("Search notes…", &notes.search)
        .id(text_input::Id::new(NOTES_SEARCH_INPUT))
        .on_input(Message::NotesSearchChanged)
        .size(12)
        .width(Length::Fill);
    let search_row: Element<'_, Message> = if notes.is_searching() {
        row![
            search,
            button(text("\u{2715}").font(ICON_FONT).size(10))
                .on_press(Message::NotesSearchCleared)
                .padding([4, 6])
                .style(buttons::secondary),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
    } else {
        search.into()
    };

    // Only this project's notes plus global ones — a note pinned to another
    // project stays out of the way — and only those matching the search.
    let visible: Vec<&Note> = notes.visible_notes(project);

    // Reserve room down the right for the scrollbar, which iced paints *over*
    // the content — without this it covers the right edge of the category and
    // note buttons once the list is tall enough to scroll.
    let mut list = Column::new()
        .spacing(2)
        .width(Length::Fill)
        .padding(padding::right(12));
    if visible.is_empty() {
        // Distinguish "you have no notes" from "your search hid them all" —
        // otherwise a stale filter reads as data loss.
        let msg = if notes.is_searching() { "(no matches)" } else { "(no notes)" };
        list = list.push(text(msg).size(11));
    } else {
        // A search forces every group open: the user asked to see matches, and
        // hiding some behind a fold they collapsed days ago would read as the
        // search having missed them. Collapse state is left untouched, so the
        // list folds back the way they left it once the search is cleared.
        let searching = notes.is_searching();
        let categories = notes.categories_in(project);
        if categories.is_empty() {
            // No categories in use — keep the list flat and uncluttered.
            for n in &visible {
                list = list.push(note_row(n, notes.selected == Some(n.id), None, pinned_base, global_base, cur));
            }
        } else {
            // Grouped: each named category (sorted), then the uncategorized
            // "General" group last. Empty groups are skipped.
            for cat in &categories {
                let members: Vec<&&Note> = visible.iter()
                    .filter(|n| n.category.as_deref() == Some(cat.as_str()))
                    .collect();
                if members.is_empty() { continue; }
                let collapsed = !searching && notes.is_category_collapsed(cat);
                list = list.push(category_header(cat, cat, collapsed, members.len(), folder, cur));
                if !collapsed {
                    for n in members {
                        list = list.push(note_row(n, notes.selected == Some(n.id), Some(folder), pinned_base, global_base, cur));
                    }
                }
            }
            let uncategorized: Vec<&&Note> = visible.iter()
                .filter(|n| n.category.is_none())
                .collect();
            if !uncategorized.is_empty() {
                let collapsed = !searching && notes.is_category_collapsed("");
                list = list.push(
                    category_header(UNCATEGORIZED_LABEL, "", collapsed, uncategorized.len(), folder, cur),
                );
                if !collapsed {
                    for n in uncategorized {
                        list = list.push(note_row(n, notes.selected == Some(n.id), Some(folder), pinned_base, global_base, cur));
                    }
                }
            }
        }
    }

    let mut col = column![
        new_btn,
        search_row,
        scrollable(list).height(Length::Fill),
    ]
    .spacing(6)
    .height(Length::Fill);

    // The BookStack sync footer only appears once the feature is configured in
    // Profile, so a user without a BookStack instance never sees it. Hidden
    // outright for now alongside the Profile sync section — flip this flag back
    // to re-enable; the `bookstack_footer` builder and wiring are kept intact.
    const SHOW_BOOKSTACK_SYNC: bool = false;
    if SHOW_BOOKSTACK_SYNC && bookstack_ready {
        col = col.push(bookstack_footer(notes));
    }

    col.into()
}

/// Two-way "Sync" button, the last run's status line, and — when the last sync
/// turned up notes that changed on both sides — a list of those conflicts, each
/// a button that opens its diff in the editor pane. Shown at the bottom of the
/// notes list when a BookStack instance is configured. The button is disabled
/// (and relabelled) while a sync is in flight.
fn bookstack_footer<'a>(notes: &'a NotesState) -> Element<'a, Message> {
    let syncing = notes.bookstack_syncing;
    let label = if syncing { "Syncing…" } else { "Sync with BookStack" };
    let mut btn = button(text(label).font(UI_FONT).size(buttons::TEXT_SIZE))
        .padding(buttons::PADDING)
        .style(buttons::secondary)
        .width(Length::Fill);
    // No on_press while syncing → the button reads as disabled and can't queue
    // a second concurrent run.
    if !syncing {
        btn = btn.on_press(Message::NotesSyncToBookStack);
    }

    let mut col = column![btn].spacing(4);
    if let Some(s) = notes.bookstack_status.as_deref() {
        col = col.push(text(s.to_string()).font(UI_FONT).size(10));
    }

    // Conflicts (both sides changed) are never auto-resolved — list each so the
    // user can open its diff and pick a side.
    if !notes.bookstack_conflicts.is_empty() {
        col = col.push(
            text(format!("\u{26A0} {} conflict(s) — review:", notes.bookstack_conflicts.len()))
                .font(UI_FONT).size(10)
                .color(CONFLICT_COLOR),
        );
        for c in &notes.bookstack_conflicts {
            let title = if c.local_title.trim().is_empty() { "Untitled" } else { c.local_title.as_str() };
            col = col.push(
                button(text(title.to_string()).font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::NotesConflictShow(c.note_id))
                    .padding(buttons::PADDING)
                    .style(buttons::secondary)
                    .width(Length::Fill),
            );
        }
    }

    // Pages authored in BookStack that no note points at — offered for import
    // rather than dumped into the list. Each has an Import (✓) and Dismiss (✕).
    if !notes.bookstack_pending_imports.is_empty() {
        col = col.push(
            text(format!("{} new page(s) in BookStack:", notes.bookstack_pending_imports.len()))
                .font(UI_FONT).size(10),
        );
        for p in &notes.bookstack_pending_imports {
            let title = if p.title.trim().is_empty() { "Untitled" } else { p.title.as_str() };
            col = col.push(
                row![
                    text(title.to_string()).font(UI_FONT).size(11).width(Length::Fill),
                    button(text("\u{2713}").font(ICON_FONT).size(11))
                        .on_press(Message::NotesImportPage(p.page_id))
                        .padding([2, 6])
                        .style(buttons::primary),
                    button(text("\u{2715}").font(ICON_FONT).size(11))
                        .on_press(Message::NotesDismissImport(p.page_id))
                        .padding([2, 6])
                        .style(buttons::secondary),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            );
        }
        col = col.push(
            row![
                button(text("Import all").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::NotesImportAll)
                    .padding(buttons::PADDING)
                    .style(buttons::secondary),
                button(text("Dismiss all").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::NotesDismissAllImports)
                    .padding(buttons::PADDING)
                    .style(buttons::secondary),
            ]
            .spacing(4),
        );
    }

    col.into()
}

/// Accent for conflict affordances and removed diff lines.
const CONFLICT_COLOR: Color = Color { r: 0.85, g: 0.42, b: 0.42, a: 1.0 };
/// Green for added diff lines (BookStack's version).
const ADDED_COLOR: Color = Color { r: 0.40, g: 0.72, b: 0.45, a: 1.0 };
/// Muted grey for unchanged (context) diff lines.
const CONTEXT_COLOR: Color = Color { r: 0.58, g: 0.58, b: 0.62, a: 1.0 };

/// Height of the folder-colored rule drawn beside notes filed in a category.
/// Fixed rather than `Fill` — a `Fill` child inside a shrink-height row would
/// stretch to the whole scrollable — and roughly the height of one note row.
const NOTE_RULE_HEIGHT: f32 = 28.0;

/// How far a note filed under a category is indented from the folder header.
const NOTE_INDENT: f32 = 10.0;

/// One selectable note button in the list. Every note leads with a 🗎 document
/// glyph so it never reads as a folder; project-pinned notes add a pushpin
/// (same idiom as pinned terminals). `folder` — `Some` for a note filed under a
/// category — indents the row behind a rule in that folder's color, tying it to
/// the header above it.
fn note_row<'a>(
    n:           &Note,
    selected:    bool,
    folder:      Option<Color>,
    pinned_base: Color,
    global_base: Color,
    cur:         Option<&NotesFocus>,
) -> Element<'a, Message> {
    let ringed = cur == Some(&NotesFocus::Note(n.id));
    let label = if n.title.is_empty() { "Untitled".to_string() } else { n.title.clone() };
    let mut content = row![
        text("\u{1F5CE}").font(ICON_FONT).size(buttons::TEXT_SIZE), // 🗎 — a note, not a folder
    ]
    .spacing(4)
    .align_y(Alignment::Center);
    if n.project.is_some() {
        content = content.push(text("\u{1F588}").font(ICON_FONT).size(buttons::TEXT_SIZE));
    }
    content = content.push(text(label).font(UI_FONT).size(buttons::TEXT_SIZE));
    // Spec notes wear a small chip so they stand out from plain notes.
    if n.kind == NoteKind::Spec {
        content = content.push(Space::with_width(Length::Fill));
        content = content.push(
            text("SPEC")
                .font(UI_FONT)
                .size(9)
                .style(|t: &Theme| text::Style { color: Some(t.palette().primary) }),
        );
    }

    let btn = button(content)
        .on_press(Message::NotesSelected(n.id))
        .padding(buttons::PADDING)
        // The button's own color carries the scope: the user's (or theme's)
        // pinned color for a project note, global color for a global one.
        .style(buttons::note_item(
            selected,
            Some(if n.project.is_some() { pinned_base } else { global_base }),
        ))
        .width(Length::Fill);

    let Some(folder) = folder else {
        return crate::ui::focus::highlight_themed(btn, ringed);
    };

    row![
        container(Space::new(Length::Fixed(2.0), Length::Fixed(NOTE_RULE_HEIGHT)))
            .style(move |_theme: &Theme| container::Style {
                background: Some(Background::Color(Color { a: 0.85, ..folder })),
                border: Border { radius: 1.0.into(), ..Border::default() },
                ..container::Style::default()
            }),
        crate::ui::focus::highlight_themed(btn, ringed),
    ]
    .spacing(NOTE_INDENT - 2.0)
    .padding(padding::left(NOTE_INDENT))
    .align_y(Alignment::Center)
    .into()
}

/// A collapsible category section header in the notes list. `key` is the value
/// passed back to toggle collapse (the category name, or "" for uncategorized).
/// Folders wear the submodule highlight color (the user's Profile pick, shared
/// with the file browser) plus a 🗁/🗀 folder glyph, so a group header never
/// reads as one of the theme-colored note rows filed under it.
fn category_header<'a>(
    label:     &str,
    key:       &str,
    collapsed: bool,
    count:     usize,
    folder:    Color,
    cur:       Option<&NotesFocus>,
) -> Element<'a, Message> {
    let caret = if collapsed { "\u{25B8}" } else { "\u{25BE}" };   // ▸ / ▾
    let glyph = if collapsed { "\u{1F5C0}" } else { "\u{1F5C1}" }; // 🗀 / 🗁
    let header = row![
        text(caret.to_string()).font(ICON_FONT).size(10),
        text(glyph.to_string()).font(ICON_FONT).size(12),
        text(label.to_string()).font(UI_FONT).size(11),
        Space::new(Length::Fill, Length::Shrink),
        text(count.to_string()).font(UI_FONT).size(10),
    ]
    .spacing(5)
    .align_y(Alignment::Center);
    let ringed = cur == Some(&NotesFocus::Category(key.to_string()));
    crate::ui::focus::highlight_themed(
        button(header)
            .on_press(Message::NotesCategoryToggleCollapsed(key.to_string()))
            .padding([5, 7])
            .style(buttons::note_category(folder, collapsed))
            .width(Length::Fill),
        ringed,
    )
}

fn notes_editor<'a>(
    notes:   &'a NotesState,
    project: Option<&'a str>,
    folder:  Color,
    cur:     Option<&NotesFocus>,
) -> Element<'a, Message> {
    // A conflict under review takes over the pane: the diff and the choice
    // matter more than whatever note happens to be selected behind it.
    if let Some(conflict) = notes.open_conflict() {
        return conflict_view(conflict);
    }

    // A note left selected from another project isn't in the visible list —
    // treat it the same as no selection so it can't be edited blind.
    let selected = notes.selected
        .and_then(|id| notes.notes.iter().find(|n| n.id == id))
        .filter(|n| n.visible_in(project));
    let Some(note) = selected else {
        return container(
            text("Select a note on the left, or click + New to create one.")
                .size(12),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    };
    let id = note.id;

    // 🖈 pushpin (matches the Terminals plugin) — pinned notes belong to this
    // project only; unpinned ones are global and show in every project.
    let pinned    = note.project.is_some();
    let pin_style = if pinned { buttons::primary } else { buttons::secondary };
    let pin_tip   = if pinned {
        "Pinned to this project — click to make global"
    } else {
        "Global note — click to pin to this project"
    };

    // Actions sit on their own row above the title so the name field can span
    // the full width of the pane below them. The category picker rides on the
    // left of this row; the note actions sit on the right.
    let actions = row![
        notes_category_row(notes, note, project, folder, cur),
        Space::new(Length::Fill, Length::Shrink),
        crate::ui::focus::highlight_themed(
            with_tip(
                button(text("\u{1F588}").font(ICON_FONT).size(14))
                    .on_press(Message::NotesPinToggled(id))
                    .padding(buttons::PADDING)
                    .style(pin_style),
                pin_tip,
            ),
            cur == Some(&NotesFocus::Pin),
        ),
        crate::ui::focus::highlight_themed(
            button(text("→ Prompt").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::NotesPromptAgent)
                .padding(buttons::PADDING)
                .style(buttons::primary),
            cur == Some(&NotesFocus::Prompt),
        ),
        crate::ui::focus::highlight_themed(
            button(text("Delete").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::NotesDelete(id))
                .padding(buttons::PADDING)
                .style(buttons::danger),
            cur == Some(&NotesFocus::Delete),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let header = column![
        actions,
        text_input("Title", &notes.title_input)
            .id(text_input::Id::new(NOTES_TITLE_INPUT))
            .on_input(Message::NotesTitleEdited)
            .on_submit(Message::NotesFocusBody)
            .size(14)
            .width(Length::Fill),
    ]
    .spacing(8);

    let editor = || {
        text_editor(&notes.body_content)
            .on_action(Message::NotesContentAction)
            .key_binding(notes_key_binding)
            .font(Font::MONOSPACE)
            .height(Length::Fill)
    };
    let rendered = || {
        container(preview::markdown(&notes.body_content.text()))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(container::bordered_box)
    };

    let body: Element<'_, Message> = match notes.view_mode {
        NoteViewMode::Edit    => editor().into(),
        NoteViewMode::Preview => rendered().into(),
        NoteViewMode::Split   => row![
            container(editor()).width(Length::FillPortion(1)).height(Length::Fill),
            container(rendered()).width(Length::FillPortion(1)).height(Length::Fill),
        ]
        .spacing(8)
        .height(Length::Fill)
        .into(),
    };

    column![
        header,
        notes_format_bar(notes.view_mode, cur),
        body,
    ]
    .spacing(8)
    .height(Length::Fill)
    .into()
}

/// The conflict-resolution pane, shown in place of the editor while a conflict
/// is open. A header, the two-way choice, and a unified line diff of the local
/// note (`−`) against the BookStack page (`+`) so the user sees exactly what
/// differs before picking a side.
fn conflict_view<'a>(c: &'a crate::bookstack::Conflict) -> Element<'a, Message> {
    let id = c.note_id;
    let title = if c.local_title.trim().is_empty() { "Untitled" } else { c.local_title.as_str() };

    let header = column![
        row![
            text(format!("\u{26A0} Conflict: {title}")).font(UI_FONT).size(15).color(CONFLICT_COLOR),
            Space::new(Length::Fill, Length::Shrink),
            button(text("Close").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::NotesConflictClose)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
        ]
        .align_y(Alignment::Center),
        text("This note changed both here and in BookStack since the last sync. \
              Nothing has been overwritten — choose which version to keep.")
            .font(UI_FONT).size(11),
    ]
    .spacing(6);

    let choose = row![
        button(text("Keep my version").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::NotesConflictKeepLocal(id))
            .padding(buttons::PADDING)
            .style(buttons::primary),
        button(text("Use BookStack version").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::NotesConflictUseRemote(id))
            .padding(buttons::PADDING)
            .style(buttons::danger),
        Space::new(Length::Fill, Length::Shrink),
        text("\u{2212} yours").font(Font::MONOSPACE).size(10).color(CONFLICT_COLOR),
        text("+ BookStack").font(Font::MONOSPACE).size(10).color(ADDED_COLOR),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut diff = Column::new().spacing(1).width(Length::Fill);
    // The title diffs on its own line first (when it changed), then the body.
    if c.local_title != c.remote_title {
        diff = diff.push(text("Title").font(UI_FONT).size(11));
        diff = diff.push(diff_line(DiffTag::Del, &c.local_title));
        diff = diff.push(diff_line(DiffTag::Add, &c.remote_title));
        diff = diff.push(text(" ").size(6));
    }
    for (tag, line) in line_diff(&c.local_body, &c.remote_body) {
        diff = diff.push(diff_line(tag, &line));
    }

    column![
        header,
        choose,
        container(scrollable(diff))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(6)
            .style(container::bordered_box),
    ]
    .spacing(8)
    .height(Length::Fill)
    .into()
}

/// One line of a [`line_diff`], rendered with its marker and color.
fn diff_line<'a>(tag: DiffTag, line: &str) -> Element<'a, Message> {
    let (prefix, color) = match tag {
        DiffTag::Del  => ("\u{2212} ", CONFLICT_COLOR),
        DiffTag::Add  => ("+ ", ADDED_COLOR),
        DiffTag::Same => ("  ", CONTEXT_COLOR),
    };
    text(format!("{prefix}{line}")).font(Font::MONOSPACE).size(12).color(color).into()
}

/// Which side a diff line belongs to.
#[derive(Clone, Copy)]
enum DiffTag { Same, Add, Del }

/// A unified line diff of `old` → `new`, built from a longest-common-subsequence
/// table. Sized for notes, not large files — the table is O(lines²).
fn line_diff(old: &str, new: &str) -> Vec<(DiffTag, String)> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let (n, m) = (a.len(), b.len());

    // lcs[i][j] = length of the LCS of a[i..] and b[j..].
    let mut lcs = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }

    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if a[i] == b[j] {
            out.push((DiffTag::Same, a[i].to_string()));
            i += 1;
            j += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            out.push((DiffTag::Del, a[i].to_string()));
            i += 1;
        } else {
            out.push((DiffTag::Add, b[j].to_string()));
            j += 1;
        }
    }
    while i < n { out.push((DiffTag::Del, a[i].to_string())); i += 1; }
    while j < m { out.push((DiffTag::Add, b[j].to_string())); j += 1; }
    out
}

/// Category picker for the selected note. Normally a dropdown of existing
/// categories plus "General" (uncategorized) and "+ New category…"; while the
/// user is naming a new category it becomes a small text field with Add/Cancel.
fn notes_category_row<'a>(
    notes:   &'a NotesState,
    note:    &Note,
    project: Option<&'a str>,
    folder:  Color,
    cur:     Option<&NotesFocus>,
) -> Element<'a, Message> {
    let label = text("Category").font(UI_FONT).size(11);

    if notes.adding_category {
        let input = text_input("New category", &notes.category_input)
            .id(text_input::Id::new(NOTES_CATEGORY_INPUT))
            .on_input(Message::NotesCategoryInput)
            .on_submit(Message::NotesCategoryCommit)
            .size(13)
            .width(Length::Fixed(150.0));
        return row![
            label,
            input,
            crate::ui::focus::highlight_themed(
                button(text("Add").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::NotesCategoryCommit)
                    .padding([4, 8])
                    .style(buttons::primary),
                cur == Some(&NotesFocus::CatAdd),
            ),
            crate::ui::focus::highlight_themed(
                button(text("Cancel").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::NotesCategoryCancel)
                    .padding([4, 8])
                    .style(buttons::secondary),
                cur == Some(&NotesFocus::CatCancel),
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into();
    }

    // No standing category → leave the pick_list unselected so it shows its
    // "Categorize" placeholder as the button label; a chosen category shows its
    // own name instead.
    let selected = note.category.as_ref().map(|c| CategoryChoice::Named(c.clone()));
    // General (uncategorized) first, existing categories, then the new-category
    // action last — matching the grouped order in the list.
    let mut options = vec![CategoryChoice::Uncategorized];
    options.extend(notes.categories_in(project).into_iter().map(CategoryChoice::Named));
    options.push(CategoryChoice::NewCategory);

    crate::ui::focus::highlight_themed(
        pick_list(options, selected, Message::NotesCategorySelected)
            .placeholder("Categorize")
            .text_size(buttons::TEXT_SIZE)
            .padding(buttons::PADDING)
            .style(buttons::pick_list_note_category(note.category.is_some().then_some(folder))),
        cur == Some(&NotesFocus::CatPick),
    )
}

/// Markdown formatting toolbar shown above the note body editor, with the
/// Edit / Split / Preview view-mode toggle on the right. Formatting buttons
/// are hidden in Preview mode since there is no editor to apply them to.
fn notes_format_bar<'a>(mode: NoteViewMode, cur: Option<&NotesFocus>) -> Element<'a, Message> {
    let btn = |label: &'a str, tip: &'a str, fmt: NoteFormat| {
        crate::ui::focus::highlight_themed(
            with_tip(
                button(text(label).font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::NotesFormat(fmt))
                    .padding([4, 8])
                    .style(buttons::secondary),
                tip,
            ),
            cur == Some(&NotesFocus::Format(fmt)),
        )
    };
    let mode_btn = |label: &'a str, tip: &'a str, m: NoteViewMode| {
        crate::ui::focus::highlight_themed(
            with_tip(
                button(text(label).font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::NotesViewMode(m))
                    .padding([4, 8])
                    .style(buttons::toggle(mode == m)),
                tip,
            ),
            cur == Some(&NotesFocus::ViewMode(m)),
        )
    };

    // The formatting buttons live in a horizontally-scrollable strip: when the
    // pane is narrower than their combined width they scroll rather than squish
    // or push the view-mode toggle off-screen. The mode toggle stays pinned to
    // the right, always visible.
    let mut fmt = row![].spacing(3).align_y(Alignment::Center);
    if mode != NoteViewMode::Preview {
        fmt = fmt
            .push(btn("B",   "Bold (Ctrl+B)",        NoteFormat::Bold))
            .push(btn("I",   "Italic (Ctrl+I)",      NoteFormat::Italic))
            .push(btn("S",   "Strikethrough",        NoteFormat::Strikethrough))
            .push(btn("<>",  "Inline code (Ctrl+E)", NoteFormat::Code))
            .push(btn("H1",  "Heading 1",            NoteFormat::H1))
            .push(btn("H2",  "Heading 2",            NoteFormat::H2))
            .push(btn("H3",  "Heading 3",            NoteFormat::H3))
            .push(btn("•",   "Bullet list",          NoteFormat::Bullet))
            .push(btn("1.",  "Numbered list",        NoteFormat::Numbered))
            .push(btn(">",   "Quote",                NoteFormat::Quote))
            .push(btn("```", "Code block",           NoteFormat::CodeBlock))
            .push(btn("[↗]", "Link (Ctrl+K)",        NoteFormat::Link));
    }
    let fmt_strip = scrollable(fmt)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ))
        .width(Length::Fill);

    row![
        fmt_strip,
        mode_btn("Edit",    "Markdown source only",            NoteViewMode::Edit),
        mode_btn("Split",   "Source and preview side by side", NoteViewMode::Split),
        mode_btn("Preview", "Rendered preview only",           NoteViewMode::Preview),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// Keyboard shortcuts for the note body editor — Ctrl+B/I/E/K apply markdown
/// formatting, Tab/Shift+Tab indent and outdent; everything else falls through
/// to the default bindings.
fn notes_key_binding(
    kp: text_editor::KeyPress,
) -> Option<text_editor::Binding<Message>> {
    use iced::keyboard::{key, Key};
    use text_editor::{Binding, Status};

    // Global chords belong to the app — don't also act on them here (e.g.
    // Ctrl+Shift+Enter answering an agent prompt must not add a newline).
    if crate::app::is_app_chord(&kp.key, kp.modifiers) {
        return None;
    }

    // Tab indents rather than moving focus. The default binding drops it (it
    // arrives as the control character \t), so it would otherwise fall through
    // to the app-level Tab handler and reach a terminal.
    // Ctrl+Tab stays a pane-cycle chord, so only plain Tab / Shift+Tab indent.
    if kp.status == Status::Focused
        && matches!(kp.key, Key::Named(key::Named::Tab))
        && !kp.modifiers.command()
        && !kp.modifiers.alt()
    {
        return Some(Binding::Custom(if kp.modifiers.shift() {
            Message::NotesOutdent
        } else {
            Message::NotesIndent
        }));
    }

    if kp.status == Status::Focused && kp.modifiers.command() {
        if let Key::Character(c) = &kp.key {
            let fmt = match c.as_str() {
                "b" => Some(NoteFormat::Bold),
                "i" => Some(NoteFormat::Italic),
                "e" => Some(NoteFormat::Code),
                "k" => Some(NoteFormat::Link),
                _   => None,
            };
            if let Some(fmt) = fmt {
                return Some(Binding::Custom(Message::NotesFormat(fmt)));
            }
        }
    }
    Binding::from_key_press(kp)
}

// ── Terminals plugin ──────────────────────────────────────────────────────────

/// One stop on the Terminals tab's keyboard focus ring, in visual (Tab) order:
/// the left list (`New`, then each terminal row) first, then — when a terminal
/// is selected — its detail header (Name field, Pin, Delete). The embedded
/// terminal keeps its own PTY focus and is not a stop; it's entered by pressing
/// Enter in the Name field (its `on_submit` → `TerminalPluginFocusTerminal`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TermFocus {
    New,
    Terminal(crate::terminal::TerminalId),
    Name,
    Pin,
    Delete,
}

impl TermFocus {
    /// The text-input id to focus when the ring lands here, or `None` for a
    /// button (reached by blurring every field — see [`crate::ui::focus`]).
    pub fn text_input_id(&self) -> Option<text_input::Id> {
        matches!(self, TermFocus::Name)
            .then(|| text_input::Id::new(TERMINAL_NAME_INPUT))
    }

    /// The message this stop activates on Enter/Space — the same one its control
    /// uses. The Name field returns `None` (it handles its own keys; Enter there
    /// focuses the terminal via the field's `on_submit`).
    pub fn activate(&self, terms: &TerminalsState) -> Option<Message> {
        match self {
            TermFocus::New          => Some(Message::TerminalPluginNew),
            TermFocus::Terminal(id) => Some(Message::TerminalPluginSelected(*id)),
            TermFocus::Pin          => terms.selected.map(Message::TerminalPluginPinToggled),
            TermFocus::Delete       => terms.selected.map(Message::TerminalPluginDelete),
            TermFocus::Name         => None,
        }
    }
}

/// The Terminals tab's focus ring in visual (Tab) order. Must mirror exactly
/// what [`terminals_list`] and [`terminal_body`] render — the list, then the
/// selected terminal's header controls — or the highlight and the index disagree.
pub fn terminals_focus_targets(terms: &TerminalsState) -> Vec<TermFocus> {
    let mut v = vec![TermFocus::New];
    for t in &terms.terminals {
        v.push(TermFocus::Terminal(t.id));
    }
    // Detail header only when a terminal is selected and still present.
    if terms.selected.and_then(|id| terms.terminal(id)).is_some() {
        v.push(TermFocus::Name);
        v.push(TermFocus::Pin);
        v.push(TermFocus::Delete);
    }
    v
}

fn terminals_body(
    terms: &TerminalsState,
    font_scale: TerminalFontScale,
    show_containers: bool,
    focus: Option<usize>,
) -> Element<'_, Message> {
    // Resolve the ring index to the stop it points at, so each control can light
    // exactly the one it owns.
    let targets = terminals_focus_targets(terms);
    let cur: Option<TermFocus> = focus.and_then(|i| targets.get(i).cloned());
    let cur = cur.as_ref();

    row![
        container(terminals_list(terms, cur))
            .width(Length::Fixed(160.0))
            .height(Length::Fill),
        container(terminal_body(terms, font_scale, show_containers, cur))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([0, 8]),
    ]
    .spacing(8)
    .height(Length::Fill)
    .into()
}

fn terminals_list<'a>(terms: &'a TerminalsState, cur: Option<&TermFocus>) -> Element<'a, Message> {
    let new_btn = crate::ui::focus::highlight_themed_w(
        button(text("+ New").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::TerminalPluginNew)
            .padding(buttons::PADDING)
            .style(buttons::primary)
            .width(Length::Fill),
        cur == Some(&TermFocus::New),
        Length::Fill,
    );

    let mut list = Column::new().spacing(2).width(Length::Fill);
    if terms.terminals.is_empty() {
        list = list.push(text("(no terminals)").size(11));
    } else {
        for t in &terms.terminals {
            let selected = terms.selected == Some(t.id);
            let label = if t.name.is_empty() {
                format!("#{}", t.id)
            } else {
                t.name.clone()
            };
            let name_text = text(label).font(UI_FONT).size(buttons::TEXT_SIZE);
            // Pinned terminals carry a filled star so they read as persistent
            // even when not selected. The star needs the icon font.
            let content: Element<'_, Message> = if t.pinned {
                row![
                    text("\u{2605}").font(ICON_FONT).size(buttons::TEXT_SIZE),
                    name_text,
                ]
                .spacing(4)
                .align_y(Alignment::Center)
                .into()
            } else {
                name_text.into()
            };
            list = list.push(crate::ui::focus::highlight_themed_w(
                button(content)
                    .on_press(Message::TerminalPluginSelected(t.id))
                    .padding(buttons::PADDING)
                    .style(buttons::toggle(selected))
                    .width(Length::Fill),
                cur == Some(&TermFocus::Terminal(t.id)),
                Length::Fill,
            ));
        }
    }

    column![
        new_btn,
        scrollable(list).height(Length::Fill),
    ]
    .spacing(6)
    .height(Length::Fill)
    .into()
}

/// The `⬢ bottle` badge showing which toolbox a shell is currently inside —
/// the same hexagon toolbox itself puts in the container's prompt. Empty when
/// the shell is on the host, or when the user isn't on an immutable system.
fn container_badge(t: &crate::terminals::PluginTerminal, show: bool) -> Element<'static, Message> {
    let Some(c) = show.then(|| t.pane.container()).flatten() else {
        return Space::new(Length::Shrink, Length::Shrink).into();
    };
    row![
        text("\u{2B22}").font(ICON_FONT).size(11),
        text(c.name).font(UI_FONT).size(11),
    ]
    .spacing(3)
    .align_y(Alignment::Center)
    .into()
}

fn terminal_body<'a>(
    terms: &'a TerminalsState,
    font_scale: TerminalFontScale,
    show_containers: bool,
    cur: Option<&TermFocus>,
) -> Element<'a, Message> {
    let Some(id) = terms.selected else {
        return container(
            text("Click + New to start a shell terminal in this session's working directory.")
                .size(12),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    };

    let Some(t) = terms.terminal(id) else {
        return container(text("Terminal not found.").size(12)).padding(16).into();
    };

    // 🖈 pushpin (matches the session-tab pin) — pinned terminals are
    // respawned on next launch. Primary style when pinned, secondary when not.
    let pin_glyph = "\u{1F588}";
    let pin_style = if t.pinned { buttons::primary } else { buttons::secondary };
    let header = row![
        crate::ui::focus::highlight_themed_w(
            text_input("Name", &terms.name_input)
                .id(text_input::Id::new(TERMINAL_NAME_INPUT))
                .on_input(Message::TerminalPluginNameEdited)
                .on_submit(Message::TerminalPluginFocusTerminal)
                .size(14)
                .width(Length::Fill),
            cur == Some(&TermFocus::Name),
            Length::Fill,
        ),
        container_badge(t, show_containers),
        crate::ui::focus::highlight_themed(
            button(text(pin_glyph).font(ICON_FONT).size(14))
                .on_press(Message::TerminalPluginPinToggled(id))
                .padding(buttons::PADDING)
                .style(pin_style),
            cur == Some(&TermFocus::Pin),
        ),
        crate::ui::focus::highlight_themed(
            button(text("Delete").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::TerminalPluginDelete(id))
                .padding(buttons::PADDING)
                .style(buttons::danger),
            cur == Some(&TermFocus::Delete),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let body = terminal_ui::view(terminal_ui::View {
        id:         t.id,
        grid:       t.pane.grid.clone(),
        master:     t.pane.master(),
        focused:    terms.focused,
        is_shell:   true,
        font_scale,
        selection:  t.pane.selection,
        transcript: false,
        find:       None,
    });

    column![header, body]
        .spacing(8)
        .height(Length::Fill)
        .into()
}

// ── styling ───────────────────────────────────────────────────────────────────

fn tab_bar_bg(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(24, 24, 32))),
        border:     Border { color: Color::from_rgb8(55, 55, 68), width: 0.0, radius: 0.0.into() },
        ..Default::default()
    }
}

fn panel_bg(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(28, 28, 36))),
        border:     Border { color: Color::from_rgb8(55, 55, 68), width: 1.0, radius: 0.0.into() },
        ..Default::default()
    }
}

fn handle_bg(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(55, 55, 68))),
        border:     Border { color: Color::TRANSPARENT, width: 0.0, radius: 0.0.into() },
        ..Default::default()
    }
}

#[cfg(test)]
mod ring_tests {
    use super::*;
    use crate::prefs::Prefs;

    // The Alt+1…9 jump maps a digit onto ORDER, so its length and leading
    // entries are a contract with that chord. Guard it here.
    #[test]
    fn section_order_matches_alt_digit_jump() {
        assert_eq!(ProfileSection::ORDER.len(), 8);
        assert_eq!(ProfileSection::ORDER[0], ProfileSection::Appearance);
        assert_eq!(ProfileSection::ORDER[2], ProfileSection::Notes);
        assert_eq!(ProfileSection::ORDER[7], ProfileSection::Privacy);
        // BookStack is intentionally not in ORDER while its UI is hidden.
        assert!(!ProfileSection::ORDER.contains(&ProfileSection::BookStack));
    }

    #[test]
    fn controls_match_the_rendered_rows() {
        let p = Prefs::default();
        use ProfileControl as C;
        assert_eq!(
            section_controls(ProfileSection::Appearance, &p),
            vec![C::Theme, C::Mode, C::FontSize, C::TermFont],
        );
        assert_eq!(
            section_controls(ProfileSection::MoveHighlight, &p),
            vec![C::FlashBrightness, C::FlashWidth, C::FlashSeconds],
        );
        assert_eq!(section_controls(ProfileSection::Notifications, &p), vec![C::Notifications]);
        assert_eq!(section_controls(ProfileSection::Privacy, &p), vec![C::Telemetry]);
        // Shell leads with the immutable toggle, then one control per ls flag.
        assert_eq!(
            section_controls(ProfileSection::Shell, &p).len(),
            1 + crate::prefs::LS_FLAGS.len(),
        );
        // No ring for the text-only / read-only sections.
        assert!(section_controls(ProfileSection::BookStack, &p).is_empty());
        assert!(section_controls(ProfileSection::Shortcuts, &p).is_empty());
    }

    #[test]
    fn ring_section_skips_sections_without_controls() {
        let p = Prefs::default();
        let mut open = std::collections::HashSet::new();
        // Only a no-control section open → nothing for the ring to drive.
        open.insert(ProfileSection::BookStack);
        open.insert(ProfileSection::Shortcuts);
        assert_eq!(ring_section(&open, &p), None);
        // Add a real one → it becomes the ring section, in display order.
        open.insert(ProfileSection::Privacy);
        assert_eq!(ring_section(&open, &p), Some(ProfileSection::Privacy));
        // Appearance sorts earlier in ORDER, so it wins when both are open.
        open.insert(ProfileSection::Appearance);
        assert_eq!(ring_section(&open, &p), Some(ProfileSection::Appearance));
    }

    fn term(id: crate::terminal::TerminalId, name: &str) -> crate::terminals::PluginTerminal {
        crate::terminals::PluginTerminal {
            id,
            name: name.into(),
            // /bin/true spawns and exits at once — we only read the id/name here,
            // never the PTY, so the child lifecycle is irrelevant.
            pane: crate::terminal::TerminalPane::spawn(id, "true", None).expect("spawn true"),
            pinned: false,
        }
    }

    #[test]
    fn terminals_ring_lists_then_detail_when_selected() {
        let mut terms = crate::terminals::TerminalsState::new();
        terms.terminals.push(term(1, "a"));
        terms.terminals.push(term(2, "b"));
        // Nothing selected → the list only (New, then each terminal row).
        assert_eq!(
            terminals_focus_targets(&terms),
            vec![TermFocus::New, TermFocus::Terminal(1), TermFocus::Terminal(2)],
        );
        // Select one → its header stops follow the list.
        terms.selected = Some(1);
        assert_eq!(
            terminals_focus_targets(&terms),
            vec![
                TermFocus::New, TermFocus::Terminal(1), TermFocus::Terminal(2),
                TermFocus::Name, TermFocus::Pin, TermFocus::Delete,
            ],
        );
        // A selection pointing at a gone terminal shows no detail stops.
        terms.selected = Some(99);
        assert_eq!(
            terminals_focus_targets(&terms),
            vec![TermFocus::New, TermFocus::Terminal(1), TermFocus::Terminal(2)],
        );
    }
}
