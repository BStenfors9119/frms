//! "Agents" dialog — the one place a project's AI sessions are managed.
//!
//! It is split into three tabs:
//!
//!   * **New agent** (the one the dialog opens on) — the create form: name the
//!     session, pick an agent (tool) and model, choose a reasoning effort, then
//!     press New agent. The Claude chat modes (Research / Chat) are started from
//!     here too — each sits beside the model it runs on (Opus for Research,
//!     Sonnet for Chat), so picking one is a single click on the row that says
//!     what it is.
//!
//!   * **{project} Agents** — the running agents for the current project only
//!     (the project the dialog was opened from), listed plainly since the tab
//!     already names it.
//!
//!   * **All Agents** — every live agent in the whole app, grouped into one card
//!     per project; each card wears a thick accent edge down its left side and
//!     the project's name as a heading so the projects don't blend together.
//!
//! On either running tab each agent is its own styled tile (name on top, its
//! tool/model beneath, the actions right-aligned). From an item you can **change its model** without closing it
//! — a separate card ([`change_model_overlay`]) stacked over the list (Claude
//! sessions and chat panes keep their conversation; a tool that can't switch in
//! place restarts its CLI — see [`crate::app::Frms::apply_model_change`]) — or
//! **stop** one you're done with to free its CLI. Stopping ends a live process,
//! so it asks first, inline in the item.

use iced::{Alignment, Background, Border, Color, Element, Length, Point, Rectangle, Theme};
use iced::mouse;
use iced::widget::{
    button, canvas, center, container, mouse_area, opaque, row, scrollable, text, text_input,
    Column, Row, Space,
};
use iced::widget::canvas::{Frame, Path, Stroke};

use crate::agent::{AgentKind, AgentPane, AiTool, Effort, ToolModel};
use crate::app::{Message, AgentsDialog, AgentsTab};
use crate::fonts::UI_FONT;
use crate::session::Session;
use crate::terminal::TerminalId;
use crate::theme::ThemeColors;
use crate::ui::buttons;

/// The agent pane with id `id`, searched across every session — the Running tab
/// now spans the whole app, so a pane is found by id rather than by its session.
fn find_pane(sessions: &[Session], id: TerminalId) -> Option<&AgentPane> {
    sessions.iter().flat_map(|s| s.panes.iter()).find(|p| p.id() == id)
}

