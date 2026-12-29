use iced::{Alignment, Background, Border, Element, Length, Theme};
use iced::widget::{button, column, container, row, scrollable, text, text_input};

use crate::app::Message;
use crate::file_browser::FileBrowserState;
use crate::theme::ThemeColors;
use crate::ui::buttons;
use crate::ui::focus;

fn dev_dir_input_id() -> text_input::Id { text_input::Id::new("prefs-dev-dir") }

/// One stop on the Preferences dialog's keyboard focus ring, in visual (Tab)
/// order: the dev-dir field, the directory picker (`..` parent then each dir),
/// then Save / Close. Picker rows are keyed by index into the filtered listing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PrefsFocus {
    DevDir,
    Parent,
    DirEntry(usize),
    Save,
    Close,
}

impl PrefsFocus {
    pub fn text_input_id(self) -> Option<text_input::Id> {
        matches!(self, PrefsFocus::DevDir).then(dev_dir_input_id)
    }

    pub fn activate(self, browser: &FileBrowserState) -> Option<Message> {
        match self {
            PrefsFocus::DevDir      => None,
            PrefsFocus::Parent      => browser.current_dir.parent()
                .map(|p| Message::PrefsDevDirBrowsed(p.to_path_buf())),
            PrefsFocus::DirEntry(i) => browser.entries.iter().filter(|e| e.is_dir).nth(i)
                .map(|e| Message::PrefsDevDirBrowsed(e.path.clone())),
            PrefsFocus::Save        => Some(Message::PrefsSaved),
            PrefsFocus::Close       => Some(Message::PrefsCancelled),
        }
    }
}

/// The dialog's focus ring in visual (Tab) order — must mirror [`view`].
pub fn focus_targets(browser: &FileBrowserState) -> Vec<PrefsFocus> {
    let mut v = vec![PrefsFocus::DevDir];
    if browser.current_dir.parent().is_some() {
        v.push(PrefsFocus::Parent);
    }
    for i in 0..browser.entries.iter().filter(|e| e.is_dir).count() {
        v.push(PrefsFocus::DirEntry(i));
    }
    v.push(PrefsFocus::Save);
    v.push(PrefsFocus::Close);
    v
}

/// Full-screen overlay: edit user preferences. Theme/font settings live in
/// the Profile plugin tab; this dialog now only configures the dev dir.
pub fn view<'a>(
    dev_dir_input: &'a str,
    dir_browser:   &'a FileBrowserState,
    colors:        ThemeColors,
    focus:         usize,
) -> Element<'a, Message> {
    let targets = focus_targets(dir_browser);
    let cur = targets.get(focus.min(targets.len().saturating_sub(1))).copied();
    let ring = |t: PrefsFocus| cur == Some(t);

    let dev_dir_section = column![
        text("Default dev directory").size(15),
        focus::highlight(
            text_input("/home/user/projects", dev_dir_input)
                .id(dev_dir_input_id())
                .on_input(Message::PrefsDevDirEdited)
                .on_submit(Message::PrefsSaved)
                .width(Length::Fill),
            ring(PrefsFocus::DevDir),
            colors,
        ),
        text("New sessions will open the directory picker here.")
            .size(11),
        column![
            text(dir_browser.current_dir.display().to_string()).size(11),
            scrollable(dir_listing(dir_browser, cur, colors))
                .height(Length::Fixed(180.0)),
        ]
        .spacing(3),
    ]
    .spacing(6);

    let surface = colors.surface;
    let border  = colors.tertiary;
    let bg      = colors.background;

    let card = container(
        column![
            text("Preferences").size(22),
            dev_dir_section,
            row![
                focus::highlight(
                    button(text("Save").size(buttons::TEXT_SIZE))
                        .on_press(Message::PrefsSaved)
                        .padding(buttons::PADDING)
                        .style(buttons::primary),
                    ring(PrefsFocus::Save),
                    colors,
                ),
                focus::highlight(
                    button(text("Close").size(buttons::TEXT_SIZE))
                        .on_press(Message::PrefsCancelled)
                        .padding(buttons::PADDING)
                        .style(buttons::secondary),
                    ring(PrefsFocus::Close),
                    colors,
                ),
            ]
            .spacing(8),
        ]
        .spacing(18)
        .align_x(Alignment::Start)
        .padding(28),
    )
    .width(Length::Fixed(560.0))
    .style(move |_theme: &Theme| container::Style {
        background: Some(Background::Color(surface)),
        border:     Border { color: border, width: 1.0, radius: 6.0.into() },
        ..Default::default()
    });

    container(card)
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

fn dir_listing<'a>(
    state:  &'a FileBrowserState,
    cur:    Option<PrefsFocus>,
    colors: ThemeColors,
) -> iced::widget::Column<'a, Message> {
    let ring = |t: PrefsFocus| cur == Some(t);
    let mut list = column![].spacing(1);

    if let Some(parent) = state.current_dir.parent() {
        let parent_path = parent.to_path_buf();
        list = list.push(focus::highlight(
            button(text("..").size(buttons::TEXT_SIZE))
                .on_press(Message::PrefsDevDirBrowsed(parent_path))
                .padding(buttons::PADDING)
                .style(buttons::primary)
                .width(Length::Fill),
            ring(PrefsFocus::Parent),
            colors,
        ));
    }

    for (i, entry) in state.entries.iter().filter(|e| e.is_dir).enumerate() {
        let label = format!("> {}", entry.name);
        list = list.push(focus::highlight(
            button(text(label).size(buttons::TEXT_SIZE))
                .on_press(Message::PrefsDevDirBrowsed(entry.path.clone()))
                .padding(buttons::PADDING)
                .style(buttons::primary)
                .width(Length::Fill),
            ring(PrefsFocus::DirEntry(i)),
            colors,
        ));
    }

    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn devdir_first_then_picker_then_save_close() {
        let mut b = FileBrowserState::new();
        b.navigate(PathBuf::from("/"));
        let t = focus_targets(&b);
        assert_eq!(t[0], PrefsFocus::DevDir);
        // Save then Close always close out the ring.
        assert_eq!(&t[t.len() - 2..], &[PrefsFocus::Save, PrefsFocus::Close]);
    }
}
