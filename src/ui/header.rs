use iced::{mouse, Alignment, Background, Border, Color, Element, Length, Pixels, Theme};
use iced::widget::{button, column, container, mouse_area, pick_list, progress_bar, row, text, Space};
use iced::widget::text::LineHeight;

use crate::app::Message;
use crate::fonts::{ICON_FONT, RESET_FONT, UI_FONT};
use crate::stats::{ClaudeStats, ProcStats, RefreshInterval, UsageWindow};
use crate::theme::ThemeColors;
use crate::ui::buttons;
use crate::ui::focus;

/// The amber the usage bars use for "getting close" — reused for the stale-stats
/// note so a degraded readout carries the same visual weight as a filling bar.
const WARN: Color = Color::from_rgb(234.0 / 255.0, 179.0 / 255.0, 8.0 / 255.0);

/// One stop on the header's keyboard focus ring, in visual (Tab) order: the left
/// column top-to-bottom (the two usage bars, Clean up, Refresh, the interval
/// pick-list), then the right column left-to-right (toolbox, Quit, collapse).
/// When the header is collapsed only the collapse toggle remains. The two
/// read-only memory/usage progress bars aren't controls, so they aren't stops
/// (the usage bars are — a click opens the per-model breakdown).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HeaderFocus {
    UsageSession,
    UsageWeek,
    Cleanup,
    Refresh,
    Interval,
    Plugin,
    Quit,
    Collapse,
}

impl HeaderFocus {
    /// The message this stop activates on Enter/Space — the same one its control
    /// uses. The interval pick-list returns `None`: it can't be key-opened, so
    /// the app cycles it to its next option instead (see the `HeaderFocusActivate`
    /// handler), mirroring the other pick-list rings.
    pub fn activate(&self) -> Option<Message> {
        match self {
            HeaderFocus::UsageSession => Some(Message::UsageBreakdownOpened(UsageWindow::FiveHour)),
            HeaderFocus::UsageWeek    => Some(Message::UsageBreakdownOpened(UsageWindow::SevenDay)),
            HeaderFocus::Cleanup      => Some(Message::CleanupDialogOpened),
            HeaderFocus::Refresh      => Some(Message::StatsRefresh),
            HeaderFocus::Plugin       => Some(Message::PluginPanelToggled),
            HeaderFocus::Quit         => Some(Message::Quit),
            HeaderFocus::Collapse     => Some(Message::HeaderToggleCollapse),
            HeaderFocus::Interval     => None,
        }
    }
}

/// The header's focus ring in visual (Tab) order. Must mirror exactly what
/// [`view`] renders — collapsed is just the toggle; expanded is the left column
/// then the right — or the highlight and the index disagree.
pub fn focus_targets(collapsed: bool) -> Vec<HeaderFocus> {
    if collapsed {
        return vec![HeaderFocus::Collapse];
    }
    vec![
        HeaderFocus::UsageSession,
        HeaderFocus::UsageWeek,
        HeaderFocus::Cleanup,
        HeaderFocus::Refresh,
        HeaderFocus::Interval,
        HeaderFocus::Plugin,
        HeaderFocus::Quit,
        HeaderFocus::Collapse,
    ]
}