/// One stop on the Agents dialog's keyboard focus ring. The ring is the ordered
/// list of these (see [`focus_targets`]); the app moves an index across them and
/// activates the current one, reusing each control's own message.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AgentsFocus {
    // Tab switcher — reachable from any tab.
    TabNew,
    TabProject,
    TabAll,
    // New-agent tab.
    Name,
    BaseDir,
    BrowseDir,
    Refresh,
    ToolTab(AiTool),
    AddTool,
    Model(AiTool, &'static str),
    Research,
    Chat,
    Effort(Effort),
    NewAgent,
    // Running-agents tab.
    ChangeModel(TerminalId),
    RetargetModel(TerminalId, AiTool, &'static str),
    RetargetCancel(TerminalId),
    PaneStop(TerminalId),
    ConfirmStop(TerminalId),
    ConfirmKeep(TerminalId),
}

impl AgentsFocus {
    pub fn text_input_id(self) -> Option<text_input::Id> {
        match self {
            AgentsFocus::Name    => Some(name_input_id()),
            AgentsFocus::BaseDir => Some(base_dir_input_id()),
            _                    => None,
        }
    }

    /// The message this control sends — the same one its button uses, so the
    /// keyboard and mouse paths match. Disabled controls and the text field
    /// return `None`.
    pub fn activate(self, d: &AgentsDialog) -> Option<Message> {
        let typed = (!d.name.trim().is_empty()).then(|| d.name.trim().to_string());
        let claude_default = *AiTool::Claude.default_model();
        match self {
            AgentsFocus::TabNew       => Some(Message::AgentsDialogTabSelected(AgentsTab::New)),
            AgentsFocus::TabProject   => Some(Message::AgentsDialogTabSelected(AgentsTab::Project)),
            AgentsFocus::TabAll       => Some(Message::AgentsDialogTabSelected(AgentsTab::All)),
            AgentsFocus::Name         => None,
            AgentsFocus::BaseDir      => None,
            AgentsFocus::BrowseDir    => Some(Message::AgentsDialogBaseDirBrowse),
            AgentsFocus::Refresh      => (!d.refreshing).then_some(Message::AgentsDialogRefreshModels),
            AgentsFocus::ToolTab(t)   => Some(Message::AgentsDialogModelToolSelected(t)),
            AgentsFocus::AddTool      => Some(Message::ToolDialogOpened(None)),
            AgentsFocus::Model(t, tok) =>
                t.model_by_token(tok).map(|m| Message::AgentsDialogModelPicked(t, *m)),
            AgentsFocus::Research     => Some(Message::AgentAdded(
                AgentKind::Research, AiTool::Claude, claude_default, d.effort, typed.clone())),
            AgentsFocus::Chat         => Some(Message::AgentAdded(
                AgentKind::Chat, AiTool::Claude, claude_default, d.effort, typed)),
            AgentsFocus::Effort(e)    => Some(Message::AgentsDialogEffortPicked(e)),
            AgentsFocus::NewAgent     => d.choice.map(|(tool, model)|
                Message::AgentAdded(AgentKind::Build, tool, model, d.effort, typed.clone())),
            AgentsFocus::ChangeModel(id)  => Some(Message::AgentsDialogRetargetOpened(id)),
            AgentsFocus::RetargetModel(id, t, tok) =>
                t.model_by_token(tok).map(|m| Message::AgentsDialogPaneModelPicked(id, t, *m)),
            AgentsFocus::RetargetCancel(_) => Some(Message::AgentsDialogRetargetCancelled),
            AgentsFocus::PaneStop(id)    => Some(Message::AgentsDialogPaneStopRequested(id)),
            AgentsFocus::ConfirmStop(id) => Some(Message::AgentsDialogPaneStopped(id)),
            AgentsFocus::ConfirmKeep(_)  => Some(Message::AgentsDialogPaneStopCancelled),
        }
    }
}

/// The chat [`AgentKind`] whose model matches `model`, or `None` — used to place
/// the Research / Chat quick-start buttons beside the model each one runs on.
/// Keyed on the normalized token (not the `--model` id) so a dated id from a
/// `/v1/models` refresh still matches: Research is Opus 4.8, Chat is Sonnet 4.6
/// (mirrors [`AgentKind::model`]).
fn chat_kind_for_model(model: ToolModel) -> Option<AgentKind> {
    match model.token {
        "opus-4-8"   => Some(AgentKind::Research),
        "sonnet-4-6" => Some(AgentKind::Chat),
        _            => None,
    }
}

/// The tool tabs shown in the New-agent model selector, and the active one —
/// shared by the render path and the focus ring so both agree on which tools and
/// models exist.
fn model_tabs(
    dialog:           &AgentsDialog,
    default_tool:     AiTool,
    filter_installed: bool,
) -> (Vec<AiTool>, AiTool) {
    let mut tools: Vec<AiTool> = AiTool::all();
    tools.sort_by_key(|&t| t != default_tool);
    if filter_installed {
        let installed: Vec<AiTool> = tools.iter().copied().filter(|t| t.on_path()).collect();
        if !installed.is_empty() {
            tools = installed;
        }
    }
    let active = if tools.contains(&dialog.model_tool) {
        dialog.model_tool
    } else {
        tools.first().copied().unwrap_or(default_tool)
    };
    (tools, active)
}

/// The Agents dialog's focus ring, in visual (Tab) order. Must mirror exactly
/// what [`overlay`] renders — the tab switcher first, then whichever tab's
/// controls are showing.
pub fn focus_targets(
    dialog:           &AgentsDialog,
    sessions:         &[Session],
    default_tool:     AiTool,
    filter_installed: bool,
) -> Vec<AgentsFocus> {
    // While the Change Model card is up it is a modal over the list and captures
    // the ring entirely — not even the tab switcher behind it — so Tab cycles
    // through just that pane's models and Cancel.
    if matches!(dialog.tab, AgentsTab::Project | AgentsTab::All) {
        if let Some(id) = dialog.retargeting {
            let mut v = Vec::new();
            if let Some(p) = find_pane(sessions, id) {
                let tool = p.tool();
                for &m in tool.models() {
                    v.push(AgentsFocus::RetargetModel(id, tool, m.token));
                }
                v.push(AgentsFocus::RetargetCancel(id));
            }
            return v;
        }
    }

    let mut v = vec![AgentsFocus::TabNew, AgentsFocus::TabProject, AgentsFocus::TabAll];
    match dialog.tab {
        AgentsTab::New => {
            v.push(AgentsFocus::Name);
            v.push(AgentsFocus::BaseDir);
            v.push(AgentsFocus::BrowseDir);
            v.push(AgentsFocus::Refresh);
            let (tools, active) = model_tabs(dialog, default_tool, filter_installed);
            for t in tools {
                v.push(AgentsFocus::ToolTab(t));
            }
            v.push(AgentsFocus::AddTool);
            for &m in active.models() {
                v.push(AgentsFocus::Model(active, m.token));
                // The Research / Chat quick-start sits on the Claude model it runs.
                if active == AiTool::Claude {
                    match chat_kind_for_model(m) {
                        Some(AgentKind::Research) => v.push(AgentsFocus::Research),
                        Some(AgentKind::Chat)     => v.push(AgentsFocus::Chat),
                        _ => {}
                    }
                }
            }
            for &e in Effort::ALL {
                v.push(AgentsFocus::Effort(e));
            }
            v.push(AgentsFocus::NewAgent);
        }
        AgentsTab::Project | AgentsTab::All => {
            // Running agents in the view order the cards render. The Project tab
            // walks only the current project (the dialog's own session); the All
            // tab walks every project. (The Change Model modal is handled above,
            // before the tab stops.)
            let only_current = dialog.tab == AgentsTab::Project;
            for s in sessions {
                if only_current && s.id != dialog.session_id {
                    continue;
                }
                for p in &s.panes {
                    let id = p.id();
                    if dialog.confirming == Some(id) {
                        v.push(AgentsFocus::ConfirmStop(id));
                        v.push(AgentsFocus::ConfirmKeep(id));
                    } else {
                        v.push(AgentsFocus::ChangeModel(id));
                        if p.can_stop() {
                            v.push(AgentsFocus::PaneStop(id));
                        }
                    }
                }
            }
        }
    }
    v
}

/// Fixed height of the per-tab body area, so the card stays one size no matter
/// which tab is showing. Sized to the taller (New-agent) tab; on the New tab the
/// model list flexes to fill whatever the fixed controls around it leave.
const BODY_HEIGHT: f32 = 460.0;

// ── folder-tab geometry ───────────────────────────────────────────────────────
//
// The tab strip and the form are drawn as one "folder": the outline runs up and
// around the active tab, then down and around the form, leaving the seam under
// the active tab open so the tab reads as the front of the form. Iced's
// container border is all-four-sides only, so the outline itself is a stroked
// path on a canvas sitting behind the real (clickable) tab buttons and the form.
// Everything is laid out at fixed sizes so the canvas and the widgets line up to
// the pixel; the active tab's x-range is the only thing that moves when the tab
// changes.

/// Total width of the folder panel — the card's inner content width (card 460 −
/// 2×20 padding).
const PANEL_W: f32 = 420.0;
/// One tab button's width and height, and the gap between tabs. Sized so the
/// three tabs (New / this-project / All) fit the panel width: 3·132 + 2·8 = 412
/// ≤ PANEL_W (420).
const TAB_W:   f32 = 132.0;
const TAB_H:   f32 = 34.0;
const TAB_GAP: f32 = 8.0;
/// How far the stroked outline sits in from the canvas edge, so its 1.5px line
/// isn't clipped. The widgets are inset by the same amount.
const OUTLINE_INSET: f32 = 2.0;
/// Padding between the drawn form rectangle and the form's content.
const PANEL_PAD: f32 = 12.0;

/// Interior height of the drawn form rectangle (the body plus its padding).
const PANEL_H: f32 = BODY_HEIGHT + 2.0 * PANEL_PAD;
/// Full height of the folder block: outline inset, the tab row, and the form.
const FOLDER_H: f32 = 2.0 * OUTLINE_INSET + TAB_H + PANEL_H;

/// The stroked folder outline — the active tab's three sides joined to the form
/// rectangle, with the seam under the active tab left open. Drawn behind the tab
/// buttons and form; it owns no interaction.
struct FolderOutline {
    /// Index of the active tab (0 = New, 1 = this-project, 2 = All) — picks which
    /// tab the outline wraps, so it moves when the tab changes.
    active: usize,
    color:  Color,
}

impl canvas::Program<Message> for FolderOutline {
    type State = ();

    fn draw(
        &self,
        _state:   &Self::State,
        renderer: &iced::Renderer,
        _theme:   &Theme,
        bounds:   Rectangle,
        _cursor:  mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let tab_top      = OUTLINE_INSET;
        let seam_y       = OUTLINE_INSET + TAB_H;
        let panel_left   = OUTLINE_INSET;
        let panel_right  = PANEL_W - OUTLINE_INSET;
        let panel_bottom = FOLDER_H - OUTLINE_INSET;
        let active_left  = OUTLINE_INSET + self.active as f32 * (TAB_W + TAB_GAP);
        let active_right = active_left + TAB_W;

        let path = Path::new(|b| {
            // Up the active tab's left side, across its top, down its right side…
            b.move_to(Point::new(active_left,  seam_y));
            b.line_to(Point::new(active_left,  tab_top));
            b.line_to(Point::new(active_right, tab_top));
            b.line_to(Point::new(active_right, seam_y));
            // …along the form's top-right, down and around the form…
            b.line_to(Point::new(panel_right,  seam_y));
            b.line_to(Point::new(panel_right,  panel_bottom));
            b.line_to(Point::new(panel_left,   panel_bottom));
            b.line_to(Point::new(panel_left,   seam_y));
            // …and close() draws the form's top-left back to the tab, leaving the
            // run between active_left and active_right (under the tab) open.
            b.close();
        });

        let mut frame = Frame::new(renderer, bounds.size());
        frame.stroke(&path, Stroke::default().with_color(self.color).with_width(1.5));
        vec![frame.into_geometry()]
    }
}

/// Blank width reserved down the right of a scrolling list for its vertical
/// scrollbar. Iced paints the bar *over* the content, so without this the
/// rightmost control in a row sits underneath it. Same reasoning as
/// `ui::editor`'s `AGENT_SCROLLBAR_GUTTER` for horizontal bars:
/// `max(width, scroller) + 2·margin` (10px at iced's defaults) plus room to
/// breathe.
const SCROLLBAR_GUTTER: u16 = 14;

/// Widget id of the New-agent name field, so opening the dialog can drop the
/// caret into it (see `Message::AgentsDialogOpened`).
pub fn name_input_id() -> text_input::Id {
    text_input::Id::new("agent-name")
}

/// Widget id of the New-agent base-directory field, so the focus ring can put
/// the caret in it.
pub fn base_dir_input_id() -> text_input::Id {
    text_input::Id::new("agent-base-dir")
}

/// A small section caption — the 10px primary-tinted labels above each group.
fn caption<'a>(label: &'a str, colors: ThemeColors) -> Element<'a, Message> {
    text(label)
        .font(UI_FONT)
        .size(10)
        .style(move |_: &Theme| text::Style { color: Some(colors.primary) })
        .into()
}

