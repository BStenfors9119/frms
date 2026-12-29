use iced::font::Weight;
use iced::{Alignment, Element, Font, Length};
use iced::widget::{button, column, row, scrollable, text, text_input, Space};

use crate::app::Message;
use crate::fonts::{ICON_FONT, RESET_FONT, UI_FONT};
use crate::file_browser::{DirEdit, Entry, FileBrowserState};
use crate::ui::buttons;
use crate::ui::focus;

/// The shared id of the inline folder-name input (create and rename reuse the
/// same `edit_row`, and only one edit is ever open at a time). The focus ring
/// focuses it by this id when it lands on a `*Input` stop.
const FB_EDIT_INPUT: &str = "fb-edit-input";

/// One stop on the file-browser pane's keyboard focus ring, in visual (Tab)
/// order — the header actions, then the directory listing top-to-bottom. Entry
/// rows are keyed by their index into [`FileBrowserState::entries`]. The inline
/// create/rename text field isn't a *button* stop (iced focuses it by id), so
/// the `*Input` variants return that id from [`FbFocus::text_input_id`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FbFocus {
    Refresh,
    NewFolder,
    SetRoot,
    Collapse,
    CopyDirPath,
    // Inline "new folder" editor at the top of the listing (edit == Create).
    CreateInput,
    CreateConfirm,
    CreateCancel,
    // The ".." parent row, when the current directory has a parent.
    Parent,
    // A listing entry (index into `entries`): its main open/browse button first,
    // then its row-action buttons.
    Entry(usize),
    EntryCopyPath(usize),
    EntryRename(usize),      // directories only
    EntryDelete(usize),      // directories only
    EntryToReceiver(usize),  // files only
    // Inline rename editor replacing entry `usize`'s row (edit == Rename).
    RenameInput(usize),
    RenameConfirm(usize),
    RenameCancel(usize),
    // Inline delete confirmation replacing entry `usize`'s row (edit == ConfirmDelete).
    DeleteConfirm(usize),
    DeleteCancel(usize),
}

impl FbFocus {
    /// The text-input id to focus when the ring lands here, or `None` for a
    /// button (reached by blurring every field — see [`crate::ui::focus`]).
    pub fn text_input_id(&self) -> Option<text_input::Id> {
        matches!(self, FbFocus::CreateInput | FbFocus::RenameInput(_))
            .then(|| text_input::Id::new(FB_EDIT_INPUT))
    }

    /// The message this stop activates on Enter/Space — the same one its button
    /// or row uses, so keyboard and mouse paths are identical. Text fields return
    /// `None` (they handle their own keys); entry stops resolve their index
    /// against `state` so a stale index can't activate the wrong row.
    pub fn activate(&self, state: &FileBrowserState) -> Option<Message> {
        let entry = |i: usize| state.entries.get(i);
        match self {
            FbFocus::Refresh     => Some(Message::FileBrowserRefresh),
            FbFocus::NewFolder   => Some(Message::DirEditStart(DirEdit::Create {
                draft: String::new(),
            })),
            FbFocus::SetRoot     => Some(Message::ProjectRootSetHere),
            FbFocus::Collapse    => Some(Message::FileBrowserToggleCollapsed),
            FbFocus::CopyDirPath => Some(Message::CopyPath(
                state.current_dir.display().to_string(),
            )),
            FbFocus::CreateConfirm | FbFocus::RenameConfirm(_) | FbFocus::DeleteConfirm(_) => {
                Some(Message::DirEditConfirm)
            }
            FbFocus::CreateCancel | FbFocus::RenameCancel(_) | FbFocus::DeleteCancel(_) => {
                Some(Message::DirEditCancel)
            }
            FbFocus::Parent => state.current_dir.parent()
                .map(|p| Message::BrowseDir(p.to_path_buf())),
            FbFocus::Entry(i) => entry(*i).map(|e| {
                if e.is_dir { Message::BrowseDir(e.path.clone()) }
                else        { Message::OpenFile(e.path.clone()) }
            }),
            FbFocus::EntryCopyPath(i) => entry(*i)
                .map(|e| Message::CopyPath(e.path.display().to_string())),
            FbFocus::EntryRename(i) => entry(*i).map(|e| Message::DirEditStart(DirEdit::Rename {
                path:  e.path.clone(),
                draft: e.name.clone(),
            })),
            FbFocus::EntryDelete(i) => entry(*i).map(|e| Message::DirEditStart(
                DirEdit::ConfirmDelete { path: e.path.clone() },
            )),
            FbFocus::EntryToReceiver(i) => entry(*i)
                .map(|e| Message::ReceiverCopyFile(e.path.clone())),
            // Text fields handle their own keys (Enter submits via on_submit).
            FbFocus::CreateInput | FbFocus::RenameInput(_) => None,
        }
    }
}

