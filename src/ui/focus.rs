//! Keyboard focus ring — the shared primitive behind app-wide keyboard
//! navigation.
//!
//! iced 0.13 only lets `text_input` take keyboard focus, so buttons, toggles,
//! and pick-lists can't be Tab-reached on their own. A surface that wants full
//! keyboard operation keeps its own ordered list of focus targets and a current
//! index; this module supplies the two reusable pieces:
//!
//!   * [`highlight`] — draws a focus outline around whatever control the index
//!     currently points at (a transparent same-size border when unfocused, so
//!     nothing shifts), and
//!   * [`BLUR_ID`] — a deliberately unused `text_input` id. Focusing it makes
//!     iced unfocus every real field, which is how the ring "lands on" a button
//!     (no caret anywhere, so Enter/Space activate the button instead of typing).
//!
//! Each surface still owns its own target list and key handling; this keeps the
//! look and the blur trick identical everywhere, and surfaces adopt it one at a
//! time without disturbing any that haven't.

use iced::widget::{container, text_input};
use iced::{Border, Color, Element, Length, Theme};

use crate::theme::ThemeColors;

/// The surface-agnostic meaning of a key press while a focus ring is up. Each
/// modal's `listen_with` listener maps this to its own messages, so the key
/// handling (Tab moves, Enter/Space activate, Esc closes) is defined once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingKey {
    /// Tab / Shift+Tab — move the ring index.
    Move { shift: bool },
    /// Enter / Space on a focused button — activate it.
    Activate,
    /// Esc — back out of the surface.
    Close,
}

/// Parse a keyboard event into a [`RingKey`], or `None` to ignore it. Enter and
/// Space only count as *activate* when the event wasn't captured by a focused
/// text field, so typing (and a field's own Enter-to-submit) is left untouched.
pub fn ring_key(event: &iced::Event, status: iced::event::Status) -> Option<RingKey> {
    use iced::keyboard::{key::Named, Event::KeyPressed, Key};
    let iced::Event::Keyboard(KeyPressed { key, modifiers, .. }) = event else {
        return None;
    };
    // Space can arrive as the named key or as a " " character depending on the
    // layout; treat both as activate.
    let is_space = matches!(key, Key::Named(Named::Space))
        || matches!(key, Key::Character(s) if s.as_str() == " ");
    match key {
        Key::Named(Named::Escape) => Some(RingKey::Close),
        Key::Named(Named::Tab)    => Some(RingKey::Move { shift: modifiers.shift() }),
        _ if (matches!(key, Key::Named(Named::Enter)) || is_space)
            && status != iced::event::Status::Captured => Some(RingKey::Activate),
        _ => None,
    }
}

/// Id focused to clear the caret from every real field — intentionally matches
/// no rendered widget, so iced's focus operation unfocuses all of them.
pub fn blur_id() -> text_input::Id {
    text_input::Id::new("focus-ring-blur")
}

/// The focus outline's container style: a 2px accent border in `color` when
/// `on`, transparent (same width — no layout shift) when off. The single border
/// definition every focus ring in the app draws, so they all look alike; callers
/// only choose the accent color and the surrounding padding/width.
pub fn outline(color: Color, on: bool) -> container::Style {
    container::Style {
        border: Border {
            color: if on { color } else { Color::TRANSPARENT },
            width: 2.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

/// Wrap `el` in a focus outline (via [`outline`]) that shows only when `on`.
/// The modal rings' convenience wrapper — snug padding, sizes to the control.
pub fn highlight<'a, M: 'a>(
    el:     impl Into<Element<'a, M>>,
    on:     bool,
    colors: ThemeColors,
) -> Element<'a, M> {
    container(el)
        .padding(1)
        .style(move |_: &Theme| outline(colors.primary, on))
        .into()
}

/// Like [`highlight`] but taking the accent from the live theme instead of a
/// passed-in [`ThemeColors`] — for surfaces (the toolbox panels) that render via
/// theme style closures and don't thread colors around. Uses the strong-primary
/// shade the toolbox's Profile ring has always used.
pub fn highlight_themed<'a, M: 'a>(
    el: impl Into<Element<'a, M>>,
    on: bool,
) -> Element<'a, M> {
    container(el)
        .padding(1)
        .style(move |t: &Theme| outline(t.extended_palette().primary.strong.color, on))
        .into()
}

/// Like [`highlight_themed`] but pins the wrapper's width. The plain wrapper is
/// width-`Shrink`, which is fine for a lone `Fill` child but collapses a
/// `FillPortion` child's share in a multi-column row. Pass the child's original
/// width here (and give the child `Length::Fill`) so the portion is preserved on
/// the wrapper instead.
pub fn highlight_themed_w<'a, M: 'a>(
    el:    impl Into<Element<'a, M>>,
    on:    bool,
    width: Length,
) -> Element<'a, M> {
    container(el)
        .padding(1)
        .width(width)
        .style(move |t: &Theme| outline(t.extended_palette().primary.strong.color, on))
        .into()
}