/// Full-window overlay: dimmed backdrop with the centered dialog card.
/// Clicking the backdrop dismisses the dialog.
pub fn overlay<'a>(
    dialog:           &'a AgentsDialog,
    sessions:         &'a [Session],
    current_id:       usize,
    default_tool:     AiTool,
    filter_installed: bool,
    colors:           ThemeColors,
) -> Element<'a, Message> {
    // The control the keyboard focus ring points at — drives the focus outline.
    let targets = focus_targets(dialog, sessions, default_tool, filter_installed);
    let cur = targets.get(dialog.focus.min(targets.len().saturating_sub(1))).copied();

    // The base-directory field, checked against the dialog's project — `Err`
    // disables every start button and shows why beside the field's caption.
    let base_dir = sessions.iter()
        .find(|s| s.id == dialog.session_id)
        .map(|s| crate::app::resolve_agent_base_dir(&s.working_dir, &dialog.base_dir))
        .unwrap_or(Ok(None));

    let body = match dialog.tab {
        AgentsTab::New => new_tab(dialog, &base_dir, default_tool, filter_installed, cur, colors),
        AgentsTab::Project | AgentsTab::All => running_tab(dialog, sessions, current_id, cur, colors),
    };

    // The current project's name, for the "{project} Agents" tab label.
    let project_name = sessions.iter()
        .find(|s| s.id == current_id)
        .map(|s| s.name.as_str())
        .unwrap_or("Project");

    // The form, pinned to one height (the New tab, taller, sets the floor) and
    // padded in from the drawn outline so the two tabs produce the same size.
    let form = container(
        container(body).height(Length::Fixed(BODY_HEIGHT)).width(Length::Fill),
    )
    .padding(PANEL_PAD)
    .width(Length::Fixed(PANEL_W - 2.0 * OUTLINE_INSET))
    .height(Length::Fixed(PANEL_H));

    // Tab row + form, inset by the outline's margin so they sit inside the
    // stroked path drawn behind them.
    let content = container(
        Column::new()
            .spacing(0)
            .push(tab_bar(dialog, project_name, cur, colors))
            .push(form),
    )
    .padding(OUTLINE_INSET)
    .width(Length::Fixed(PANEL_W))
    .height(Length::Fixed(FOLDER_H));

    // The folder outline, drawn on a canvas behind the real controls: up around
    // the active tab, down around the form, open at the seam under the tab. It
    // owns no interaction, so clicks fall through to the buttons on top.
    let outline = canvas(FolderOutline {
        active: match dialog.tab { AgentsTab::New => 0, AgentsTab::Project => 1, AgentsTab::All => 2 },
        color:  colors.primary,
    })
    .width(Length::Fixed(PANEL_W))
    .height(Length::Fixed(FOLDER_H));

    let panel = iced::widget::stack![outline, content]
        .width(Length::Fixed(PANEL_W))
        .height(Length::Fixed(FOLDER_H));

    let card_body = Column::new()
        .spacing(12)
        .push(text("Agents").font(UI_FONT).size(16))
        .push(panel);

    let card = container(card_body)
        .padding(20)
        .width(Length::Fixed(460.0))
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(colors.surface)),
            border:     Border { color: colors.tertiary, width: 1.0, radius: 8.0.into() },
            text_color: Some(colors.text),
            ..Default::default()
        });

    let base = opaque(
        mouse_area(
            center(opaque(card)).style(|_theme: &Theme| container::Style {
                background: Some(Background::Color(Color { a: 0.55, ..Color::BLACK })),
                ..Default::default()
            }),
        )
        .on_press(Message::AgentsDialogClosed),
    );

    // Change Model floats as its own card over the list (running tabs only).
    if matches!(dialog.tab, AgentsTab::Project | AgentsTab::All) {
        if let Some(id) = dialog.retargeting {
            if let Some(p) = find_pane(sessions, id) {
                return iced::widget::stack![
                    base,
                    change_model_overlay(p, cur, colors),
                ]
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
            }
        }
    }

    base
}

