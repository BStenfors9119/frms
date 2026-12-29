use iced::{Alignment, Background, Border, Element, Length, Theme};
use iced::widget::{button, column, container, row, scrollable, text, text_input, Column, Space};

use crate::app::Message;
use crate::file_browser::{DirEdit, FileBrowserState};
use crate::session::SessionKind;
use crate::theme::ThemeColors;
use crate::ui::buttons;
use crate::ui::focus;

fn name_input_id() -> text_input::Id { text_input::Id::new("new-session-name") }
fn dir_input_id() -> text_input::Id { text_input::Id::new("new-session-dir") }
fn create_input_id() -> text_input::Id { text_input::Id::new("new-session-create-folder") }

/// One stop on the new-project dialog's keyboard focus ring, in visual (Tab)
/// order. The directory picker's rows are keyed by their index into the filtered
/// (directories-only) listing. A `..` parent row precedes them when there is one;
/// an in-progress "new folder" edit swaps in its input + confirm/cancel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NsFocus {
    Prefs,
    Name,
    Dir,
    NewFolder,
    CreateInput,
    CreateConfirm,
    CreateCancel,
    Parent,
    DirEntry(usize),
    Cancel,
    Create,
}

impl NsFocus {
    /// The text-input id to focus when the ring lands here, or `None` for a
    /// button (reached by blurring every field — see [`crate::ui::focus`]).
    pub fn text_input_id(self) -> Option<text_input::Id> {
        match self {
            NsFocus::Name        => Some(name_input_id()),
            NsFocus::Dir         => Some(dir_input_id()),
            NsFocus::CreateInput => Some(create_input_id()),
            _ => None,
        }
    }

    /// The message this stop activates — the same one its control uses. Text
    /// fields return `None`. Directory rows resolve their index against `browser`.
    pub fn activate(self, browser: &FileBrowserState) -> Option<Message> {
        match self {
            NsFocus::Name | NsFocus::Dir | NsFocus::CreateInput => None,
            NsFocus::Prefs         => Some(Message::PrefsOpened),
            NsFocus::NewFolder     => Some(Message::DirEditStart(DirEdit::Create {
                draft: String::new(),
            })),
            NsFocus::CreateConfirm => Some(Message::DirEditConfirm),
            NsFocus::CreateCancel  => Some(Message::DirEditCancel),
            NsFocus::Parent        => browser.current_dir.parent()
                .map(|p| Message::NewSessionDirBrowsed(p.to_path_buf())),
            NsFocus::DirEntry(i)   => browser.entries.iter().filter(|e| e.is_dir).nth(i)
                .map(|e| Message::NewSessionDirBrowsed(e.path.clone())),
            NsFocus::Cancel        => Some(Message::NewSessionCancelled),
            NsFocus::Create        => Some(Message::NewSessionCreated(SessionKind::Terminal)),
        }
    }
}

/// The dialog's focus ring in visual (Tab) order. Must mirror exactly what
/// [`view`] renders — including the conditional `..` parent and inline new-folder
/// editor — or the highlight and the index disagree. `can_cancel` gates the
/// Cancel stop, matching the footer.
pub fn focus_targets(browser: &FileBrowserState, can_cancel: bool) -> Vec<NsFocus> {
    let mut v = vec![NsFocus::Prefs, NsFocus::Name, NsFocus::Dir, NsFocus::NewFolder];
    if matches!(browser.edit, Some(DirEdit::Create { .. })) {
        v.push(NsFocus::CreateInput);
        v.push(NsFocus::CreateConfirm);
        v.push(NsFocus::CreateCancel);
    }
    if browser.current_dir.parent().is_some() {
        v.push(NsFocus::Parent);
    }
    for i in 0..browser.entries.iter().filter(|e| e.is_dir).count() {
        v.push(NsFocus::DirEntry(i));
    }
    if can_cancel {
        v.push(NsFocus::Cancel);
    }
    v.push(NsFocus::Create);
    v
}

