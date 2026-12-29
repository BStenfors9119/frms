//! Add / edit a custom AI tool — the form behind the Profile "AI tools"
//! section's "+ Add tool" button and each custom tool's "Edit".
//!
//! A custom tool is just a CLI frms spawns in a Build pane like `claude` or
//! `devin`: a display name, the binary to run, an optional install command and
//! sign-in hint, and a list of selectable models (each a label plus the value
//! passed to `--model`). On save the app registers it into the live tool
//! registry and writes it to prefs, so it shows up everywhere the built-ins do.
//!
//! The ring mirrors [`focus_targets`]: the four single-line fields (with Browse
//! sitting just after the CLI-command field), then three stops per model row
//! (label, `--model` value, Remove), then Add model, Cancel and Save. Text
//! fields are also reachable with native Tab; the ring adds the buttons, which
//! Iced 0.13 won't focus on their own.

use iced::{Alignment, Background, Border, Color, Element, Length, Theme};
use iced::widget::{
    button, column, container, mouse_area, opaque, row, scrollable, text, text_input, Column, Space,
};

use crate::app::{Message, ToolDialog, ToolField};
use crate::fonts::UI_FONT;
use crate::theme::ThemeColors;
use crate::ui::{buttons, focus};

/// One stop on the dialog's keyboard focus ring, in visual (Tab) order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolFocus {
    Label,
    Binary,
    Browse,
    Install,
    Login,
    ModelLabel(usize),
    ModelArg(usize),
    ModelRemove(usize),
    AddModel,
    Cancel,
    Save,
}

/// Stable id for one of the four single-line fields, so the ring can focus the
/// native caret when it lands on a text input.
pub fn field_input_id(field: ToolField) -> text_input::Id {
    let key = match field {
        ToolField::Label   => "tool-label",
        ToolField::Binary  => "tool-binary",
        ToolField::Install => "tool-install",
        ToolField::Login   => "tool-login",
    };
    text_input::Id::new(key)
}

fn model_label_id(i: usize) -> text_input::Id { text_input::Id::new(format!("tool-model-label-{i}")) }
fn model_arg_id(i: usize)   -> text_input::Id { text_input::Id::new(format!("tool-model-arg-{i}")) }

impl ToolFocus {
    /// The text-input id to focus when the ring lands here, or `None` for a
    /// button (reached by blurring every field).
    pub fn text_input_id(self) -> Option<text_input::Id> {
        match self {
            ToolFocus::Label         => Some(field_input_id(ToolField::Label)),
            ToolFocus::Binary        => Some(field_input_id(ToolField::Binary)),
            ToolFocus::Install       => Some(field_input_id(ToolField::Install)),
            ToolFocus::Login         => Some(field_input_id(ToolField::Login)),
            ToolFocus::ModelLabel(i) => Some(model_label_id(i)),
            ToolFocus::ModelArg(i)   => Some(model_arg_id(i)),
            _ => None,
        }
    }

    /// The message this stop activates on Enter/Space — the same one its control
    /// uses. Text fields return `None` (their own typing handles them).
    pub fn activate(self) -> Option<Message> {
        match self {
            ToolFocus::Label | ToolFocus::Binary | ToolFocus::Install | ToolFocus::Login
            | ToolFocus::ModelLabel(_) | ToolFocus::ModelArg(_) => None,
            ToolFocus::Browse         => Some(Message::ToolDialogBrowseBinary),
            ToolFocus::ModelRemove(i) => Some(Message::ToolDialogModelRemoved(i)),
            ToolFocus::AddModel       => Some(Message::ToolDialogModelAdded),
            ToolFocus::Cancel         => Some(Message::ToolDialogClosed),
            ToolFocus::Save           => Some(Message::ToolDialogSaved),
        }
    }
}