/// The Change Model dialog — a card stacked on top of the Agents dialog showing
/// the picked pane's model list. Reuses the retarget messages: picking applies
/// immediately (see [`crate::app::Frms::apply_model_change`]) and clicking away
/// or Cancel closes it. Keyboard focus is owned by this card while it's up (see
/// the retargeting branch of [`focus_targets`]).
fn change_model_overlay<'a>(
    p:      &'a AgentPane,
    cur:    Option<AgentsFocus>,
    colors: ThemeColors,
) -> Element<'a, Message> {
    let id      = p.id();
    let name    = p.name().map(str::to_owned)
        .unwrap_or_else(|| p.kind().label().to_string());
    let tool    = p.tool();
    let current = p.model_choice();
    let note = if tool.switches_model_in_place() {
        "keeps the session"
    } else {
        "restarts the CLI"
    };

    let mut models = Column::new()
        .spacing(2)
        .padding(iced::Padding::default().right(SCROLLBAR_GUTTER));
    for &model in tool.models() {
        let selected = model == current;
        let mark = if selected { "✓" } else { "  " };
        models = models.push(crate::ui::focus::highlight(
            button(text(format!("{mark}  {}", model.label)).font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::AgentsDialogPaneModelPicked(id, tool, model))
                .width(Length::Fill)
                .padding(buttons::PADDING)
                .style(buttons::toggle(selected)),
            cur == Some(AgentsFocus::RetargetModel(id, tool, model.token)),
            colors,
        ));
    }

    let cancel = crate::ui::focus::highlight(
        button(text("Cancel").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::AgentsDialogRetargetCancelled)
            .padding([2, 10])
            .style(buttons::secondary),
        cur == Some(AgentsFocus::RetargetCancel(id)),
        colors,
    );

    let card_body = Column::new()
        .spacing(10)
        .push(text(format!("Change model — {name}")).font(UI_FONT).size(15))
        .push(
            text(format!("{} — {note}", tool.label()))
                .font(UI_FONT)
                .size(11)
                .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
        )
        .push(
            container(scrollable(models).height(Length::Shrink))
                .max_height(280.0)
                .width(Length::Fill)
                .padding(2)
                .style(move |_theme: &Theme| container::Style {
                    border: Border { color: colors.border, width: 1.0, radius: 6.0.into() },
                    ..Default::default()
                }),
        )
        .push(row![Space::with_width(Length::Fill), cancel].align_y(Alignment::Center));

    let card = container(card_body)
        .padding(16)
        .width(Length::Fixed(360.0))
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(colors.surface)),
            border:     Border { color: colors.tertiary, width: 1.0, radius: 8.0.into() },
            text_color: Some(colors.text),
            ..Default::default()
        });

    opaque(
        mouse_area(
            center(opaque(card)).style(|_theme: &Theme| container::Style {
                background: Some(Background::Color(Color { a: 0.2, ..Color::BLACK })),
                ..Default::default()
            }),
        )
        .on_press(Message::AgentsDialogRetargetCancelled),
    )
}

/// The three folder tabs across the top: the create form, the current project's
/// running agents ("{project} Agents"), and every project's agents ("All
/// Agents"). The active one is drawn open into the form by the [`FolderOutline`]
/// behind it; here the buttons just carry the fill, label, and click. Fixed-size
/// so they line up with that outline.
fn tab_bar<'a>(
    dialog:       &AgentsDialog,
    project_name: &str,
    cur:          Option<AgentsFocus>,
    colors:       ThemeColors,
) -> Element<'a, Message> {
    let tab = |label: String, this: AgentsTab, focused: bool| -> Element<'a, Message> {
        let active = dialog.tab == this;
        button(
            container(text(label).font(UI_FONT).size(buttons::TEXT_SIZE))
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .on_press(Message::AgentsDialogTabSelected(this))
        .width(Length::Fixed(TAB_W))
        .height(Length::Fixed(TAB_H))
        .padding(0)
        .style(folder_tab_style(active, focused, colors))
        .into()
    };

    // Keep "{project} Agents" within the tab width — a long project name is
    // trimmed so the word "Agents" always shows.
    let project_label = format!("{} Agents", truncate_name(project_name, 10));

    Row::new()
        .spacing(TAB_GAP)
        .push(tab("New agent".to_string(), AgentsTab::New, cur == Some(AgentsFocus::TabNew)))
        .push(tab(project_label, AgentsTab::Project, cur == Some(AgentsFocus::TabProject)))
        .push(tab("All Agents".to_string(), AgentsTab::All, cur == Some(AgentsFocus::TabAll)))
        .into()
}

/// Trim a name to `max` characters, adding an ellipsis when it was cut, so a
/// long project name still fits a fixed-width tab.
fn truncate_name(name: &str, max: usize) -> String {
    if name.chars().count() <= max {
        name.to_string()
    } else {
        let kept: String = name.chars().take(max.saturating_sub(1)).collect();
        format!("{kept}…")
    }
}

