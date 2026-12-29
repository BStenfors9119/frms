//! "Clean up agents" dialog — reclaim idle `claude` CLI processes.
//!
//! Opened from the ↺-style button beside the "Claude procs" readout in the
//! header. It lists this IDE's **running Build agent panes** (the ones that
//! actually hold a `claude` process) across every session, ordered with the
//! longest-idle first, so the user can see at a glance which agents have been
//! sitting untouched and close the ones they're done with.
//!
//! "Close" here is [`crate::session::Session::stop_agent`]: it kills the CLI
//! but **keeps the tab**, so nothing is lost but the process — the user can
//! restart it from the pane. That's why a single click is enough (unlike the
//! Agents dialog's inline confirm, which guards against ending a session by
//! accident); the whole point of this dialog is to end processes, recoverably.
//!
//! Scope is deliberately limited to frms's own agents. The header count also
//! includes `claude` processes frms didn't spawn, but those have no tab, name,
//! or session here, and killing arbitrary PIDs would be a footgun.

use std::time::Duration;

use iced::{Alignment, Background, Border, Color, Element, Length, Theme};
use iced::widget::{
    button, center, container, mouse_area, opaque, row, scrollable, text, Column, Space,
};

use crate::app::Message;
use crate::fonts::UI_FONT;
use crate::stats::ProcStats;
use crate::terminal::TerminalId;
use crate::theme::ThemeColors;
use crate::ui::buttons;

/// Idle time past which an agent is flagged as "suggested to close". Also the
/// set that "Close all idle" acts on, so the button and the highlight always
/// agree. 30 minutes is long enough that a working session won't be swept up.
pub const STALE_IDLE: Duration = Duration::from_secs(30 * 60);

/// Tallest the list grows before it scrolls.
const LIST_HEIGHT: f32 = 240.0;

/// Blank width reserved for the scrollbar so the Close buttons don't sit under
/// it — same reasoning as the Agents dialog's gutter.
const SCROLLBAR_GUTTER: u16 = 14;

/// One running Build agent, prepared by the caller (`app::view`) from the live
/// panes so this module stays decoupled from `Session`. Rows arrive already
/// sorted longest-idle-first.
pub struct CleanupRow {
    pub id:        TerminalId,
    /// The agent's tab name, or its positional label ("Build 2").
    pub title:     String,
    /// Session + tool + model, e.g. "proj · Claude Code · Opus 4.8".
    pub subtitle:  String,
    pub idle:      Duration,
    pub age:       Duration,
}

impl CleanupRow {
    fn suggested(&self) -> bool {
        self.idle >= STALE_IDLE
    }
}

/// Full-window overlay: dimmed backdrop with the centered dialog card.
pub fn overlay(
    rows:   Vec<CleanupRow>,
    focus:  usize,
    procs:  &ProcStats,
    colors: ThemeColors,
) -> Element<'static, Message> {
    let suggested = rows.iter().filter(|r| r.suggested()).count();
    // Ring layout: a target per row (its Close), then "Close all idle" (when
    // shown), then the dialog's Close.
    let close_all_idx = rows.len();
    let close_idx = rows.len() + usize::from(suggested > 0);

    let mut card_body = Column::new()
        .spacing(12)
        .push(text("Clean up agents").font(UI_FONT).size(16));

    // Aggregate line: how many claude processes are running machine-wide and
    // roughly how much RAM they hold. We can't attribute RAM to one pane (a
    // claude CLI spawns a tree of children), so this frames the total rather
    // than promising a per-agent figure.
    card_body = card_body.push(
        text(format!(
            "{} claude process{} on this machine · ~{} total RAM.",
            procs.count(),
            if procs.count() == 1 { "" } else { "es" },
            fmt_mem(procs.total_rss_kb()),
        ))
        .font(UI_FONT)
        .size(12)
        .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
    );

    if rows.is_empty() {
        card_body = card_body.push(
            text("No running agents to clean up. Build panes start their CLI \
                  when you open them.")
                .font(UI_FONT)
                .size(12),
        );
    } else {
        let lead = if suggested > 0 {
            format!(
                "{suggested} agent{} idle more than 30 min — closing them frees their \
                 CLI processes. The tabs stay; reopen to restart.",
                if suggested == 1 { "" } else { "s" },
            )
        } else {
            "Nothing's been idle long enough to suggest closing, but you can close \
             any agent to reclaim its process. The tab stays.".to_string()
        };
        card_body = card_body.push(text(lead).font(UI_FONT).size(12));
        card_body = card_body.push(agent_list(&rows, focus, colors));
    }

    // Footer: "Close all idle" (only when there's a stale set) + Close.
    let mut footer = row![Space::with_width(Length::Fill)]
        .spacing(8)
        .align_y(Alignment::Center);
    if suggested > 0 {
        footer = footer.push(crate::ui::focus::highlight(
            button(
                text(format!("Close all {suggested} idle"))
                    .font(UI_FONT)
                    .size(buttons::TEXT_SIZE),
            )
            .on_press(Message::CleanupIdleStopped)
            .padding(buttons::PADDING)
            .style(buttons::danger),
            focus == close_all_idx,
            colors,
        ));
    }
    footer = footer.push(crate::ui::focus::highlight(
        button(text("Close").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::CleanupDialogClosed)
            .padding(buttons::PADDING)
            .style(buttons::secondary),
        focus == close_idx,
        colors,
    ));
    card_body = card_body.push(footer);

    let card = container(card_body)
        .padding(20)
        .width(Length::Fixed(480.0))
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
        .on_press(Message::CleanupDialogClosed),
    )
}

