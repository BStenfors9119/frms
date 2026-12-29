//! Startup notice shown when the Claude Code CLI (`claude`) isn't on the PATH.
//!
//! frms drives every agent pane — Build (PTY) and the Research / Chat chats —
//! through the `claude` CLI, so without it the core of the app can't work. This
//! full-screen prompt appears after the first-run gates whenever `claude` is
//! missing. It's informational: the user chooses to install by clicking
//! "Yes, Install Claude Code", which runs the user-local installer
//! ([`crate::claude_setup`]) — Node.js + Claude Code into `~/.frms`, no root and
//! no system changes. While that runs the card shows progress; on failure it
//! shows the log and a retry. See `Frms::view` and the `Claude*` handlers.

use iced::{Alignment, Background, Border, Element, Length, Theme};
use iced::widget::{button, column, container, row, scrollable, text, Space};

use crate::app::Message;
use crate::claude_setup::Install;
use crate::fonts::MONO_FONT;
use crate::theme::ThemeColors;
use crate::ui::buttons;

pub fn view<'a>(colors: ThemeColors, install: Option<&Install>) -> Element<'a, Message> {
    let surface = colors.surface;
    let border  = colors.tertiary;
    let bg      = colors.background;

    let card_body: iced::widget::Column<'a, Message> = match install {
        None                   => idle(),
        Some(Install::Running) => running(),
        Some(Install::Failed(log)) => failed(colors, log),
    };

    let card = container(card_body.spacing(14).align_x(Alignment::Start).padding(28))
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

fn bullet<'a>(s: &'a str) -> Element<'a, Message> {
    row![text("•").size(13), text(s).size(13)]
        .spacing(8)
        .align_y(Alignment::Start)
        .into()
}

/// A monospace, bordered box — used for the npm command and the install log.
fn mono_box<'a>(body: Element<'a, Message>, colors: ThemeColors) -> Element<'a, Message> {
    let bg     = colors.background;
    let border = colors.tertiary;
    container(body)
        .padding([8, 12])
        .width(Length::Fill)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(bg)),
            border: Border { color: border, width: 1.0, radius: 4.0.into() },
            ..Default::default()
        })
        .into()
}

/// Idle: explain what installing does, and offer the button.
fn idle<'a>() -> iced::widget::Column<'a, Message> {
    column![
        text("Claude Code is required").size(22),
        text("frms runs its AI agent panes through the Claude Code CLI (\"claude\"), \
              but it isn't installed yet — so agent panes can't start.")
            .size(13),

        text("What \"Yes, Install Claude Code\" does").size(15),
        column![
            bullet("Installs Node.js and Claude Code into ~/.frms (Claude Code ships \
                    via npm), and links them into ~/.local/bin."),
            bullet("No root, no package manager, no reboot — nothing outside your home \
                    folder is touched. Remove ~/.frms to undo it."),
            bullet("When it finishes, open a Build pane and it'll prompt you to sign in \
                    once (a Claude Pro/Max subscription — no API key needed)."),
        ]
        .spacing(4),

        row![
            Space::with_width(Length::Fill),
            button(text("Re-check").size(buttons::TEXT_SIZE))
                .on_press(Message::ClaudeRecheck)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            button(text("Continue anyway").size(buttons::TEXT_SIZE))
                .on_press(Message::ClaudeNoticeDismissed)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            button(text("Yes, Install Claude Code").size(buttons::TEXT_SIZE))
                .on_press(Message::ClaudeInstallRequested)
                .padding(buttons::PADDING)
                .style(buttons::primary),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(14)
    .align_x(Alignment::Start)
    // caller sets spacing/padding/align, but we build a full column here;
    // reset those so the outer wrapper's values apply uniformly.
    .padding(0)
}

/// Running: progress, no actions.
fn running<'a>() -> iced::widget::Column<'a, Message> {
    column![
        text("Installing Claude Code…").size(22),
        text("Fetching Node.js and Claude Code into ~/.frms. This can take a minute — \
              please leave this window open; it'll continue on its own.")
            .size(13),
        column![
            bullet("Downloading Node.js (LTS)…"),
            bullet("Then: npm install -g @anthropic-ai/claude-code"),
        ]
        .spacing(4),
    ]
    .spacing(14)
    .align_x(Alignment::Start)
    .padding(0)
}

/// Failed: show the log + manual fallback + retry.
fn failed<'a>(colors: ThemeColors, log: &str) -> iced::widget::Column<'a, Message> {
    // Keep the tail — the error is almost always at the end.
    let tail: String = {
        let lines: Vec<&str> = log.lines().collect();
        let start = lines.len().saturating_sub(16);
        lines[start..].join("\n")
    };

    column![
        text("Install didn't finish").size(22),
        text("Something went wrong installing Claude Code. You can try again below, or \
              install it yourself, then Re-check:")
            .size(13),
        mono_box(
            text("npm install -g @anthropic-ai/claude-code").font(MONO_FONT).size(13).into(),
            colors,
        ),
        text("Details").size(15),
        mono_box(
            scrollable(text(tail).font(MONO_FONT).size(12))
                .height(Length::Fixed(160.0))
                .width(Length::Fill)
                .into(),
            colors,
        ),
        row![
            Space::with_width(Length::Fill),
            button(text("Re-check").size(buttons::TEXT_SIZE))
                .on_press(Message::ClaudeRecheck)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            button(text("Continue anyway").size(buttons::TEXT_SIZE))
                .on_press(Message::ClaudeNoticeDismissed)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            button(text("Try again").size(buttons::TEXT_SIZE))
                .on_press(Message::ClaudeInstallRequested)
                .padding(buttons::PADDING)
                .style(buttons::primary),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(14)
    .align_x(Alignment::Start)
    .padding(0)
}