/// A folder tab's fill. The active tab wears the form's own background so it
/// merges into the panel the outline joins it to; an inactive tab is a touch
/// darker and recedes. The ring-focused tab takes a primary-tinted label — a
/// cue that doesn't change the tab's size, so nothing shifts under the outline.
fn folder_tab_style(
    active:  bool,
    focused: bool,
    colors:  ThemeColors,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let base = if active {
            colors.surface
        } else {
            // A step darker than the surface so a background tab reads as behind.
            Color { r: colors.surface.r * 0.82, g: colors.surface.g * 0.82, b: colors.surface.b * 0.82, a: 1.0 }
        };
        // Inactive tabs lift slightly under the pointer; the active tab is
        // already "open", so it stays put.
        let bg = match status {
            button::Status::Hovered if !active =>
                Color { r: base.r * 1.12, g: base.g * 1.12, b: base.b * 1.12, a: 1.0 },
            _ => base,
        };
        let text_color = if focused {
            colors.primary
        } else if active {
            colors.text
        } else {
            colors.secondary
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            // Only the top corners round; the bottom meets the form flush. The
            // outline (not this fill) draws the visible edge.
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: iced::border::Radius {
                    top_left: 6.0, top_right: 6.0, bottom_right: 0.0, bottom_left: 0.0,
                },
            },
            shadow: iced::Shadow::default(),
        }
    }
}

// ── New-agent tab ─────────────────────────────────────────────────────────────

/// The create form, top to bottom: the name field, the agent/model selector,
/// the reasoning-effort picker, and the "New agent" button. The Research / Chat
/// chat modes are started from beside their models in the selector, not from a
/// row of their own.
fn new_tab<'a>(
    dialog:           &'a AgentsDialog,
    base_dir:         &Result<Option<std::path::PathBuf>, String>,
    default_tool:     AiTool,
    filter_installed: bool,
    cur:              Option<AgentsFocus>,
    colors:           ThemeColors,
) -> Element<'a, Message> {
    // Nothing can start while the base directory is invalid — treat it as "no
    // model picked" for the Build buttons, and gate Research / Chat below.
    let dir_ok = base_dir.is_ok();
    let picked = dialog.choice.filter(|_| dir_ok);
    // Only a name with something in it travels — a field of spaces is no name,
    // and `Session::add_agent` would drop it anyway.
    let typed = (!dialog.name.trim().is_empty()).then(|| dialog.name.trim().to_string());

    // Enter in the field starts a Build agent, but only once a model is picked
    // — otherwise the same press that names the agent would silently do nothing.
    let mut name_field = text_input("Name this agent (optional)", &dialog.name)
        .id(name_input_id())
        .on_input(Message::AgentsDialogNameEdited)
        .font(UI_FONT)
        .size(buttons::TEXT_SIZE)
        .padding(buttons::PADDING)
        .width(Length::Fill);
    if let Some((tool, model)) = picked {
        name_field = name_field.on_submit(
            Message::AgentAdded(AgentKind::Build, tool, model, dialog.effort, typed.clone()),
        );
    }

    let mut new_build = button(text("Add").font(UI_FONT).size(buttons::TEXT_SIZE))
        .padding(buttons::PADDING)
        .style(buttons::primary);
    if let Some((tool, model)) = picked {
        new_build = new_build
            .on_press(Message::AgentAdded(AgentKind::Build, tool, model, dialog.effort, typed.clone()));
    }

    Column::new()
        .spacing(12)
        .height(Length::Fill)
        .push(caption("NAME", colors))
        .push(name_field)
        .push(base_dir_row(dialog, base_dir, picked.map(|(t, m)| (t, m, typed.clone())), cur, colors))
        .push(model_header_row(dialog, cur, colors))
        // The model list takes up the slack, so the fixed controls below it stay
        // put and the card is the same height whichever tab is showing.
        .push(model_list(dialog, dialog.choice, dir_ok, default_tool, filter_installed, cur, colors))
        .push(effort_row(dialog.effort, cur, colors))
        .push(
            row![
                Space::with_width(Length::Fill),
                crate::ui::focus::highlight(new_build, cur == Some(AgentsFocus::NewAgent), colors),
            ]
            .align_y(Alignment::Center),
        )
        .into()
}

/// The optional base-directory picker: a field (relative to the project root,
/// or an absolute path anywhere) and a Browse… button that opens the folder
/// picker at the project. The caption carries the field's status — where the
/// agent will run, or why the path can't be used — inline so nothing below shifts.
fn base_dir_row<'a>(
    dialog:   &'a AgentsDialog,
    base_dir: &Result<Option<std::path::PathBuf>, String>,
    submit:   Option<(AiTool, ToolModel, Option<String>)>,
    cur:      Option<AgentsFocus>,
    colors:   ThemeColors,
) -> Element<'a, Message> {
    let (status, color) = match base_dir {
        Ok(None)      => ("project root".to_string(), colors.secondary),
        Ok(Some(rel)) => (format!("runs in {}", rel.display()), colors.secondary),
        Err(why)      => (why.clone(), Color::from_rgb8(239, 68, 68)),
    };
    let title = row![
        caption("BASE DIRECTORY", colors),
        text(format!("— {status}"))
            .font(UI_FONT)
            .size(10)
            .style(move |_: &Theme| text::Style { color: Some(color) }),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    let mut field = text_input("Project root (optional folder, any path)", &dialog.base_dir)
        .id(base_dir_input_id())
        .on_input(Message::AgentsDialogBaseDirEdited)
        .font(UI_FONT)
        .size(buttons::TEXT_SIZE)
        .padding(buttons::PADDING)
        .width(Length::Fill);
    // Enter here starts the agent too, like the name field.
    if let Some((tool, model, name)) = submit {
        field = field.on_submit(Message::AgentAdded(AgentKind::Build, tool, model, dialog.effort, name));
    }

    let browse = crate::ui::focus::highlight(
        crate::ui::with_tip(
            button(text("Browse…").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::AgentsDialogBaseDirBrowse)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            "Choose a folder for this agent to work in",
        ),
        cur == Some(AgentsFocus::BrowseDir),
        colors,
    );

    Column::new()
        .spacing(6)
        .push(title)
        .push(
            row![
                // Like the name field, the native caret marks focus here.
                field,
                browse,
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .into()
}

/// The reasoning-effort selector — one toggle per [`Effort`] level, lighting the
/// picked one. Claude-only (the feature the levels map to is `claude --effort`),
/// so a new agent started on another tool simply ignores the choice.
fn effort_row<'a>(
    effort: Effort,
    cur:    Option<AgentsFocus>,
    colors: ThemeColors,
) -> Element<'a, Message> {
    let mut levels = Row::new().spacing(4).align_y(Alignment::Center);
    for &level in Effort::ALL {
        let on = level == effort;
        levels = levels.push(crate::ui::focus::highlight(
            button(text(level.label()).font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::AgentsDialogEffortPicked(level))
                .padding([2, 8])
                .style(buttons::toggle(on)),
            cur == Some(AgentsFocus::Effort(level)),
            colors,
        ));
    }
    Column::new()
        .spacing(6)
        .push(caption("EFFORT", colors))
        .push(levels)
        .into()
}

