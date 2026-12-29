use iced::{Alignment, Background, Border, Color, Element, Length, Renderer, Theme};
use iced::widget::{button, container, mouse_area, row, scrollable, text, text_input, tooltip};

use crate::app::{Message, SplitSlot};
use crate::fonts::{ICON_FONT, UI_FONT};
use crate::session::Session;
use crate::theme::ThemeColors;
use crate::ui::buttons;
use crate::ui::focus;

/// Widget id of the inline session-rename field, so the ring can drop the caret
/// straight in when it lands on a `RenameInput` stop. Matches the id set in
/// [`view`]'s renaming branch.
const SESSION_RENAME_INPUT: &str = "session-rename";

/// One stop on the session tab bar's keyboard focus ring, in visual (Tab) order:
/// each tab left-to-right (its select body, then the inline rename/change-dir/
/// split/pin/close buttons), then the trailing `+`. A tab mid-rename swaps its
/// six stops for the inline editor's three. The ☰ grab handle is drag-only (no
/// keyboard action), so it isn't a stop. Tabs are keyed by index into `sessions`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TabFocus {
    Select(usize),
    Rename(usize),
    ChangeDir(usize),
    Split(usize),
    Pin(usize),
    Close(usize),
    RenameInput(usize),
    RenameConfirm(usize),
    RenameCancel(usize),
    New,
}

impl TabFocus {
    /// The text-input id to focus when the ring lands here, or `None` for a
    /// button (reached by blurring every field — see [`crate::ui::focus`]).
    pub fn text_input_id(&self) -> Option<text_input::Id> {
        matches!(self, TabFocus::RenameInput(_))
            .then(|| text_input::Id::new(SESSION_RENAME_INPUT))
    }

    /// The message this stop activates on Enter/Space — the same one its control
    /// uses. The rename field returns `None` (it handles its own keys). `sessions`
    /// resolves a tab index to the session id the split/pin messages take.
    pub fn activate(&self, sessions: &[Session]) -> Option<Message> {
        let id = |i: usize| sessions.get(i).map(|s| s.id);
        match self {
            TabFocus::Select(i)       => Some(Message::SessionSelected(*i)),
            TabFocus::Rename(i)       => Some(Message::SessionRenameStarted(*i)),
            TabFocus::ChangeDir(i)    => Some(Message::ProjectDirPickOpened(*i)),
            TabFocus::Split(i)        => id(*i).map(Message::SessionSplitToggled),
            TabFocus::Pin(i)          => id(*i).map(Message::SessionPinToggled),
            TabFocus::Close(i)        => Some(Message::SessionCloseRequested(*i)),
            TabFocus::RenameConfirm(_) => Some(Message::SessionRenameConfirmed),
            TabFocus::RenameCancel(_)  => Some(Message::SessionRenameCancelled),
            TabFocus::New             => Some(Message::NewSessionRequested),
            TabFocus::RenameInput(_)  => None,
        }
    }
}

/// The session tab bar's focus ring in visual (Tab) order. Must mirror exactly
/// what [`view`] renders — each tab's controls (or its inline rename editor),
/// then the trailing `+` — or the highlight and the index disagree.
pub fn focus_targets(sessions: &[Session], renaming: &Option<(usize, String)>) -> Vec<TabFocus> {
    let mut v = Vec::new();
    for idx in 0..sessions.len() {
        if matches!(renaming, Some((i, _)) if *i == idx) {
            v.push(TabFocus::RenameInput(idx));
            v.push(TabFocus::RenameConfirm(idx));
            v.push(TabFocus::RenameCancel(idx));
        } else {
            v.push(TabFocus::Select(idx));
            v.push(TabFocus::Rename(idx));
            v.push(TabFocus::ChangeDir(idx));
            v.push(TabFocus::Split(idx));
            v.push(TabFocus::Pin(idx));
            v.push(TabFocus::Close(idx));
        }
    }
    v.push(TabFocus::New);
    v
}