/// One row per running agent: title + subtitle on the left, idle time and a
/// Close button on the right. Suggested (long-idle) rows carry an accent tag.
fn agent_list(rows: &[CleanupRow], focus: usize, colors: ThemeColors) -> Element<'static, Message> {
    let mut list = Column::new()
        .spacing(4)
        .padding(iced::Padding::default().right(SCROLLBAR_GUTTER));

    for (i, r) in rows.iter().enumerate() {
        let suggested = r.suggested();

        let mut info = Column::new()
            .spacing(1)
            .push(text(r.title.clone()).font(UI_FONT).size(buttons::TEXT_SIZE))
            .push(
                text(r.subtitle.clone())
                    .font(UI_FONT)
                    .size(buttons::TEXT_SIZE.saturating_sub(1))
                    .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
            );
        // Spell out the age under the idle time only when it adds something
        // (a long-lived but recently-used pane isn't a cleanup candidate, but
        // the number is still informative).
        info = info.push(
            text(format!("idle {} · up {}", fmt_dur(r.idle), fmt_dur(r.age)))
                .font(UI_FONT)
                .size(buttons::TEXT_SIZE.saturating_sub(1))
                .style(move |_: &Theme| text::Style {
                    color: Some(if suggested { colors.primary } else { colors.secondary }),
                }),
        );

        let mut right = row![].spacing(8).align_y(Alignment::Center);
        if suggested {
            right = right.push(
                text("idle")
                    .font(UI_FONT)
                    .size(buttons::TEXT_SIZE.saturating_sub(1))
                    .style(move |_: &Theme| text::Style { color: Some(colors.primary) }),
            );
        }
        right = right.push(crate::ui::focus::highlight(
            button(text("Close").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::CleanupPaneStopped(r.id))
                .padding([2, 10])
                .style(buttons::danger),
            focus == i,
            colors,
        ));

        let row_el = row![
            info,
            Space::with_width(Length::Fill),
            right,
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .padding([6, 8]);

        list = list.push(
            container(row_el).style(move |_theme: &Theme| container::Style {
                border: Border {
                    color:  if suggested { colors.primary } else { colors.border },
                    width:  1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            }),
        );
    }

    container(scrollable(list).height(Length::Shrink))
        .max_height(LIST_HEIGHT)
        .width(Length::Fill)
        .padding(2)
        .into()
}

/// Human-readable duration: "just now", "7 min", "3 h 12 min", "2 d".
fn fmt_dur(d: Duration) -> String {
    let secs = d.as_secs();
    if secs < 60 {
        return "just now".to_string();
    }
    let mins = secs / 60;
    if mins < 60 {
        return format!("{mins} min");
    }
    let hours = mins / 60;
    if hours < 24 {
        let rem = mins % 60;
        return if rem == 0 { format!("{hours} h") } else { format!("{hours} h {rem} min") };
    }
    let days = hours / 24;
    format!("{days} d")
}

/// Render a KiB count as a friendly "512 MB" / "1.2 GB" string. (Mirrors
/// `ui::header::fmt_mem`, kept local so this module doesn't reach into it.)
fn fmt_mem(kb: u64) -> String {
    let mb = kb as f64 / 1024.0;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{mb:.0} MB")
    }
}