/// The "AGENT / MODEL" header, with a Refresh button that requeries Claude's
/// live model list from the API (see [`crate::models`]) so a newly-shipped model
/// appears in the picker below without restarting frms. The last requery's
/// result — a count or a short failure reason — sits inline after the title.
/// Devin/Windsurf and Gemini have no models endpoint, so Refresh only touches the
/// Claude list.
fn model_header_row<'a>(
    dialog: &'a AgentsDialog,
    cur:    Option<AgentsFocus>,
    colors: ThemeColors,
) -> Element<'a, Message> {
    // The title, with the last requery's result right beside it — "AGENT / MODEL
    // — Loaded 10 Claude models" — so the status reads as part of the heading
    // rather than a line of its own that would shift everything below it.
    let mut title = row![caption("AGENT / MODEL", colors)]
        .spacing(4)
        .align_y(Alignment::Center);
    if let Some(status) = &dialog.models_status {
        title = title.push(
            text(format!("— {status}"))
                .font(UI_FONT)
                .size(10)
                .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
        );
    }

    // No arrow glyph on the button: ICON_FONT lacks the Arrows block and UI_FONT
    // is Latin-only, so "↻" would tofu — plain text is safe in either.
    let mut refresh = button(
        text(if dialog.refreshing { "Refreshing…" } else { "Refresh Models" })
            .font(UI_FONT)
            .size(buttons::TEXT_SIZE),
    )
    .padding([2, 8])
    .style(buttons::secondary);
    if !dialog.refreshing {
        refresh = refresh.on_press(Message::AgentsDialogRefreshModels);
    }

    row![
        title,
        Space::with_width(Length::Fill),
        crate::ui::focus::highlight(
            crate::ui::with_tip(refresh, "Requery Claude's available models from the API"),
            cur == Some(AgentsFocus::Refresh),
            colors,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

/// The models on offer for a new agent, tabbed by tool. A row of tool tabs sits
/// on top and only the active tool's models show below. The user's default tool
/// leads the tabs so its models are nearest to hand, and `filter_installed`
/// hides tools that aren't on `PATH`. On the Claude tab, the Research and Chat
/// quick-start buttons sit beside the model each one runs on (Opus / Sonnet).
fn model_list<'a>(
    dialog:           &'a AgentsDialog,
    picked:           Option<(AiTool, ToolModel)>,
    dir_ok:           bool,
    default_tool:     AiTool,
    filter_installed: bool,
    cur:              Option<AgentsFocus>,
    colors:           ThemeColors,
) -> Element<'a, Message> {
    // Same tools/active the focus ring uses, so tabs and index never diverge.
    let (tools, active) = model_tabs(dialog, default_tool, filter_installed);
    let typed = (!dialog.name.trim().is_empty()).then(|| dialog.name.trim().to_string());
    let claude_default = *AiTool::Claude.default_model();

    // One tab per tool.
    let mut tabs = Row::new().spacing(4);
    for &tool in &tools {
        let on = tool == active;
        tabs = tabs.push(crate::ui::focus::highlight(
            button(text(tool.label()).font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::AgentsDialogModelToolSelected(tool))
                .padding(buttons::PADDING)
                .style(buttons::toggle(on)),
            cur == Some(AgentsFocus::ToolTab(tool)),
            colors,
        ));
    }
    // Add a user-defined CLI inline — it joins the tabs above on save.
    tabs = tabs.push(crate::ui::focus::highlight(
        button(text("+ Add tool").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::ToolDialogOpened(None))
            .padding(buttons::PADDING)
            .style(buttons::secondary),
        cur == Some(AgentsFocus::AddTool),
        colors,
    ));

    // Gutter matched to the lists elsewhere so edges line up, scrollbar or not.
    let mut list = Column::new()
        .spacing(2)
        .padding(iced::Padding::default().right(SCROLLBAR_GUTTER));
    for &model in active.models() {
        let selected = picked == Some((active, model));
        let mark  = if selected { "✓" } else { "  " };
        let model_btn = crate::ui::focus::highlight(
            button(text(format!("{mark}  {}", model.label)).font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::AgentsDialogModelPicked(active, model))
                .width(Length::Fill)
                .padding(buttons::PADDING)
                .style(buttons::toggle(selected)),
            cur == Some(AgentsFocus::Model(active, model.token)),
            colors,
        );

        let mut r = Row::new().spacing(6).align_y(Alignment::Center).push(model_btn);
        // Research / Chat start a native chat pane on this model (Claude only).
        if active == AiTool::Claude {
            if let Some(kind) = chat_kind_for_model(model) {
                let ring = match kind {
                    AgentKind::Research => AgentsFocus::Research,
                    _                   => AgentsFocus::Chat,
                };
                let mut start = button(text(kind.label()).font(UI_FONT).size(buttons::TEXT_SIZE))
                    .padding(buttons::PADDING)
                    .style(buttons::secondary);
                if dir_ok {
                    start = start.on_press(Message::AgentAdded(
                        kind, AiTool::Claude, claude_default, dialog.effort, typed.clone()));
                }
                r = r.push(crate::ui::focus::highlight(
                    crate::ui::with_tip(
                        start,
                        "Start a native Claude chat pane on this model",
                    ),
                    cur == Some(ring),
                    colors,
                ));
            }
        }
        list = list.push(r);
    }

    Column::new()
        .spacing(6)
        .height(Length::Fill)
        .push(tabs)
        .push(
            container(scrollable(list).height(Length::Fill))
                .height(Length::Fill)
                .width(Length::Fill)
                .padding(2)
                .style(move |_theme: &Theme| container::Style {
                    border: Border { color: colors.border, width: 1.0, radius: 6.0.into() },
                    ..Default::default()
                }),
        )
        .into()
}

// ── Running-agents tab ────────────────────────────────────────────────────────