/// Renders the session tab bar.
///
/// When `slot` is `Some`, the bar lives inside a split slot — clicking a tab
/// swaps that slot to display the chosen session rather than mutating the
/// global active session, and `active` should be the slot's current session
/// index (so the right tab is highlighted on its side).
pub fn view<'a>(
    sessions:    &'a [Session],
    active:      usize,
    renaming:    &'a Option<(usize, String)>,
    split_ids:   Option<(usize, usize)>,
    slot:        Option<SplitSlot>,
    dragging:    Option<usize>,
    // `(session id, style)` of a just-moved tab's fading move-highlight.
    flash:       Option<(usize, buttons::FlashStyle)>,
    colors:      ThemeColors,
    // Keyboard focus-ring index into `focus_targets`, or `None` when unarmed.
    focus:       Option<usize>,
) -> Element<'a, Message, Theme, Renderer> {
    // Resolve the ring index to the stop it points at, so each control can light
    // exactly the one it owns.
    let targets = focus_targets(sessions, renaming);
    let cur: Option<TabFocus> = focus.and_then(|i| targets.get(i).cloned());
    let cur = cur.as_ref();

    let mut tabs: iced::widget::Row<'a, Message, Theme, Renderer> =
        row![].spacing(6).padding([4, 8]);

    for (idx, session) in sessions.iter().enumerate() {
        let flash_style = flash
            .filter(|(id, _)| *id == session.id)
            .map(|(_, s)| s);
        let tab: Element<'a, Message, Theme, Renderer> =
            if matches!(renaming, Some((i, _)) if *i == idx) {
                let draft = renaming.as_ref().map(|(_, s)| s.as_str()).unwrap_or("");
                row![
                    focus::highlight_themed(
                        text_input::<Message, Theme, Renderer>("Session name", draft)
                            .id(text_input::Id::new(SESSION_RENAME_INPUT))
                            .on_input(Message::SessionRenameEdited)
                            .on_submit(Message::SessionRenameConfirmed)
                            .width(Length::Fixed(120.0)),
                        cur == Some(&TabFocus::RenameInput(idx)),
                    ),
                    focus::highlight_themed(
                        icon_btn("✓", 16, Message::SessionRenameConfirmed, buttons::primary),
                        cur == Some(&TabFocus::RenameConfirm(idx)),
                    ),
                    focus::highlight_themed(
                        icon_btn("✕", 14, Message::SessionRenameCancelled, buttons::secondary),
                        cur == Some(&TabFocus::RenameCancel(idx)),
                    ),
                ]
                .spacing(6)
                .into()
            } else {
                let in_split = split_ids
                    .map(|(top, bot)| session.id == top || session.id == bot)
                    .unwrap_or(false);
                session_tab(idx, session, idx == active, in_split, slot, dragging == Some(idx), flash_style, colors, cur)
            };

        tabs = tabs.push(tab);
    }

    tabs = tabs.push(focus::highlight_themed(
        button(text("+").font(UI_FONT).size(22))
            .on_press(Message::NewSessionRequested)
            .padding([buttons::PADDING[0] - 4, 14])
            .style(buttons::primary),
        cur == Some(&TabFocus::New),
    ));

    // Let the row keep its natural width and scroll horizontally once the
    // session tabs overflow the pane — otherwise they bunch up / get clipped.
    // The scrollbar only materialises when the content is wider than the bar,
    // so the common (few-sessions) case looks exactly as before.
    let bar = scrollable(tabs)
        .width(Length::Fill)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ));

    let surface = colors.surface;
    let accent  = colors.tertiary;
    container(bar)
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(surface)),
            border:     Border { color: accent, width: 1.0, radius: 0.0.into() },
            ..Default::default()
        })
        .into()
}

