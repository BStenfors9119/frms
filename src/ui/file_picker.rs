//! Full-screen file picker for choosing a local file.
//!
//! Mirrors the directory chooser in `new_session_dialog`, but lists files as
//! well as directories: clicking a directory navigates into it, clicking a
//! file selects it. Kept dependency-free — the app ships no native file-dialog
//! tool, so it reuses the bundled file browser.
//!
//! Shared by every "browse for a file" control in frms (copying to a receiver,
//! choosing the Cloud SQL service-account key); the caller's
//! [`crate::app::PickerPurpose`] supplies the wording and decides where the
//! chosen path is delivered.

use iced::{Alignment, Background, Border, Element, Length, Theme};
use iced::widget::{button, column, container, row, scrollable, text, Space};

use crate::app::Message;
use crate::file_browser::FileBrowserState;
use crate::fonts::UI_FONT;
use crate::theme::ThemeColors;
use crate::ui::buttons;

pub fn view<'a>(
    browser:    &'a FileBrowserState,
    title:      String,
    hint:       &'a str,
    choose_dir: bool,
    colors:     ThemeColors,
) -> Element<'a, Message> {
    let header = row![
        text(title).size(18),
        Space::with_width(Length::Fill),
        button(text("Cancel").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::FilePickerCancel)
            .padding(buttons::PADDING)
            .style(buttons::secondary),
    ]
    .align_y(Alignment::Center)
    .spacing(12);

    let mut body = column![
        header,
        text(browser.current_dir.display().to_string()).size(11),
    ]
    .spacing(12)
    .padding(28);

    // Folder mode: a prominent "use the folder I'm in" action, since there are
    // no file rows to click to confirm the choice.
    if choose_dir {
        body = body.push(
            button(
                text(format!("Use this folder: {}", browser.current_dir.display()))
                    .font(UI_FONT)
                    .size(buttons::TEXT_SIZE),
            )
            .on_press(Message::FilePickerChoose(browser.current_dir.clone()))
            .padding(buttons::PADDING)
            .style(buttons::primary)
            .width(Length::Fill),
        );
    }

    body = body
        .push(
            container(scrollable(listing(browser, choose_dir)).height(Length::Fixed(360.0)))
                .style(container::bordered_box)
                .padding(6),
        )
        .push(text(hint).size(11));

    let surface = colors.surface;
    let border  = colors.tertiary;
    let bg      = colors.background;

    let dialog = container(body)
        .width(Length::Fixed(620.0))
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(surface)),
            border:     Border { color: border, width: 1.0, radius: 6.0.into() },
            ..Default::default()
        });

    container(dialog)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(bg)),
            ..Default::default()
        })
        .into()
}

fn listing(state: &FileBrowserState, choose_dir: bool) -> iced::widget::Column<'_, Message> {
    let mut list = column![].spacing(1);

    if let Some(parent) = state.current_dir.parent() {
        let parent_path = parent.to_path_buf();
        list = list.push(
            button(text("..").size(buttons::TEXT_SIZE))
                .on_press(Message::FilePickerBrowse(parent_path))
                .padding(buttons::PADDING)
                .style(buttons::primary)
                .width(Length::Fill),
        );
    }

    // Directories are always navigable.
    for entry in state.entries.iter().filter(|e| e.is_dir) {
        list = list.push(
            button(text(format!("> {}", entry.name)).size(buttons::TEXT_SIZE))
                .on_press(Message::FilePickerBrowse(entry.path.clone()))
                .padding(buttons::PADDING)
                .style(buttons::primary)
                .width(Length::Fill),
        );
    }
    // In folder mode there's nothing to pick from the file rows, so omit them;
    // otherwise files are the selectable targets.
    if !choose_dir {
        for entry in state.entries.iter().filter(|e| !e.is_dir) {
            list = list.push(
                button(text(format!("  {}", entry.name)).size(buttons::TEXT_SIZE))
                    .on_press(Message::FilePickerChoose(entry.path.clone()))
                    .padding(buttons::PADDING)
                    .style(buttons::secondary)
                    .width(Length::Fill),
            );
        }
    }

    list
}