/// Full-screen overlay: choose a session type and working directory.
///
/// `can_cancel` is false on first launch when no sessions exist yet — the user
/// must pick something rather than dismiss the dialog into an empty IDE.
pub fn view<'a>(
    name_input:  &'a str,
    dir_input:   &'a str,
    dir_browser: &'a FileBrowserState,
    can_cancel:  bool,
    colors:      ThemeColors,
    focus:       usize,
) -> Element<'a, Message> {
    let targets = focus_targets(dir_browser, can_cancel);
    let cur = targets.get(focus.min(targets.len().saturating_sub(1))).copied();
    let ring = |t: NsFocus| cur == Some(t);

    let mut body: Column<'a, Message> = column![
        row![
            text("New Project").size(22),
            focus::highlight(
                button(text("Preferences").size(buttons::TEXT_SIZE))
                    .on_press(Message::PrefsOpened)
                    .padding(buttons::PADDING)
                    .style(buttons::secondary),
                ring(NsFocus::Prefs),
                colors,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center),

        column![
            text("Project name:").size(13),
            focus::highlight(
                text_input("My project", name_input)
                    .id(name_input_id())
                    .on_input(Message::NewSessionNameEdited)
                    .width(Length::Fill),
                ring(NsFocus::Name),
                colors,
            ),
            text("Shown in the project tab; leave blank for a default.")
                .size(11),
        ]
        .spacing(4),

        column![
            text("Working directory:").size(13),
            focus::highlight(
                text_input("/home/user/project", dir_input)
                    .id(dir_input_id())
                    .on_input(Message::NewSessionDirEdited)
                    .on_submit(Message::NewSessionCreated(SessionKind::Terminal))
                    .width(Length::Fill),
                ring(NsFocus::Dir),
                colors,
            ),
            text("Claude and the shell terminal will start in this directory.")
                .size(11),
        ]
        .spacing(4),

        {
            let mut picker = column![
                row![
                    text(dir_browser.current_dir.display().to_string()).size(11),
                    Space::with_width(Length::Fill),
                    focus::highlight(
                        button(text("+ New Folder").size(buttons::TEXT_SIZE))
                            .on_press(Message::DirEditStart(DirEdit::Create {
                                draft: String::new(),
                            }))
                            .padding(buttons::PADDING)
                            .style(buttons::secondary),
                        ring(NsFocus::NewFolder),
                        colors,
                    ),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(3);

            if let Some(error) = &dir_browser.error {
                picker = picker.push(
                    text(error.clone()).size(11).style(|theme: &Theme| {
                        iced::widget::text::Style {
                            color: Some(theme.palette().danger),
                        }
                    }),
                );
            }

            picker.push(
                scrollable(dir_listing(dir_browser, cur, colors)).height(Length::Fixed(180.0)),
            )
        },
    ]
    .spacing(16)
    .align_x(Alignment::Start)
    .padding(28);

    let mut footer = row![]
        .spacing(12)
        .width(Length::Fill)
        .align_y(Alignment::Center);

    if can_cancel {
        footer = footer.push(focus::highlight(
            button(text("Cancel").size(buttons::TEXT_SIZE))
                .on_press(Message::NewSessionCancelled)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            ring(NsFocus::Cancel),
            colors,
        ));
    }

    footer = footer.push(iced::widget::horizontal_space());
    footer = footer.push(focus::highlight(
        button(text("Create Project").size(buttons::TEXT_SIZE))
            .on_press(Message::NewSessionCreated(SessionKind::Terminal))
            .padding(buttons::PADDING)
            .style(buttons::primary),
        ring(NsFocus::Create),
        colors,
    ));

    body = body.push(footer);

    let surface = colors.surface;
    let border  = colors.tertiary;
    let bg      = colors.background;

    let dialog = container(body)
        .width(Length::Fixed(560.0))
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

fn dir_listing<'a>(
    state:  &'a FileBrowserState,
    cur:    Option<NsFocus>,
    colors: ThemeColors,
) -> iced::widget::Column<'a, Message> {
    let ring = |t: NsFocus| cur == Some(t);
    let mut list = column![].spacing(1);

    // Inline "new folder" input at the top of the listing.
    if let Some(DirEdit::Create { draft }) = &state.edit {
        let input = focus::highlight(
            text_input("New folder name", draft)
                .id(create_input_id())
                .on_input(Message::DirEditDraftChanged)
                .on_submit(Message::DirEditConfirm)
                .size(buttons::TEXT_SIZE)
                .width(Length::Fill),
            ring(NsFocus::CreateInput),
            colors,
        );

        let confirm = focus::highlight(
            button(text("✓").size(buttons::TEXT_SIZE))
                .on_press(Message::DirEditConfirm)
                .padding(buttons::PADDING)
                .style(buttons::success),
            ring(NsFocus::CreateConfirm),
            colors,
        );
        let cancel = focus::highlight(
            button(text("✕").size(buttons::TEXT_SIZE))
                .on_press(Message::DirEditCancel)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            ring(NsFocus::CreateCancel),
            colors,
        );

        list = list.push(
            row![input, confirm, cancel]
                .spacing(4)
                .align_y(Alignment::Center),
        );
    }

    if let Some(parent) = state.current_dir.parent() {
        let parent_path = parent.to_path_buf();
        list = list.push(focus::highlight(
            button(text("..").size(buttons::TEXT_SIZE))
                .on_press(Message::NewSessionDirBrowsed(parent_path))
                .padding(buttons::PADDING)
                .style(buttons::primary)
                .width(Length::Fill),
            ring(NsFocus::Parent),
            colors,
        ));
    }

    for (i, entry) in state.entries.iter().filter(|e| e.is_dir).enumerate() {
        let label = format!("> {}", entry.name);
        list = list.push(focus::highlight(
            button(text(label).size(buttons::TEXT_SIZE))
                .on_press(Message::NewSessionDirBrowsed(entry.path.clone()))
                .padding(buttons::PADDING)
                .style(buttons::primary)
                .width(Length::Fill),
            ring(NsFocus::DirEntry(i)),
            colors,
        ));
    }

    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn browser() -> FileBrowserState {
        // /tmp has a parent and (usually) directories; the exact listing doesn't
        // matter — the test only pins the fixed head/tail of the ring.
        let mut b = FileBrowserState::new();
        b.navigate(PathBuf::from("/"));
        b
    }

    #[test]
    fn head_is_prefs_name_dir_newfolder_tail_is_create() {
        let b = browser();
        let t = focus_targets(&b, true);
        assert_eq!(
            &t[..4],
            &[NsFocus::Prefs, NsFocus::Name, NsFocus::Dir, NsFocus::NewFolder],
        );
        assert_eq!(*t.last().unwrap(), NsFocus::Create);
        // Cancel precedes Create when cancellable; absent otherwise.
        assert!(t.contains(&NsFocus::Cancel));
        assert!(!focus_targets(&b, false).contains(&NsFocus::Cancel));
    }

    #[test]
    fn create_edit_inserts_its_three_stops() {
        let mut b = browser();
        b.edit = Some(DirEdit::Create { draft: String::new() });
        let t = focus_targets(&b, true);
        assert_eq!(
            &t[4..7],
            &[NsFocus::CreateInput, NsFocus::CreateConfirm, NsFocus::CreateCancel],
        );
    }
}