/// Single-button tab containing the session name, an inline pencil for
/// rename, and an inline × for close — all inside the same glass surface so
/// it reads as one tab rather than three buttons.
fn session_tab<'a>(
    idx:        usize,
    session:    &'a Session,
    is_active:  bool,
    in_split:   bool,
    slot:       Option<SplitSlot>,
    is_dragging: bool,
    flash:      Option<buttons::FlashStyle>,
    colors:     ThemeColors,
    cur:        Option<&TabFocus>,
) -> Element<'a, Message, Theme, Renderer> {
    // Any pane in this session needing the user — a Build terminal stopped on a
    // question, or a chat whose reply landed off-screen? Turn the whole session
    // tab amber so it's noticeable while working in a different session.
    let waiting = session.panes.iter().any(|p| p.needs_attention());

    let fg = if waiting {
        buttons::tab_text_color(buttons::ATTENTION, buttons::ATTENTION, is_active)
    } else {
        buttons::tab_text_color(colors.primary, colors.secondary, is_active)
    };

    let edit_btn = button(text("✎").font(ICON_FONT).size(13))
        .on_press(Message::SessionRenameStarted(idx))
        .padding([2, 6])
        .style(buttons::embedded_icon(fg));

    // 🗁 (U+1F5C1 open folder) re-roots the project: it opens a directory picker
    // to change where this project's shell and new agents start. The emoji
    // folder 📁 U+1F4C1 is absent from Noto Sans Symbols 2, so use the outline
    // open-folder glyph, which the bundled font does carry.
    let change_dir_btn = button(text("\u{1F5C1}").font(ICON_FONT).size(13))
        .on_press(Message::ProjectDirPickOpened(idx))
        .padding([2, 6])
        .style(buttons::embedded_icon(fg));

    // ⮃ toggles the session into the bottom row of the two-up split view.
    // While in the split, the highlight color flips to the accent so the
    // user can see at a glance which two sessions are paired.
    // (U+2B83 — ⇅ U+21C5 is absent from the bundled Noto Sans Symbols 2
    // and rendered as a tofu box.)
    let split_fg = if in_split { colors.tertiary } else { fg };
    let split_btn = button(text("⮃").font(ICON_FONT).size(13))
        .on_press(Message::SessionSplitToggled(session.id))
        .padding([2, 6])
        .style(buttons::embedded_icon(split_fg));

    // 🖈 marks the session as pinned — pinned sessions are saved and restored
    // on the next launch; unpinned ones are ephemeral. Always a light color so
    // it never blends into the tab: unmistakable gold when pinned, off-white
    // when not. (Solid pushpin U+1F588 — the old hollow star's hairline
    // strokes were nearly invisible at this size.)
    let pin_fg = if session.pinned {
        Color::from_rgb(1.0, 0.80, 0.20)
    } else {
        Color::from_rgb(0.93, 0.92, 0.90)
    };
    let pin_btn = button(text("🖈").font(ICON_FONT).size(14))
        .on_press(Message::SessionPinToggled(session.id))
        .padding([2, 6])
        .style(buttons::embedded_icon(pin_fg));

    let close_btn = button(text("✕").font(ICON_FONT).size(13))
        .on_press(Message::SessionCloseRequested(idx))
        .padding([2, 6])
        .style(buttons::embedded_icon(fg));

    let on_press = match slot {
        Some(s) => Message::SplitSlotSessionSelected(s, idx),
        None    => Message::SessionSelected(idx),
    };

    let mut inner = row![].spacing(6).align_y(Alignment::Center);
    // Grab handle at the tab's leading edge — grab it and drag to reorder. It
    // sits *inside* the tab (not beside it) so it's obvious which tab you're
    // grabbing, and its mouse_area captures the press so grabbing it never
    // doubles as a tab-select (see `grip`).
    inner = inner.push(grip(idx, fg));
    // Ctrl+1…9 jumps straight to a session, so label each tab with its digit —
    // otherwise the user has to count tabs to work out which one they'd land on.
    // Only the first nine have a shortcut; later tabs get no badge.
    if idx < 9 {
        inner = inner.push(
            text(format!("{}", idx + 1))
                .font(UI_FONT)
                .size(buttons::TEXT_SIZE - 1)
                .style(move |_: &Theme| iced::widget::text::Style {
                    color: Some(Color { a: 0.55, ..fg }),
                }),
        );
    }
    if waiting {
        // ● badge — a Claude terminal inside is waiting on an answer.
        inner = inner.push(text("●").font(ICON_FONT).size(11));
    }
    inner = inner
        .push(
            text(session.name.as_str())
                .font(UI_FONT)
                .size(buttons::TEXT_SIZE),
        )
        .push(focus::highlight_themed(
            with_tip(edit_btn, "Rename session"),
            cur == Some(&TabFocus::Rename(idx)),
        ))
        .push(focus::highlight_themed(
            with_tip(change_dir_btn, "Change project directory"),
            cur == Some(&TabFocus::ChangeDir(idx)),
        ))
        .push(focus::highlight_themed(
            with_tip(
                split_btn,
                if in_split { "Remove from split view" } else { "Show in split view" },
            ),
            cur == Some(&TabFocus::Split(idx)),
        ))
        .push(focus::highlight_themed(
            with_tip(
                pin_btn,
                if session.pinned {
                    "Unpin (session won't be restored on restart)"
                } else {
                    "Pin — restore this session on next launch"
                },
            ),
            cur == Some(&TabFocus::Pin(idx)),
        ))
        .push(focus::highlight_themed(
            with_tip(close_btn, "Close session"),
            cur == Some(&TabFocus::Close(idx)),
        ));

    let tab = button(inner)
        .on_press(on_press)
        .padding([buttons::PADDING[0], 10]);
    // While this tab is the one being dragged, wear the ghost outline so the
    // user can see the slot it will drop into; the neighbours have already slid
    // aside around it (the reorder is live on each `SessionDragOver`).
    let tab_el: Element<'a, Message, Theme, Renderer> = if is_dragging {
        tab.style(buttons::drag_ghost(colors.tertiary)).into()
    } else if matches!(flash, Some(fs) if fs.intensity > 0.02) {
        tab.style(buttons::flash_tab(flash.unwrap())).into()
    } else if waiting {
        tab.style(buttons::attention_tab(is_active)).into()
    } else {
        tab.style(buttons::tab(
            colors.primary,
            colors.secondary,
            colors.tertiary,
            colors.current,
            is_active,
        ))
        .into()
    };

    // A keyboard move just landed this tab here: wrap it in the fading glow
    // halo so the eye can follow the jump (see `flash_ring`). `None` when this
    // isn't the moved tab, which leaves the tab untouched.
    let tab_el = flash_ring(tab_el, flash);

    // The focus ring's "select this tab" stop outlines the whole tab (its body
    // is one button whose press selects the session).
    let tab_el = focus::highlight_themed(tab_el, cur == Some(&TabFocus::Select(idx)));

    // The whole tab is the drop target: while a drag is in flight, the cursor
    // entering any part of this tab reorders it into this slot. Making the
    // target the entire tab (not a tiny handle) is what makes the reorder
    // visible — the tabs visibly shuffle under the cursor. `on_enter` is a
    // no-op unless a drag is active (the handler guards on `dragging_session`),
    // and carries no `on_press`, so ordinary clicks still fall through to the
    // tab button and select it.
    mouse_area(tab_el)
        .on_enter(Message::SessionDragOver(idx))
        .into()
}