pub fn view(
    plugin_visible:   bool,
    stats:            &ClaudeStats,
    stats_stale:      bool,
    procs:            &ProcStats,
    refresh_interval: RefreshInterval,
    collapsed:        bool,
    colors:           ThemeColors,
    focus:            Option<usize>,
) -> Element<'static, Message> {
    // Resolve the ring index to the stop it points at, so each control can light
    // exactly the one it owns.
    let targets = focus_targets(collapsed);
    let cur: Option<HeaderFocus> = focus.and_then(|i| targets.get(i).copied());
    // Header chrome reads as a distinct strip — surface tinted toward the
    // active text color for contrast in both light and dark modes.
    let header_bg = mix(colors.surface, colors.text, 0.10);
    let accent    = colors.tertiary;

    let collapse_btn = button(
        text(if collapsed { "▾" } else { "▴" })
            .font(ICON_FONT)
            .size(22)
            .line_height(LineHeight::Absolute(Pixels(16.0))),
    )
    .on_press(Message::HeaderToggleCollapse)
    .padding(buttons::PADDING)
    .style(buttons::secondary);

    if collapsed {
        return container(
            row![
                iced::widget::Space::with_width(Length::Fill),
                focus::highlight_themed(collapse_btn, cur == Some(HeaderFocus::Collapse)),
            ]
            .align_y(Alignment::Center)
            .padding([2, 12]),
        )
        .width(Length::Fill)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(header_bg)),
            border:     Border { color: accent, width: 1.0, radius: 0.0.into() },
            ..Default::default()
        })
        .into();
    }

    // ── left column: usage bars + their action row ────────────────────────────
    // Either bar is clickable: the API gives one percentage per window with no
    // model detail, so a click opens the per-model token breakdown for it.
    let session_bar = usage_bar(
        format!("Session (5h)  {:.0}%", stats.five_hour_pct),
        stats.five_hour_resets.clone(),
        stats.five_hour_fraction(),
        bar_color(stats.five_hour_fraction()),
        UsageWindow::FiveHour,
        colors,
    );
    let week_bar = usage_bar(
        format!("Week (7d)  {:.0}%", stats.seven_day_pct),
        stats.seven_day_resets.clone(),
        stats.seven_day_fraction(),
        bar_color(stats.seven_day_fraction()),
        UsageWindow::SevenDay,
        colors,
    );

    let refresh_btn = button(text("Refresh").font(UI_FONT).size(buttons::TEXT_SIZE))
        .on_press(Message::StatsRefresh)
        .padding(buttons::PADDING)
        .style(buttons::secondary);

    // The last fetch failed, so the bars are either an older reading or nothing
    // at all. Say which — an unlabelled 0% bar reads as "plenty of headroom",
    // which is the one wrong conclusion a usage meter must never invite.
    let stale_note: Element<'static, Message> = if stats_stale {
        let msg = if stats.has_reading() {
            "last check failed — showing the previous reading"
        } else {
            "usage unavailable — check sign-in, or retry"
        };
        text(msg)
            .font(UI_FONT)
            .size(11)
            .style(|_: &Theme| text::Style { color: Some(WARN) })
            .into()
    } else {
        Space::with_width(Length::Shrink).into()
    };

    let interval_picker = pick_list(
        &RefreshInterval::ALL[..],
        Some(refresh_interval),
        Message::StatsRefreshIntervalChanged,
    )
    .text_size(12)
    .font(UI_FONT);

    let left_col = column![
        row![
            focus::highlight_themed_w(session_bar, cur == Some(HeaderFocus::UsageSession), Length::Fill),
            focus::highlight_themed_w(week_bar, cur == Some(HeaderFocus::UsageWeek), Length::Fill),
        ].spacing(16),
        proc_tracker(procs, cur),
        row![
            focus::highlight_themed(refresh_btn, cur == Some(HeaderFocus::Refresh)),
            focus::highlight_themed(interval_picker, cur == Some(HeaderFocus::Interval)),
            stale_note,
        ]
            .spacing(8)
            .align_y(Alignment::Center),
    ]
    .spacing(8)
    .width(Length::Fill);

    // ── right column: action buttons ──────────────────────────────────────────
    // One consolidated toolbox button — opens the right-docked panel whose
    // own tab control switches between DB / Profile / Notes / Terminals.
    let plugin_btn = button(
        text("\u{1F6E0}") // 🛠 hammer & wrench — the toolbox panel toggle
            .font(ICON_FONT)
            .size(22)
            .line_height(LineHeight::Absolute(Pixels(16.0))),
    )
    .on_press(Message::PluginPanelToggled)
    .padding(buttons::PADDING)
    .style(buttons::toggle(plugin_visible));

    let quit_btn = button(text("Quit").font(UI_FONT).size(buttons::TEXT_SIZE))
        .on_press(Message::Quit)
        .padding(buttons::PADDING)
        .style(buttons::danger);

    let right_col = row![
        focus::highlight_themed(plugin_btn, cur == Some(HeaderFocus::Plugin)),
        focus::highlight_themed(quit_btn, cur == Some(HeaderFocus::Quit)),
        focus::highlight_themed(collapse_btn, cur == Some(HeaderFocus::Collapse)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(
        row![left_col, right_col]
            .align_y(Alignment::Center)
            .padding([8, 16])
            .spacing(20),
    )
    .width(Length::Fill)
    .style(move |_theme: &Theme| container::Style {
        background: Some(Background::Color(header_bg)),
        border:     Border { color: accent, width: 1.0, radius: 0.0.into() },
        ..Default::default()
    })
    .into()
}

// ── helpers ───────────────────────────────────────────────────────────────────

fn usage_bar(
    label:    String,
    resets:   Option<String>,
    fraction: f32,
    color:    Color,
    window:   UsageWindow,
    colors:   ThemeColors,
) -> Element<'static, Message> {
    // The ↺ glyph lives in its own micro-font (RESET_FONT) — Liberation Sans
    // tofus on it — so the reset time renders as separate text widgets.
    let mut label_row = row![text(label).font(UI_FONT).size(13)]
        .spacing(6)
        .align_y(Alignment::Center);
    if let Some(r) = resets {
        label_row = label_row
            .push(text("↺").font(RESET_FONT).size(13))
            .push(text(r).font(UI_FONT).size(13));
    }
    // A bar looks like a readout, not a control, so say the click is there.
    // The ▸ needs ICON_FONT — Liberation Sans is Latin-only and drew it as a
    // tofu box — so the hint is two widgets rather than one string.
    let hint = move |_: &Theme| text::Style { color: Some(colors.secondary) };
    label_row = label_row
        .push(Space::with_width(Length::Fill))
        .push(
            row![
                text("by model").font(UI_FONT).size(11).style(hint),
                text("\u{25B8}").font(ICON_FONT).size(11).style(hint),
            ]
            .spacing(3)
            .align_y(Alignment::Center),
        );

    let stacked = column![
        label_row,
        progress_bar(0.0..=1.0, fraction)
            .width(Length::Fill)
            .height(Length::Fixed(14.0))
            .style(move |_theme: &Theme| progress_bar::Style {
                background: Background::Color(Color::from_rgb8(45, 45, 55)),
                bar:        Background::Color(color),
                border:     Border { color: Color::TRANSPARENT, width: 0.0, radius: 4.0.into() },
            }),
    ]
    .width(Length::Fill)
    .spacing(3);

    mouse_area(stacked)
        .on_press(Message::UsageBreakdownOpened(window))
        .interaction(mouse::Interaction::Pointer)
        .into()
}