/// The file-browser pane's focus ring in visual (Tab) order: the header actions,
/// then the listing top-to-bottom (the inline "new folder" editor, the `..`
/// parent, then each entry's main button followed by its row actions). Must
/// mirror exactly what [`view`] renders — including the inline create/rename/
/// delete states that swap a row — or the highlight and the index disagree.
pub fn focus_targets(state: &FileBrowserState) -> Vec<FbFocus> {
    let mut v = vec![
        FbFocus::Refresh,
        FbFocus::NewFolder,
        FbFocus::SetRoot,
        FbFocus::Collapse,
        FbFocus::CopyDirPath,
    ];

    if matches!(state.edit, Some(DirEdit::Create { .. })) {
        v.push(FbFocus::CreateInput);
        v.push(FbFocus::CreateConfirm);
        v.push(FbFocus::CreateCancel);
    }

    if state.current_dir.parent().is_some() {
        v.push(FbFocus::Parent);
    }

    for (i, entry) in state.entries.iter().enumerate() {
        match &state.edit {
            Some(DirEdit::Rename { path, .. }) if *path == entry.path => {
                v.push(FbFocus::RenameInput(i));
                v.push(FbFocus::RenameConfirm(i));
                v.push(FbFocus::RenameCancel(i));
                continue;
            }
            Some(DirEdit::ConfirmDelete { path }) if *path == entry.path => {
                v.push(FbFocus::DeleteConfirm(i));
                v.push(FbFocus::DeleteCancel(i));
                continue;
            }
            _ => {}
        }
        v.push(FbFocus::Entry(i));
        v.push(FbFocus::EntryCopyPath(i));
        if entry.is_dir {
            v.push(FbFocus::EntryRename(i));
            v.push(FbFocus::EntryDelete(i));
        } else {
            v.push(FbFocus::EntryToReceiver(i));
        }
    }

    v
}