/// Wrap a tab in the fading glow halo of a move-highlight (`None`, or an
/// intensity at/below zero, leaves the tab untouched). Used to mark the tab a
/// keyboard shortcut just moved, so a jump that would otherwise be instant is
/// something the eye can track. A zero-padding container, so the ring overlays
/// the tab edge without nudging the layout. The glow size follows the user's
/// flair-width pref; the ring and halo brightness follow the live intensity.
pub fn flash_ring<'a>(
    tab:   Element<'a, Message, Theme, Renderer>,
    flash: Option<buttons::FlashStyle>,
) -> Element<'a, Message, Theme, Renderer> {
    let Some(style) = flash.filter(|s| s.intensity > 0.0) else {
        return tab;
    };
    let k     = style.intensity.clamp(0.0, 1.0);
    let ring  = Color { a: k, ..style.color };
    let glow  = Color { a: 0.8 * k, ..style.color };
    let blur  = 10.0 + 28.0 * style.width.clamp(0.0, 1.0);
    container(tab)
        .style(move |_theme: &Theme| container::Style {
            border: Border {
                color:  ring,
                width:  2.0 + 2.0 * k,
                radius: buttons::RADIUS.into(),
            },
            // A soft halo that blooms beyond the tab, so the glow is visible
            // even where the ring hugs the tab edge.
            shadow: iced::Shadow {
                color:       glow,
                offset:      iced::Vector::new(0.0, 0.0),
                blur_radius: blur * (0.4 + 0.6 * k),
            },
            ..Default::default()
        })
        .into()
}