/// The running-agents body. On the Project tab it lists only the current
/// project's agents (the tab names the project, so the rows need no card); on the
/// All tab it groups every project into one distinguished card each. Both fill
/// the dialog body (no short cap) so a crowded session stays legible. Change
/// model opens its own card (see [`change_model_overlay`]); Stop arms an inline
/// confirmation in the item.
fn running_tab<'a>(
    dialog:     &'a AgentsDialog,
    sessions:   &'a [Session],
    current_id: usize,
    cur:        Option<AgentsFocus>,
    colors:     ThemeColors,
) -> Element<'a, Message> {
    let body: Element<'a, Message> = if dialog.tab == AgentsTab::Project {
        // Just this project's agents — no per-project chrome; the tab is the title.
        let current = sessions.iter().find(|s| s.id == current_id);
        let panes = current.map(|s| s.panes.as_slice()).unwrap_or(&[]);
        if panes.is_empty() {
            return empty_note("No agents running in this project yet — start one from the New agent tab.");
        }
        let mut list = Column::new()
            .spacing(8)
            .padding(iced::Padding::default().right(SCROLLBAR_GUTTER));
        for (i, p) in panes.iter().enumerate() {
            list = list.push(agent_item(dialog, i, p, cur, colors));
        }
        list.into()
    } else {
        // Every project with running agents, one distinguished card each.
        let groups: Vec<&Session> = sessions.iter().filter(|s| !s.panes.is_empty()).collect();
        if groups.is_empty() {
            return empty_note("No agents running yet — start one from the New agent tab.");
        }
        let mut list = Column::new()
            .spacing(12)
            .padding(iced::Padding::default().right(SCROLLBAR_GUTTER));
        for s in groups {
            list = list.push(project_card(dialog, s, current_id, cur, colors));
        }
        list.into()
    };

    container(scrollable(body).height(Length::Fill))
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}

/// The centred "nothing here yet" note shared by both running tabs.
fn empty_note<'a>(msg: &'a str) -> Element<'a, Message> {
    container(text(msg).font(UI_FONT).size(12))
        .padding(8)
        .into()
}

/// Blend `a` toward `b` by `t` (0..1) at full opacity — used to lift an item a
/// step off the dialog's surface so it reads as its own tile.
fn blend(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.0,
    }
}