pub fn view(
    state:       &FileBrowserState,
    accent_tint: iced::Color,
    focus:       Option<usize>,
) -> Element<'_, Message> {
    // Resolve the ring index to the stop it points at, so each control can light
    // exactly the one it owns.
    let targets = focus_targets(state);
    let cur: Option<FbFocus> = focus.and_then(|i| targets.get(i).cloned());
    let cur = cur.as_ref();

    let full_path = state.current_dir.display().to_string();

    // Big, bold name of the current directory (just its final component;
    // falls back to the full path for the filesystem root).
    let dir_name = state
        .current_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| full_path.clone());

    let bold_ui_font = Font { weight: Weight::Bold, ..UI_FONT };
    let dir_heading = text(dir_name).font(bold_ui_font).size(18);

    // ↻ re-reads the current directory. The glyph lives in RESET_FONT —
    // ICON_FONT (Noto Sans Symbols 2) has no Arrows block, so it would tofu.
    let refresh_btn = focus::highlight_themed(
        crate::ui::with_tip(
            button(text("\u{21BB}").font(RESET_FONT).size(13))
                .on_press(Message::FileBrowserRefresh)
                .padding([2, 6])
                .style(buttons::secondary),
            "Refresh directory listing",
        ),
        cur == Some(&FbFocus::Refresh),
    );

    // + starts an inline "new folder" edit in the current directory.
    let new_folder_btn = focus::highlight_themed(
        button(text("+").font(UI_FONT).size(13))
            .on_press(Message::DirEditStart(DirEdit::Create { draft: String::new() }))
            .padding([2, 6])
            .style(buttons::secondary),
        cur == Some(&FbFocus::NewFolder),
    );

    // ⌖ makes the folder the browser is showing this project's root — where its
    // shell and new agents start. U+2316 (position indicator); the plain house
    // ⌂ U+2302 is absent from Noto Sans Symbols 2, so this reads as "root here".
    let set_root_btn = focus::highlight_themed(
        crate::ui::with_tip(
            button(text("\u{2316}").font(ICON_FONT).size(13))
                .on_press(Message::ProjectRootSetHere)
                .padding([2, 6])
                .style(buttons::secondary),
            "Make this folder the project root (where the shell and new agents start)",
        ),
        cur == Some(&FbFocus::SetRoot),
    );

    // ◀ collapses the file-browser pane, reclaiming its width for the editor.
    let collapse_btn = focus::highlight_themed(
        crate::ui::with_tip(
            button(text("◀").font(ICON_FONT).size(13))
                .on_press(Message::FileBrowserToggleCollapsed)
                .padding([2, 6])
                .style(buttons::secondary),
            "Hide the file explorer (Ctrl+Shift+E)",
        ),
        cur == Some(&FbFocus::Collapse),
    );

    let heading_row = row![
        dir_heading,
        Space::with_width(Length::Fill),
        refresh_btn,
        new_folder_btn,
        set_root_btn,
        collapse_btn,
    ]
    .align_y(Alignment::Center)
    .spacing(6);

    // The full path, clickable to copy it to the clipboard. Rendered as a
    // transparent button so it picks up the theme's text color and shows a
    // faint hover wash to hint that it's interactive.
    let dir_label = focus::highlight_themed(
        button(text(full_path.clone()).font(UI_FONT).size(11))
            .on_press(Message::CopyPath(full_path))
            .padding(0)
            .style(|theme: &iced::Theme, status| {
                let fg = theme.palette().text;
                let overlay = match status {
                    iced::widget::button::Status::Hovered => 0.12,
                    iced::widget::button::Status::Pressed => 0.20,
                    _ => 0.0,
                };
                iced::widget::button::Style {
                    background: (overlay > 0.0)
                        .then(|| iced::Background::Color(iced::Color { a: overlay, ..fg })),
                    text_color: iced::Color { a: 0.7, ..fg },
                    border: iced::Border::default(),
                    shadow: iced::Shadow::default(),
                }
            })
            .width(Length::Fill),
        cur == Some(&FbFocus::CopyDirPath),
    );

    // Right padding keeps the row-action buttons clear of the scrollbar,
    // which iced overlays on top of the scrollable's content.
    let mut list = column![].spacing(4).padding(iced::Padding {
        top: 0.0, right: 14.0, bottom: 0.0, left: 0.0,
    });

    // Inline "new folder" input at the top of the listing.
    if let Some(DirEdit::Create { draft }) = &state.edit {
        list = list.push(edit_row(
            "New folder name", draft, cur,
            FbFocus::CreateInput, FbFocus::CreateConfirm, FbFocus::CreateCancel,
        ));
    }

    if let Some(parent) = state.current_dir.parent() {
        let parent_path = parent.to_path_buf();
        list = list.push(focus::highlight_themed(
            button(text("..").size(buttons::TEXT_SIZE))
                .on_press(Message::BrowseDir(parent_path))
                .padding(buttons::PADDING)
                .style(buttons::primary)
                .width(Length::Fill),
            cur == Some(&FbFocus::Parent),
        ));
    }

    for (i, entry) in state.entries.iter().enumerate() {
        // A directory mid-rename or pending delete swaps its row for the
        // matching inline editor.
        match &state.edit {
            Some(DirEdit::Rename { path, draft }) if *path == entry.path => {
                list = list.push(edit_row(
                    "Folder name", draft, cur,
                    FbFocus::RenameInput(i), FbFocus::RenameConfirm(i), FbFocus::RenameCancel(i),
                ));
                continue;
            }
            Some(DirEdit::ConfirmDelete { path }) if *path == entry.path => {
                list = list.push(confirm_delete_row(&entry.name, cur, i));
                continue;
            }
            _ => {}
        }

        list = list.push(entry_row(entry, i, accent_tint, cur));
    }

    let mut body = column![heading_row, dir_label].spacing(4);
    if let Some(error) = &state.error {
        body = body.push(
            text(error.clone())
                .font(UI_FONT)
                .size(11)
                .style(|theme: &iced::Theme| iced::widget::text::Style {
                    color: Some(theme.palette().danger),
                }),
        );
    }

    body.push(scrollable(list).height(Length::Fill))
        .padding(8)
        .height(Length::Fill)
        .into()
}