/// Compact summary of every `claude` process on the machine — count, total
/// resident memory (with its share of system RAM), and aggregate CPU — plus a
/// bar showing the memory share, matching the usage bars above it.
fn proc_tracker(procs: &ProcStats, cur: Option<HeaderFocus>) -> Element<'static, Message> {
    let frac  = procs.mem_fraction();
    let label = format!(
        "Claude procs  {}   ·   Mem {} ({:.0}%)   ·   CPU {:.0}%",
        procs.count(),
        fmt_mem(procs.total_rss_kb()),
        frac * 100.0,
        procs.total_cpu_pct(),
    );

    // "Clean up" sits to the left of the readout: it opens a dialog listing the
    // IDE's running agents, longest-idle first, to reclaim their CLI processes.
    let cleanup_btn = focus::highlight_themed(
        button(text("Clean up").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::CleanupDialogOpened)
            .padding([2, 8])
            .style(buttons::secondary),
        cur == Some(HeaderFocus::Cleanup),
    );

    column![
        row![cleanup_btn, text(label).font(UI_FONT).size(13)]
            .spacing(8)
            .align_y(Alignment::Center),
        progress_bar(0.0..=1.0, frac)
            .width(Length::Fill)
            .height(Length::Fixed(14.0))
            .style(move |_theme: &Theme| progress_bar::Style {
                background: Background::Color(Color::from_rgb8(45, 45, 55)),
                bar:        Background::Color(bar_color(frac)),
                border:     Border { color: Color::TRANSPARENT, width: 0.0, radius: 4.0.into() },
            }),
    ]
    .width(Length::Fill)
    .spacing(3)
    .into()
}

/// Render a KiB count as a friendly "512 MB" / "1.2 GB" string.
fn fmt_mem(kb: u64) -> String {
    let mb = kb as f64 / 1024.0;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{mb:.0} MB")
    }
}

fn bar_color(fraction: f32) -> Color {
    if fraction < 0.6 {
        Color::from_rgb8(56, 189, 96)
    } else if fraction < 0.85 {
        WARN
    } else {
        Color::from_rgb8(239, 68, 68)
    }
}

/// Linear blend `t` of the way from `a` to `b`. `t = 0.0` → `a`; `t = 1.0` → `b`.
fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapsed_is_just_the_toggle() {
        assert_eq!(focus_targets(true), vec![HeaderFocus::Collapse]);
    }

    #[test]
    fn expanded_lists_left_column_then_right() {
        assert_eq!(
            focus_targets(false),
            vec![
                HeaderFocus::UsageSession, HeaderFocus::UsageWeek,
                HeaderFocus::Cleanup, HeaderFocus::Refresh, HeaderFocus::Interval,
                HeaderFocus::Plugin, HeaderFocus::Quit, HeaderFocus::Collapse,
            ],
        );
    }
}