/// The dialog's focus ring in visual (Tab) order — must mirror what [`overlay`]
/// renders, including the three stops each model row adds.
pub fn focus_targets(d: &ToolDialog) -> Vec<ToolFocus> {
    let mut v = vec![
        ToolFocus::Label, ToolFocus::Binary, ToolFocus::Browse, ToolFocus::Install, ToolFocus::Login,
    ];
    for i in 0..d.models.len() {
        v.push(ToolFocus::ModelLabel(i));
        v.push(ToolFocus::ModelArg(i));
        v.push(ToolFocus::ModelRemove(i));
    }
    v.push(ToolFocus::AddModel);
    v.push(ToolFocus::Cancel);
    v.push(ToolFocus::Save);
    v
}

/// Full-window overlay: a dimmed backdrop with the centered add/edit card.
pub fn overlay<'a>(d: &'a ToolDialog, colors: ThemeColors) -> Element<'a, Message> {
    let targets = focus_targets(d);
    let cur = targets.get(d.focus.min(targets.len().saturating_sub(1))).copied();
    let ring = |t: ToolFocus| cur == Some(t);

    let heading = if d.editing.is_some() { "Edit tool" } else { "Add a tool" };

    let field = |label: &'a str, placeholder: &'a str, value: &'a str, which: ToolField, hint: &'a str, focused: bool| {
        column![
            text(label).font(UI_FONT).size(12),
            focus::highlight(
                text_input(placeholder, value)
                    .id(field_input_id(which))
                    .on_input(move |s| Message::ToolDialogFieldEdited(which, s))
                    .size(buttons::TEXT_SIZE)
                    .width(Length::Fill),
                focused,
                colors,
            ),
            text(hint).font(UI_FONT).size(10)
                .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
        ]
        .spacing(3)
    };

    // The CLI command field carries a Browse… button so an already-installed
    // tool can be pointed at directly instead of typed and trusted on PATH.
    let binary_field = column![
        text("CLI command").font(UI_FONT).size(12),
        row![
            focus::highlight(
                text_input("mistral", &d.binary)
                    .id(field_input_id(ToolField::Binary))
                    .on_input(|s| Message::ToolDialogFieldEdited(ToolField::Binary, s))
                    .size(buttons::TEXT_SIZE)
                    .width(Length::Fill),
                ring(ToolFocus::Binary),
                colors,
            ),
            focus::highlight(
                button(text("Browse…").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::ToolDialogBrowseBinary)
                    .padding(buttons::PADDING)
                    .style(buttons::secondary),
                ring(ToolFocus::Browse),
                colors,
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        text("The executable run in the Build pane — on your PATH, or Browse to its full path.")
            .font(UI_FONT).size(10)
            .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
    ]
    .spacing(3);

    let mut body: Column<'a, Message> = column![
        text(heading).font(UI_FONT).size(16),
        field("Name", "Mistral Vibe", &d.label, ToolField::Label,
              "Shown in the + Agent picker and the default-tool list.", ring(ToolFocus::Label)),
        binary_field,
        field("Install command (optional)", "npm install -g …", &d.install_command, ToolField::Install,
              "Offered as a one-click Install when the CLI isn't found.", ring(ToolFocus::Install)),
        field("Sign-in hint (optional)", "run 'mistral login' once to sign in.", &d.login_hint, ToolField::Login,
              "Shown under the tool in Profile; frms never handles keys.", ring(ToolFocus::Login)),
    ]
    .spacing(12);

    // Models header + rows.
    body = body.push(
        text("Models").font(UI_FONT).size(12),
    );
    body = body.push(
        text("Each becomes a pick in the model list; the value is passed as --model. A \u{201C}Default\u{201D} entry (no --model) is always added for you.")
            .font(UI_FONT).size(10)
            .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
    );

    if d.models.is_empty() {
        body = body.push(
            text("No extra models yet — the CLI will choose its own.")
                .font(UI_FONT).size(11)
                .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
        );
    }

    for (i, m) in d.models.iter().enumerate() {
        let label_input = focus::highlight(
            text_input("Opus", &m.label)
                .id(model_label_id(i))
                .on_input(move |s| Message::ToolDialogModelLabelEdited(i, s))
                .size(buttons::TEXT_SIZE)
                .width(Length::FillPortion(2)),
            ring(ToolFocus::ModelLabel(i)),
            colors,
        );
        let arg_input = focus::highlight(
            text_input("--model value (e.g. opus)", &m.cli_arg)
                .id(model_arg_id(i))
                .on_input(move |s| Message::ToolDialogModelArgEdited(i, s))
                .size(buttons::TEXT_SIZE)
                .width(Length::FillPortion(3)),
            ring(ToolFocus::ModelArg(i)),
            colors,
        );
        let remove = focus::highlight(
            button(text("\u{2715}").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::ToolDialogModelRemoved(i))
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            ring(ToolFocus::ModelRemove(i)),
            colors,
        );
        body = body.push(
            row![label_input, arg_input, remove].spacing(6).align_y(Alignment::Center),
        );
    }

    body = body.push(focus::highlight(
        button(text("+ Add model").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::ToolDialogModelAdded)
            .padding(buttons::PADDING)
            .style(buttons::secondary),
        ring(ToolFocus::AddModel),
        colors,
    ));

    if let Some(err) = &d.error {
        body = body.push(
            text(err.clone()).font(UI_FONT).size(11)
                .style(|theme: &Theme| text::Style { color: Some(theme.palette().danger) }),
        );
    }

    let footer = row![
        Space::with_width(Length::Fill),
        focus::highlight(
            button(text("Cancel").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::ToolDialogClosed)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            ring(ToolFocus::Cancel),
            colors,
        ),
        focus::highlight(
            button(text("Save tool").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::ToolDialogSaved)
                .padding(buttons::PADDING)
                .style(buttons::primary),
            ring(ToolFocus::Save),
            colors,
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    body = body.push(footer);

    let card = container(
        scrollable(body).height(Length::Shrink),
    )
        .padding(20)
        .width(Length::Fixed(520.0))
        .max_height(620.0)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(colors.surface)),
            border:     Border { color: colors.tertiary, width: 1.0, radius: 8.0.into() },
            text_color: Some(colors.text),
            ..Default::default()
        });

    opaque(
        mouse_area(
            iced::widget::center(opaque(card)).style(|_theme: &Theme| container::Style {
                background: Some(Background::Color(Color { a: 0.55, ..Color::BLACK })),
                ..Default::default()
            }),
        )
        .on_press(Message::ToolDialogClosed),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::ToolModelDraft;

    #[test]
    fn ring_is_four_fields_then_three_per_model_then_add_cancel_save() {
        let mut d = ToolDialog::default();
        d.models = vec![ToolModelDraft::default(), ToolModelDraft::default()];
        let t = focus_targets(&d);
        assert_eq!(
            &t[..5],
            &[ToolFocus::Label, ToolFocus::Binary, ToolFocus::Browse, ToolFocus::Install, ToolFocus::Login],
        );
        // Three stops for each of the two model rows.
        assert_eq!(
            &t[5..11],
            &[
                ToolFocus::ModelLabel(0), ToolFocus::ModelArg(0), ToolFocus::ModelRemove(0),
                ToolFocus::ModelLabel(1), ToolFocus::ModelArg(1), ToolFocus::ModelRemove(1),
            ],
        );
        assert_eq!(&t[11..], &[ToolFocus::AddModel, ToolFocus::Cancel, ToolFocus::Save]);
    }

    #[test]
    fn buttons_activate_text_fields_do_not() {
        assert!(ToolFocus::Label.activate().is_none());
        assert!(ToolFocus::ModelArg(1).activate().is_none());
        assert!(matches!(ToolFocus::AddModel.activate(), Some(Message::ToolDialogModelAdded)));
        assert!(matches!(ToolFocus::ModelRemove(2).activate(), Some(Message::ToolDialogModelRemoved(2))));
        assert!(matches!(ToolFocus::Save.activate(), Some(Message::ToolDialogSaved)));
        assert!(matches!(ToolFocus::Cancel.activate(), Some(Message::ToolDialogClosed)));
    }
}