/// One listing row. Directories get inline ✎ rename and ✕ delete buttons
/// after the navigation button; files are just the open button.
fn entry_row<'a>(
    entry:       &Entry,
    i:           usize,
    accent_tint: iced::Color,
    cur:         Option<&FbFocus>,
) -> Element<'a, Message> {
    // Submodules get a double-chevron so they read as a nested project even at
    // a glance; other folders keep the plain "> " chevron. (Stick to Latin-1 —
    // the label's Liberation Sans is Latin-only and tofus anything beyond it.)
    let prefix = match (entry.is_dir, entry.is_submodule) {
        (_, true)      => "\u{00BB} ", // » — submodule (a repo within the repo)
        (true, false)  => "> ",
        (false, _)     => "  ",
    };
    let label  = format!("{}{}", prefix, entry.name);
    let msg    = if entry.is_dir {
        Message::BrowseDir(entry.path.clone())
    } else {
        Message::OpenFile(entry.path.clone())
    };

    let main = focus::highlight_themed(
        button(text(label).size(buttons::TEXT_SIZE))
            .on_press(msg)
            .padding(buttons::PADDING)
            .style(buttons::file_row(entry.is_submodule.then_some(accent_tint)))
            .width(Length::Fill),
        cur == Some(&FbFocus::Entry(i)),
    );

    // 📋 puts this entry's full path on the clipboard.
    let copy_path = focus::highlight_themed(
        crate::ui::with_tip(
            button(text("\u{1F4CB}").font(ICON_FONT).size(11))
                .on_press(Message::CopyPath(entry.path.display().to_string()))
                .padding([4, 6])
                .style(buttons::secondary),
            "Copy full path",
        ),
        cur == Some(&FbFocus::EntryCopyPath(i)),
    );

    if !entry.is_dir {
        // 📤 copies this file to the currently-selected TSR receiver (scp).
        let to_receiver = focus::highlight_themed(
            crate::ui::with_tip(
                button(text("\u{1F4E4}").font(ICON_FONT).size(11))
                    .on_press(Message::ReceiverCopyFile(entry.path.clone()))
                    .padding([4, 6])
                    .style(buttons::secondary),
                "Copy to selected receiver",
            ),
            cur == Some(&FbFocus::EntryToReceiver(i)),
        );
        return row![main, copy_path, to_receiver]
            .spacing(4)
            .align_y(Alignment::Center)
            .into();
    }

    let rename = focus::highlight_themed(
        button(text("✎").font(ICON_FONT).size(11))
            .on_press(Message::DirEditStart(DirEdit::Rename {
                path:  entry.path.clone(),
                draft: entry.name.clone(),
            }))
            .padding([4, 6])
            .style(buttons::secondary),
        cur == Some(&FbFocus::EntryRename(i)),
    );
    let delete = focus::highlight_themed(
        button(text("✕").font(ICON_FONT).size(11))
            .on_press(Message::DirEditStart(DirEdit::ConfirmDelete {
                path: entry.path.clone(),
            }))
            .padding([4, 6])
            .style(buttons::danger),
        cur == Some(&FbFocus::EntryDelete(i)),
    );

    row![main, copy_path, rename, delete]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
}

/// Inline name editor shared by create and rename: text input + ✓ confirm /
/// ✕ cancel. Enter confirms, matching the buttons. The three focus-ring stops
/// differ between create and rename, so the caller passes them in.
fn edit_row<'a>(
    placeholder: &str,
    draft:       &str,
    cur:         Option<&FbFocus>,
    input_t:     FbFocus,
    confirm_t:   FbFocus,
    cancel_t:    FbFocus,
) -> Element<'a, Message> {
    let input = focus::highlight_themed(
        text_input(placeholder, draft)
            .id(text_input::Id::new(FB_EDIT_INPUT))
            .on_input(Message::DirEditDraftChanged)
            .on_submit(Message::DirEditConfirm)
            .size(buttons::TEXT_SIZE)
            .width(Length::Fill),
        cur == Some(&input_t),
    );

    let confirm = focus::highlight_themed(
        button(text("✓").font(ICON_FONT).size(11))
            .on_press(Message::DirEditConfirm)
            .padding([4, 6])
            .style(buttons::success),
        cur == Some(&confirm_t),
    );
    let cancel = focus::highlight_themed(
        button(text("✕").font(ICON_FONT).size(11))
            .on_press(Message::DirEditCancel)
            .padding([4, 6])
            .style(buttons::secondary),
        cur == Some(&cancel_t),
    );

    row![input, confirm, cancel]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
}