/// The ☰ grab handle at a tab's leading edge. Pressing it starts a reorder
/// drag (`SessionDragStart`); because the mouse_area captures the left-press,
/// grabbing it never also selects the tab. The drop target is the whole tab
/// (see `session_tab`), and the global mouse-up finalizes the move
/// (`Message::TabDragReleased`). ☰ (U+2630 trigram for heaven) is in the
/// bundled Noto Sans Symbols 2 — three stacked lines read as "grab to move".
fn grip<'a>(
    idx: usize,
    fg:  Color,
) -> Element<'a, Message, Theme, Renderer> {
    let color = Color { a: 0.55, ..fg };
    let glyph = text("\u{2630}")
        .font(ICON_FONT)
        .size(12)
        .style(move |_: &Theme| iced::widget::text::Style { color: Some(color) });
    let area = mouse_area(container(glyph).padding([0, 2]))
        .interaction(iced::mouse::Interaction::Grab)
        .on_press(Message::SessionDragStart(idx));
    tooltip(area, text("Drag to reorder").font(UI_FONT).size(11), tooltip::Position::Bottom)
        .gap(4)
        .padding(6)
        .style(container::rounded_box)
        .into()
}

/// Wrap an inline tab icon in a hover tooltip — the glyph buttons are tiny,
/// so spell out what each one does.
fn with_tip<'a>(
    btn: iced::widget::Button<'a, Message, Theme, Renderer>,
    tip: &'a str,
) -> Element<'a, Message, Theme, Renderer> {
    tooltip(btn, text(tip).font(UI_FONT).size(11), tooltip::Position::Bottom)
        .gap(4)
        .padding(6)
        .style(container::rounded_box)
        .into()
}

/// Single-glyph glass button using `ICON_FONT` at a custom size.
fn icon_btn<'a, F>(
    glyph: &str,
    size:  u16,
    msg:   Message,
    style: F,
) -> iced::widget::Button<'a, Message, Theme, Renderer>
where
    F: Fn(&Theme, button::Status) -> button::Style + 'a,
{
    button(text(glyph.to_owned()).font(ICON_FONT).size(size))
        .on_press(msg)
        .padding([buttons::PADDING[0] - 2, 10])
        .style(style)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::AiTool;
    use crate::session::SessionKind;
    use std::path::PathBuf;

    fn session(id: usize) -> Session {
        // Pane 0 is Pending (no PTY spawn), so this is cheap.
        Session::new(id, None, SessionKind::Terminal, id as u64, PathBuf::from("/"), AiTool::Claude)
    }

    #[test]
    fn six_stops_per_tab_then_new() {
        let sessions = vec![session(0), session(1)];
        assert_eq!(
            focus_targets(&sessions, &None),
            vec![
                TabFocus::Select(0), TabFocus::Rename(0), TabFocus::ChangeDir(0),
                TabFocus::Split(0), TabFocus::Pin(0), TabFocus::Close(0),
                TabFocus::Select(1), TabFocus::Rename(1), TabFocus::ChangeDir(1),
                TabFocus::Split(1), TabFocus::Pin(1), TabFocus::Close(1),
                TabFocus::New,
            ],
        );
    }

    #[test]
    fn a_renaming_tab_swaps_to_the_inline_editor() {
        let sessions = vec![session(0), session(1)];
        let t = focus_targets(&sessions, &Some((1, "x".into())));
        // Tab 0 keeps its six stops; tab 1 shows the inline editor's three.
        assert_eq!(t[0], TabFocus::Select(0));
        assert_eq!(
            &t[6..9],
            &[TabFocus::RenameInput(1), TabFocus::RenameConfirm(1), TabFocus::RenameCancel(1)],
        );
        assert_eq!(*t.last().unwrap(), TabFocus::New);
        assert!(!t.contains(&TabFocus::Select(1)));
    }
}
