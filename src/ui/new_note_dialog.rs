//! "New Note" type chooser — a small modal with two options: a plain text
//! (markdown) note, or a Spec built from the template dialog.
//!
//! It replaced an inline "+ New ▾" dropdown that shifted the notes list as it
//! opened. A centered modal keeps the list still and gives each type room for a
//! one-line description and a keyboard hint (T / S), matched by
//! [`crate::app::new_note_key_listener`].

use iced::{Alignment, Background, Border, Color, Element, Length, Theme};
use iced::widget::{button, center, column, container, mouse_area, opaque, row, text, Space};

use crate::app::Message;
use crate::fonts::UI_FONT;
use crate::theme::ThemeColors;
use crate::ui::buttons;

/// Full-window overlay: dimmed backdrop with the centered chooser card.
/// `focus` is the keyboard ring index (0 Text note · 1 Spec · 2 Cancel).
pub fn overlay<'a>(focus: usize, colors: ThemeColors) -> Element<'a, Message> {
    let card_body = column![
        text("New note").font(UI_FONT).size(16),
        text("What kind of note?").font(UI_FONT).size(12),
        option(
            "Text note",
            "T",
            "A plain markdown note.",
            Message::NotesNew,
            focus == 0,
            colors,
        ),
        option(
            "Spec",
            "S",
            "A structured spec from a section template, optionally AI-drafted.",
            Message::SpecDialogOpened,
            focus == 1,
            colors,
        ),
        row![
            Space::with_width(Length::Fill),
            crate::ui::focus::highlight(
                button(text("Cancel").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::NotesNewChooserClosed)
                    .padding(buttons::PADDING)
                    .style(buttons::secondary),
                focus == 2,
                colors,
            ),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(12);

    let card = container(card_body)
        .padding(20)
        .width(Length::Fixed(380.0))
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
        .on_press(Message::NotesNewChooserClosed),
    )
}

/// One big option button: title + keyboard hint on top, description beneath.
fn option<'a>(
    title:   &'a str,
    hotkey:  &'a str,
    desc:    &'a str,
    msg:     Message,
    focused: bool,
    colors:  ThemeColors,
) -> Element<'a, Message> {
    let body = column![
        row![
            text(title).font(UI_FONT).size(14),
            Space::with_width(Length::Fill),
            text(format!("({hotkey})"))
                .font(UI_FONT)
                .size(12)
                .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
        ]
        .align_y(Alignment::Center),
        text(desc)
            .font(UI_FONT)
            .size(11)
            .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
    ]
    .spacing(3);

    crate::ui::focus::highlight(
        button(body)
            .on_press(msg)
            .padding(buttons::PADDING)
            .style(buttons::secondary)
            .width(Length::Fill),
        focused,
        colors,
    )
}