/// Replaces a directory row while a delete is pending: the folder name plus
/// explicit Delete / Cancel buttons. Deletion is recursive, so it always asks.
fn confirm_delete_row<'a>(
    name: &str,
    cur:  Option<&FbFocus>,
    i:    usize,
) -> Element<'a, Message> {
    let label = text(format!("Delete \"{name}\"?"))
        .font(UI_FONT)
        .size(buttons::TEXT_SIZE);

    let delete = focus::highlight_themed(
        button(text("Delete").size(buttons::TEXT_SIZE))
            .on_press(Message::DirEditConfirm)
            .padding([4, 8])
            .style(buttons::danger),
        cur == Some(&FbFocus::DeleteConfirm(i)),
    );
    let cancel = focus::highlight_themed(
        button(text("Cancel").size(buttons::TEXT_SIZE))
            .on_press(Message::DirEditCancel)
            .padding([4, 8])
            .style(buttons::secondary),
        cur == Some(&FbFocus::DeleteCancel(i)),
    );

    row![label, Space::with_width(Length::Fill), delete, cancel]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
}

/// Thin vertical strip shown in place of the file browser when it is
/// collapsed. A single ▶ button at the top re-expands the pane.
pub fn collapsed_strip() -> Element<'static, Message> {
    let expand_btn = button(text("▶").font(ICON_FONT).size(13))
        .on_press(Message::FileBrowserToggleCollapsed)
        .padding([2, 6])
        .style(buttons::secondary);

    column![crate::ui::with_tip(expand_btn, "Show the file explorer (Ctrl+Shift+E)")]
        .align_x(Alignment::Center)
        .padding(6)
        .height(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn entry(name: &str, is_dir: bool) -> Entry {
        Entry {
            name: name.into(),
            path: PathBuf::from("/root").join(name),
            is_dir,
            is_submodule: false,
        }
    }

    fn state(entries: Vec<Entry>, edit: Option<DirEdit>) -> FileBrowserState {
        FileBrowserState { current_dir: PathBuf::from("/root"), entries, edit, error: None }
    }

    #[test]
    fn header_then_parent_then_entries() {
        let s = state(vec![entry("dir", true), entry("file.txt", false)], None);
        let t = focus_targets(&s);
        assert_eq!(
            &t[..5],
            &[FbFocus::Refresh, FbFocus::NewFolder, FbFocus::SetRoot,
              FbFocus::Collapse, FbFocus::CopyDirPath],
        );
        // /root has a parent, so Parent precedes the entries.
        assert_eq!(t[5], FbFocus::Parent);
        // Directory row: main open + copy + rename + delete.
        assert_eq!(
            &t[6..10],
            &[FbFocus::Entry(0), FbFocus::EntryCopyPath(0),
              FbFocus::EntryRename(0), FbFocus::EntryDelete(0)],
        );
        // File row: main open + copy + to-receiver (no rename/delete).
        assert_eq!(
            &t[10..13],
            &[FbFocus::Entry(1), FbFocus::EntryCopyPath(1), FbFocus::EntryToReceiver(1)],
        );
    }

    #[test]
    fn create_edit_inserts_input_stops_before_the_listing() {
        let s = state(vec![], Some(DirEdit::Create { draft: String::new() }));
        let t = focus_targets(&s);
        assert_eq!(
            &t[5..8],
            &[FbFocus::CreateInput, FbFocus::CreateConfirm, FbFocus::CreateCancel],
        );
    }

    #[test]
    fn rename_edit_swaps_the_entry_row_for_the_editor() {
        let e = entry("dir", true);
        let s = state(
            vec![e.clone()],
            Some(DirEdit::Rename { path: e.path.clone(), draft: "x".into() }),
        );
        let t = focus_targets(&s);
        assert!(t.contains(&FbFocus::RenameInput(0)));
        assert!(t.contains(&FbFocus::RenameConfirm(0)));
        assert!(t.contains(&FbFocus::RenameCancel(0)));
        // The row's normal stops are gone while it's being renamed.
        assert!(!t.contains(&FbFocus::Entry(0)));
        assert!(!t.contains(&FbFocus::EntryDelete(0)));
    }
}