/// One project's card on the All tab, easy to tell apart: a thick accent edge
/// down the left (faked with an accent-filled outer container padded only on the
/// left, holding a surface inner — so nothing with a `Fill` height sits inside
/// the scrollable, which is what froze the old stripe) and the project name as a
/// heading. The dialog's own project takes the bright accent and a
/// "(this project)" tag; the rest take the quieter tertiary.
fn project_card<'a>(
    dialog:     &'a AgentsDialog,
    s:          &'a Session,
    current_id: usize,
    cur:        Option<AgentsFocus>,
    colors:     ThemeColors,
) -> Element<'a, Message> {
    let is_current = s.id == current_id;
    let accent = if is_current { colors.primary } else { colors.tertiary };

    // Heading: an accent chip, the project name, and the "(this project)" tag.
    let mut heading = row![
        container(Space::new(Length::Fixed(9.0), Length::Fixed(9.0)))
            .style(move |_: &Theme| container::Style {
                background: Some(Background::Color(accent)),
                border: Border { radius: 2.0.into(), ..Default::default() },
                ..Default::default()
            }),
        text(s.name.clone())
            .font(UI_FONT)
            .size(13)
            .style(move |_: &Theme| text::Style { color: Some(colors.text) }),
    ]
    .spacing(7)
    .align_y(Alignment::Center);
    if is_current {
        heading = heading.push(
            text("(this project)")
                .font(UI_FONT)
                .size(10)
                .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
        );
    }

    let mut items = Column::new().spacing(8);
    for (i, p) in s.panes.iter().enumerate() {
        items = items.push(agent_item(dialog, i, p, cur, colors));
    }

    // Inner surface content; the outer accent background shows through its
    // left-heavy padding as a thick left edge plus a thin frame.
    let inner = container(Column::new().spacing(8).push(heading).push(items))
        .padding(10)
        .width(Length::Fill)
        .style(move |_: &Theme| container::Style {
            background: Some(Background::Color(colors.surface)),
            border: Border { radius: 4.0.into(), ..Default::default() },
            ..Default::default()
        });

    container(inner)
        .padding(iced::Padding { left: 4.0, top: 1.0, right: 1.0, bottom: 1.0 })
        .width(Length::Fill)
        .style(move |_: &Theme| container::Style {
            background: Some(Background::Color(accent)),
            border: Border { radius: 6.0.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// A single running-agent item, styled as its own rounded, bordered tile: the
/// name on top, its tool/model beneath, then the actions (Change model, Stop)
/// right-aligned. Stopping swaps the actions for an inline confirmation. No
/// `Fill`-size child, so it lays out cleanly inside the scrollable.
fn agent_item<'a>(
    dialog: &'a AgentsDialog,
    index:  usize,
    p:      &'a AgentPane,
    cur:    Option<AgentsFocus>,
    colors: ThemeColors,
) -> Element<'a, Message> {
    let id = p.id();
    let name = p.name().map(str::to_owned)
        .unwrap_or_else(|| format!("{} {}", p.kind().label(), index + 1));

    // Build panes name their CLI; chat panes are Claude-only, so their kind
    // ("Research" / "Chat") already says everything the tool would.
    let mut detail = if p.kind().is_agentic() {
        format!("{} · {}", p.tool().label(), p.model_label())
    } else {
        p.model_label()
    };
    if let Some(dir) = p.base_dir() {
        detail.push_str(&format!(" · in {}", dir.display()));
    }
    if p.is_stopped() {
        detail.push_str(" · stopped");
    } else if p.is_pending() {
        detail.push_str(" · not started");
    }

    let name_line = text(name.clone())
        .font(UI_FONT)
        .size(buttons::TEXT_SIZE)
        .width(Length::Fill)
        .style(move |_: &Theme| text::Style { color: Some(colors.text) });
    let detail_line = text(detail)
        .font(UI_FONT)
        .size(10)
        .style(move |_: &Theme| text::Style { color: Some(colors.secondary) });

    // Bottom section: the actions, or — once Stop is pressed — an inline
    // confirmation, since stopping ends a live CLI and loses its context.
    let bottom: Element<'a, Message> = if dialog.confirming == Some(id) {
        let confirm = row![
            Space::with_width(Length::Fill),
            crate::ui::focus::highlight(
                button(text("Stop").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::AgentsDialogPaneStopped(id))
                    .padding([2, 10])
                    .style(buttons::danger),
                cur == Some(AgentsFocus::ConfirmStop(id)),
                colors,
            ),
            crate::ui::focus::highlight(
                button(text("Keep running").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::AgentsDialogPaneStopCancelled)
                    .padding([2, 10])
                    .style(buttons::secondary),
                cur == Some(AgentsFocus::ConfirmKeep(id)),
                colors,
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        Column::new()
            .spacing(6)
            .push(
                text("Stop this agent? The tab stays.")
                    .font(UI_FONT)
                    .size(buttons::TEXT_SIZE)
                    .style(move |_: &Theme| text::Style { color: Some(colors.secondary) }),
            )
            .push(confirm)
            .into()
    } else {
        let change = crate::ui::focus::highlight(
            crate::ui::with_tip(
                button(text("Change model").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::AgentsDialogRetargetOpened(id))
                    .padding([2, 8])
                    .style(buttons::secondary),
                "Switch this agent's model — the session is kept where the tool allows",
            ),
            cur == Some(AgentsFocus::ChangeModel(id)),
            colors,
        );
        let mut actions = row![Space::with_width(Length::Fill), change]
            .spacing(6)
            .align_y(Alignment::Center);
        // Only a running Build pane has a process to reclaim.
        if p.can_stop() {
            actions = actions.push(crate::ui::focus::highlight(
                crate::ui::with_tip(
                    button(text("Stop").font(UI_FONT).size(buttons::TEXT_SIZE))
                        .on_press(Message::AgentsDialogPaneStopRequested(id))
                        .padding([2, 8])
                        .style(buttons::secondary),
                    "Stop this agent's CLI — the tab stays, delete it with its own ✕",
                ),
                cur == Some(AgentsFocus::PaneStop(id)),
                colors,
            ));
        }
        actions.into()
    };

    let item_bg = blend(colors.surface, colors.text, 0.06);
    container(
        Column::new()
            .spacing(6)
            .push(name_line)
            .push(detail_line)
            .push(bottom),
    )
    .padding([8, 10])
    .width(Length::Fill)
    .style(move |_: &Theme| container::Style {
        background: Some(Background::Color(item_bg)),
        border: Border { color: colors.border, width: 1.0, radius: 6.0.into() },
        ..Default::default()
    })
    .into()
}

#[cfg(test)]
mod tests {
    use super::{chat_kind_for_model, focus_targets, AgentsFocus};
    use crate::agent::{AgentKind, AiTool, Effort};
    use crate::app::{AgentsDialog, AgentsTab};

    fn empty_dialog() -> AgentsDialog {
        AgentsDialog {
            session_id: 0,
            tab:        AgentsTab::New,
            choice:     None,
            model_tool: AiTool::Claude,
            confirming: None,
            retargeting: None,
            name:       String::new(),
            base_dir:   String::new(),
            effort:     Effort::default(),
            focus:      0,
            refreshing: false,
            models_status: None,
        }
    }

    #[test]
    fn new_tab_ring_has_tabs_then_the_create_form() {
        let d = empty_dialog();
        let t = focus_targets(&d, &[], AiTool::Claude, false);
        // The tab switcher leads, New first, then the two running views.
        assert_eq!(t[0], AgentsFocus::TabNew);
        assert_eq!(t[1], AgentsFocus::TabProject);
        assert_eq!(t[2], AgentsFocus::TabAll);
        // The New-agent form is all reachable: name, every effort, create.
        assert!(t.contains(&AgentsFocus::Name));
        for &e in Effort::ALL {
            assert!(t.contains(&AgentsFocus::Effort(e)), "effort {e:?} reachable");
        }
        assert!(t.contains(&AgentsFocus::NewAgent));
        // Research / Chat ride beside their Claude models, so they're in the ring.
        assert!(t.contains(&AgentsFocus::Research));
        assert!(t.contains(&AgentsFocus::Chat));
        // Name comes before effort comes before the create button.
        let name   = t.iter().position(|x| *x == AgentsFocus::Name).unwrap();
        let effort = t.iter().position(|x| matches!(x, AgentsFocus::Effort(_))).unwrap();
        let new    = t.iter().position(|x| *x == AgentsFocus::NewAgent).unwrap();
        assert!(name < effort && effort < new);
    }

    #[test]
    fn research_and_chat_sit_right_after_their_models() {
        let d = empty_dialog();
        let t = focus_targets(&d, &[], AiTool::Claude, false);
        // Research follows the Opus 4.8 row; Chat follows the Sonnet 4.6 row.
        let opus = t.iter().position(|x| *x == AgentsFocus::Model(AiTool::Claude, "opus-4-8")).unwrap();
        assert_eq!(t[opus + 1], AgentsFocus::Research);
        let sonnet = t.iter().position(|x| *x == AgentsFocus::Model(AiTool::Claude, "sonnet-4-6")).unwrap();
        assert_eq!(t[sonnet + 1], AgentsFocus::Chat);
    }

    #[test]
    fn chat_kinds_map_to_their_models() {
        let opus = *AiTool::Claude.model_by_token("opus-4-8").unwrap();
        assert_eq!(chat_kind_for_model(opus), Some(AgentKind::Research));
        let sonnet = *AiTool::Claude.model_by_token("sonnet-4-6").unwrap();
        assert_eq!(chat_kind_for_model(sonnet), Some(AgentKind::Chat));
        // The default "let the CLI choose" model maps to no chat mode. (Using
        // the default — always present — keeps this clear of the live-registry
        // swap another test performs.)
        assert_eq!(chat_kind_for_model(crate::agent::ToolModel::default()), None);
    }

    #[test]
    fn running_tab_ring_is_per_pane_controls_only() {
        let mut d = empty_dialog();
        d.tab = AgentsTab::All;
        let t = focus_targets(&d, &[], AiTool::Claude, false);
        // Tabs are always first; with no panes there is nothing else.
        assert_eq!(
            t,
            vec![AgentsFocus::TabNew, AgentsFocus::TabProject, AgentsFocus::TabAll],
        );
        // None of the New-agent controls leak into a running tab.
        assert!(!t.contains(&AgentsFocus::Name));
        assert!(!t.contains(&AgentsFocus::NewAgent));
    }
}
