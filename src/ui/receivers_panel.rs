//! Receivers plugin UI — a hierarchical TSR receiver inventory.
//!
//! Left column: a tree of containers (clients/locations) and the receivers
//! inside them, with controls to add/remove nodes. Right column: the selected
//! receiver's credential form plus Connect (interactive SSH) and Copy actions,
//! or — when a container is selected — its add/delete controls and the
//! database/CSV import flow. Mirrors the two-column shape of the Notes and
//! Terminals plugin bodies.
//!
//! Keyboard focus ring: [`RecvFocus`] enumerates every interactive control in
//! visual (Tab) order — the whole left tree first (column-major), then the right
//! detail pane's current mode. [`focus_targets`] builds that list, and the app
//! walks an index across it (see the `ReceiverFocus*` messages). The pick-lists
//! can't be key-opened in iced 0.13, so activating one cycles it to its next
//! option (see [`RecvFocus::activate`]); the embedded SSH terminal keeps its own
//! PTY focus and is not a ring stop.

use iced::{Alignment, Element, Length};
use iced::widget::{
    button, column, container, pick_list, row, scrollable, text, text_input, Column, Space,
};

use crate::app::Message;
use crate::db::TableRef;
use crate::fonts::{ICON_FONT, UI_FONT};
use crate::receivers::{
    node_sort_key, FieldMap, ImportFilterOp, ImportSource, MapField, ReceiversState,
};
use crate::ui::buttons;
use crate::ui::focus;
use crate::ui::plugin_panel::ReceiverCtx;
use crate::ui::terminal as terminal_ui;

/// Sentinel shown in mapping pick-lists for "no column mapped".
const NONE_OPTION: &str = "(none)";

// Widget ids for the ring's text fields — the ring focuses a field by id, so
// landing on one drops the caret straight in. One id per field; only one detail
// mode (and at most one import) is ever on screen, so fixed ids never collide.
const RECV_NAME_INPUT:  &str = "recv-name-input";
const RECV_HOST_INPUT:  &str = "recv-host-input";
const RECV_USER_INPUT:  &str = "recv-user-input";
const RECV_PASS_INPUT:  &str = "recv-pass-input";
const RECV_PORT_INPUT:  &str = "recv-port-input";
const RECV_CNAME_INPUT: &str = "recv-container-name-input";
const RECV_CSV_PATH_INPUT:     &str = "recv-csv-path-input";
const RECV_LIT_USER_INPUT:     &str = "recv-lit-user-input";
const RECV_LIT_PASS_INPUT:     &str = "recv-lit-pass-input";
const RECV_LIT_PORT_INPUT:     &str = "recv-lit-port-input";
const RECV_FILTER_VALUE_INPUT: &str = "recv-filter-value-input";

/// One stop on the Receivers tab's keyboard focus ring, in visual (Tab) order:
/// the whole left tree first (`AddRoot`, then each container's caret + name and,
/// when expanded, its children and receivers, depth-first), then the right
/// detail pane for the current selection. Receivers/containers are keyed by id
/// (stable across a re-sort); the import mapping stops are keyed by [`MapField`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RecvFocus {
    // ── left: the tree ──
    /// Hide / show the whole left tree (categories and devices).
    ToggleTree,
    AddRoot,
    ContainerCaret(u64),
    ContainerName(u64),
    Receiver(u64),

    // ── right: receiver detail ──
    RName,
    RHost,
    RUser,
    RPassword,
    RPasswordEye,
    RPort,
    RLocation,       // pick-list (cycles)
    RConnect,
    RCopy,
    RDelete,
    RToggleConnForm, // "Connection details" show / "Hide connection details"
    RSshReconnect,
    RSshClose,
    RSshDisconnect,

    // ── right: container detail ──
    CRename,
    CDelete,
    CAddReceiver,
    CAddSubLocation,
    CConnectAll,
    CDisconnectAll,
    CMoveSelf,       // pick-list (cycles)
    CMoveAll,        // pick-list (cycles)

    // ── right: import flow ──
    ImpDbStart,
    ImpCsvStart,
    ImpTable,        // pick-list (cycles)
    ImpCsvPath,
    ImpCsvLoad,
    MapCol(MapField),     // column pick-list for a field (cycles)
    MapLiteral(MapField), // literal value input (username/password/port only)
    FilterColumn,    // pick-list (cycles)
    FilterOp,        // pick-list (cycles)
    FilterValue,
    ImpConfirm,
    ImpCancel,
}

impl RecvFocus {
    /// The text-input id to focus when the ring lands here, or `None` for a
    /// button/pick-list (reached by blurring every field — see [`crate::ui::focus`]).
    pub fn text_input_id(&self) -> Option<text_input::Id> {
        use RecvFocus::*;
        let id = match self {
            RName      => RECV_NAME_INPUT,
            RHost      => RECV_HOST_INPUT,
            RUser      => RECV_USER_INPUT,
            RPassword  => RECV_PASS_INPUT,
            RPort      => RECV_PORT_INPUT,
            CRename    => RECV_CNAME_INPUT,
            ImpCsvPath => RECV_CSV_PATH_INPUT,
            MapLiteral(MapField::Username) => RECV_LIT_USER_INPUT,
            MapLiteral(MapField::Password) => RECV_LIT_PASS_INPUT,
            MapLiteral(MapField::Port)     => RECV_LIT_PORT_INPUT,
            FilterValue => RECV_FILTER_VALUE_INPUT,
            _ => return None,
        };
        Some(text_input::Id::new(id))
    }

    /// The message this stop activates on Enter/Space. Buttons map to their own
    /// `on_press` message; the pick-lists (which can't be key-opened) cycle to
    /// their next option; the text fields return `None` (they handle their own
    /// keys). `rs`/`db_tables` resolve the current selection and option lists.
    pub fn activate(&self, rs: &ReceiversState, db_tables: &[TableRef]) -> Option<Message> {
        use RecvFocus::*;
        match self {
            // tree
            ToggleTree         => Some(Message::ReceiverToggleTree),
            AddRoot            => Some(Message::ReceiverContainerAdd(None)),
            ContainerCaret(id) => Some(Message::ReceiverContainerToggle(*id)),
            ContainerName(id)  => Some(Message::ReceiverContainerSelect(*id)),
            Receiver(id)       => Some(Message::ReceiverSelect(*id)),

            // receiver-detail buttons
            RPasswordEye    => Some(Message::ReceiverTogglePasswordVisibility),
            RConnect        => rs.selected_receiver.map(Message::ReceiverConnect),
            RCopy           => Some(Message::ReceiverCopyPick),
            RDelete         => rs.selected_receiver.map(Message::ReceiverDelete),
            RToggleConnForm => Some(Message::ReceiverToggleConnectionForm),
            RSshReconnect   => rs.selected_receiver.map(Message::ReceiverConnect),
            RSshClose | RSshDisconnect => rs.selected_receiver.map(Message::ReceiverSshDisconnect),

            // container-detail buttons
            CDelete         => rs.selected_container.map(Message::ReceiverContainerDelete),
            CAddReceiver    => rs.selected_container.map(Message::ReceiverAdd),
            CAddSubLocation => rs.selected_container.map(|id| Message::ReceiverContainerAdd(Some(id))),
            CConnectAll     => rs.selected_container.map(Message::ReceiverConnectAll),
            CDisconnectAll  => rs.selected_container.map(Message::ReceiverDisconnectAll),

            // import buttons
            ImpDbStart  => Some(Message::ReceiverImportDbStart),
            ImpCsvStart => Some(Message::ReceiverImportCsvStart),
            ImpCsvLoad  => Some(Message::ReceiverImportCsvLoad),
            ImpConfirm  => rs.import.as_ref().filter(|d| d.is_ready())
                .map(|_| Message::ReceiverImportConfirm),
            ImpCancel   => Some(Message::ReceiverImportCancel),

            // pick-lists — cycle to the next option (iced can't key-open them)
            RLocation    => cycle_location(rs),
            CMoveSelf    => cycle_move_self(rs),
            CMoveAll     => cycle_move_all(rs),
            ImpTable     => cycle_table(rs, db_tables),
            MapCol(f)    => cycle_map_col(rs, *f),
            FilterColumn => cycle_filter_column(rs),
            FilterOp     => cycle_filter_op(rs),

            // text fields handle their own keys
            RName | RHost | RUser | RPassword | RPort | CRename
            | ImpCsvPath | MapLiteral(_) | FilterValue => None,
        }
    }
}

fn map_field_value(m: &FieldMap, f: MapField) -> Option<&String> {
    match f {
        MapField::Name     => m.name.as_ref(),
        MapField::Host     => m.host.as_ref(),
        MapField::Username => m.username.as_ref(),
        MapField::Password => m.password.as_ref(),
        MapField::Port     => m.port.as_ref(),
    }
}

fn cycle_location(rs: &ReceiversState) -> Option<Message> {
    let id = rs.selected_receiver?;
    let cur = rs.receiver_by_id(id)?.container;
    let options = rs.container_choices(None, false);
    if options.is_empty() { return None; }
    let pos = options.iter().position(|o| o.id == Some(cur)).unwrap_or(0);
    let next = &options[(pos + 1) % options.len()];
    Some(Message::ReceiverMoveTo(id, next.id.unwrap_or_default()))
}

fn cycle_move_self(rs: &ReceiversState) -> Option<Message> {
    let id = rs.selected_container?;
    let c  = rs.container_by_id(id)?;
    let options = rs.container_choices(Some(id), true);
    if options.is_empty() { return None; }
    let cur = rs.choice_for(c.parent);
    let pos = options.iter().position(|o| o.id == cur.id).unwrap_or(0);
    let next = &options[(pos + 1) % options.len()];
    Some(Message::ReceiverContainerMoveTo(id, next.id))
}

fn cycle_move_all(rs: &ReceiversState) -> Option<Message> {
    // The "move all" pick-list is a placeholder action with no stored selection,
    // so "next" is simply its first legal destination.
    let id = rs.selected_container?;
    let first = rs.container_choices(None, false)
        .into_iter()
        .find(|o| o.id != Some(id))?;
    Some(Message::ReceiverMoveAll(id, first.id.unwrap_or(id)))
}

fn cycle_table(rs: &ReceiversState, db_tables: &[TableRef]) -> Option<Message> {
    let draft = rs.import.as_ref()?;
    let keys: Vec<String> = db_tables.iter().map(|t| t.key()).collect();
    if keys.is_empty() { return None; }
    let next = match keys.iter().position(|k| *k == draft.origin) {
        Some(p) => &keys[(p + 1) % keys.len()],
        None    => &keys[0],
    };
    Some(Message::ReceiverImportTablePicked(next.clone()))
}

fn cycle_map_col(rs: &ReceiversState, field: MapField) -> Option<Message> {
    let draft = rs.import.as_ref()?;
    let mut options: Vec<String> = vec![NONE_OPTION.to_string()];
    options.extend(draft.columns.iter().cloned());
    let current = map_field_value(&draft.map, field)
        .cloned()
        .unwrap_or_else(|| NONE_OPTION.to_string());
    let pos  = options.iter().position(|o| *o == current).unwrap_or(0);
    let next = &options[(pos + 1) % options.len()];
    let col  = (next != NONE_OPTION).then(|| next.clone());
    Some(Message::ReceiverImportFieldMapped(field, col))
}

fn cycle_filter_column(rs: &ReceiversState) -> Option<Message> {
    let draft = rs.import.as_ref()?;
    let mut options: Vec<String> = vec![NONE_OPTION.to_string()];
    options.extend(draft.columns.iter().cloned());
    let current = draft.filter_column.clone().unwrap_or_else(|| NONE_OPTION.to_string());
    let pos  = options.iter().position(|o| *o == current).unwrap_or(0);
    let next = &options[(pos + 1) % options.len()];
    let col  = (next != NONE_OPTION).then(|| next.clone());
    Some(Message::ReceiverImportFilterColumn(col))
}

fn cycle_filter_op(rs: &ReceiversState) -> Option<Message> {
    let draft = rs.import.as_ref()?;
    let all = ImportFilterOp::ALL;
    let pos = all.iter().position(|o| *o == draft.filter_op).unwrap_or(0);
    Some(Message::ReceiverImportFilterOp(all[(pos + 1) % all.len()]))
}

// ── focus targets ────────────────────────────────────────────────────────────

/// The Receivers tab's focus ring in visual (Tab) order. Must mirror exactly
/// what [`view`] renders — the left tree, then the right detail pane for the
/// current selection and (when a container is selected) its import flow — or the
/// highlight and the index disagree.
pub fn focus_targets(ctx: &ReceiverCtx) -> Vec<RecvFocus> {
    let rs = ctx.state;
    // The hide/show toggle leads the ring so it's reachable even when the tree
    // is hidden; the tree's own stops follow only while it's shown.
    let mut v = vec![RecvFocus::ToggleTree];

    if !rs.tree_hidden {
        v.push(RecvFocus::AddRoot);
        let mut roots = rs.root_containers();
        roots.sort_by_key(|c| node_sort_key(&c.name));
        for c in roots {
            push_container_targets(&mut v, rs, c.id);
        }
    }

    if rs.selected_receiver.is_some() {
        receiver_detail_targets(&mut v, rs);
    } else if let Some(id) = rs.selected_container {
        container_detail_targets(&mut v, ctx, id);
    }

    v
}

fn push_container_targets(v: &mut Vec<RecvFocus>, rs: &ReceiversState, id: u64) {
    if rs.container_by_id(id).is_none() {
        return;
    }
    v.push(RecvFocus::ContainerCaret(id));
    v.push(RecvFocus::ContainerName(id));
    if !rs.is_expanded(id) {
        return;
    }
    let mut kids = rs.child_containers(id);
    kids.sort_by_key(|c| node_sort_key(&c.name));
    for kid in kids {
        push_container_targets(v, rs, kid.id);
    }
    let mut recvs = rs.receivers_in(id);
    recvs.sort_by_key(|r| node_sort_key(&r.name));
    for r in recvs {
        v.push(RecvFocus::Receiver(r.id));
    }
}

fn receiver_detail_targets(v: &mut Vec<RecvFocus>, rs: &ReceiversState) {
    let Some(id) = rs.selected_receiver else { return };
    let has_ssh   = rs.ssh.iter().any(|s| s.receiver == id);
    let collapsed = has_ssh && rs.connection_collapsed;

    if collapsed {
        v.push(RecvFocus::RToggleConnForm);
    } else {
        v.push(RecvFocus::RName);
        v.push(RecvFocus::RHost);
        v.push(RecvFocus::RUser);
        v.push(RecvFocus::RPassword);
        v.push(RecvFocus::RPasswordEye);
        v.push(RecvFocus::RPort);
        v.push(RecvFocus::RLocation);
        v.push(RecvFocus::RConnect);
        v.push(RecvFocus::RCopy);
        v.push(RecvFocus::RDelete);
        if has_ssh {
            v.push(RecvFocus::RToggleConnForm);
        }
    }

    if let Some(ssh) = rs.ssh.iter().find(|s| s.receiver == id) {
        if ssh.exited {
            v.push(RecvFocus::RSshReconnect);
            v.push(RecvFocus::RSshClose);
        } else {
            v.push(RecvFocus::RSshDisconnect);
        }
    }
}

fn container_detail_targets(v: &mut Vec<RecvFocus>, ctx: &ReceiverCtx, id: u64) {
    let rs = ctx.state;
    if rs.container_by_id(id).is_none() {
        return;
    }
    v.push(RecvFocus::CRename);
    v.push(RecvFocus::CDelete);
    v.push(RecvFocus::CAddReceiver);
    v.push(RecvFocus::CAddSubLocation);
    v.push(RecvFocus::CConnectAll);
    v.push(RecvFocus::CDisconnectAll);
    v.push(RecvFocus::CMoveSelf);
    if !rs.receivers_in(id).is_empty() {
        v.push(RecvFocus::CMoveAll);
    }
    import_section_targets(v, ctx);
}

fn import_section_targets(v: &mut Vec<RecvFocus>, ctx: &ReceiverCtx) {
    let Some(draft) = &ctx.state.import else {
        v.push(RecvFocus::ImpDbStart);
        v.push(RecvFocus::ImpCsvStart);
        return;
    };
    match draft.source {
        ImportSource::Database => v.push(RecvFocus::ImpTable),
        ImportSource::Csv => {
            v.push(RecvFocus::ImpCsvPath);
            v.push(RecvFocus::ImpCsvLoad);
        }
    }
    if !draft.columns.is_empty() {
        v.push(RecvFocus::MapCol(MapField::Name));
        v.push(RecvFocus::MapCol(MapField::Host));
        v.push(RecvFocus::MapCol(MapField::Username));
        v.push(RecvFocus::MapLiteral(MapField::Username));
        v.push(RecvFocus::MapCol(MapField::Password));
        v.push(RecvFocus::MapLiteral(MapField::Password));
        v.push(RecvFocus::MapCol(MapField::Port));
        v.push(RecvFocus::MapLiteral(MapField::Port));
        v.push(RecvFocus::FilterColumn);
        v.push(RecvFocus::FilterOp);
        v.push(RecvFocus::FilterValue);
        v.push(RecvFocus::ImpConfirm);
        v.push(RecvFocus::ImpCancel);
    } else {
        v.push(RecvFocus::ImpCancel);
    }
}

// ── view ─────────────────────────────────────────────────────────────────────

pub fn view<'a>(ctx: &ReceiverCtx<'a>, focus: Option<usize>) -> Element<'a, Message> {
    // Resolve the ring index to the stop it points at, so each control can light
    // exactly the one it owns.
    let targets = focus_targets(ctx);
    let cur: Option<RecvFocus> = focus.and_then(|i| targets.get(i).cloned());
    let cur = cur.as_ref();

    // The tree can be hidden to hand its width to the detail pane (and any live
    // SSH terminal); a thin strip keeps the reveal button reachable.
    let left: Element<'a, Message> = if ctx.state.tree_hidden {
        container(show_tree_button(cur))
            .height(Length::Fill)
            .into()
    } else {
        container(tree(ctx.state, cur))
            .width(Length::Fixed(200.0))
            .height(Length::Fill)
            .into()
    };

    row![
        left,
        container(detail(ctx, cur))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([0, 8]),
    ]
    .spacing(8)
    .height(Length::Fill)
    .into()
}

/// The thin strip shown in place of the tree when it's hidden — one button that
/// brings the list of categories and devices back.
fn show_tree_button<'a>(cur: Option<&RecvFocus>) -> Element<'a, Message> {
    focus::highlight_themed(
        crate::ui::with_tip(
            button(text("\u{2630}").font(ICON_FONT).size(buttons::TEXT_SIZE + 2)) // ☰
                .on_press(Message::ReceiverToggleTree)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            "Show categories & devices (Ctrl+Shift+I)",
        ),
        cur == Some(&RecvFocus::ToggleTree),
    )
}

// ── left: the tree ──────────────────────────────────────────────────────────

fn tree<'a>(rs: &'a ReceiversState, cur: Option<&RecvFocus>) -> Element<'a, Message> {
    let add_root = focus::highlight_themed_w(
        button(text("+ Client").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::ReceiverContainerAdd(None))
            .padding(buttons::PADDING)
            .style(buttons::primary)
            .width(Length::Fill),
        cur == Some(&RecvFocus::AddRoot),
        Length::Fill,
    );

    // ◂ collapses the tree, handing its width to the detail pane. Sits left of
    // "+ Client" to match the focus ring (the toggle leads, then AddRoot).
    let hide_btn = focus::highlight_themed(
        crate::ui::with_tip(
            button(text("\u{25C2}").font(ICON_FONT).size(buttons::TEXT_SIZE)) // ◂
                .on_press(Message::ReceiverToggleTree)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            "Hide categories & devices (Ctrl+Shift+I)",
        ),
        cur == Some(&RecvFocus::ToggleTree),
    );

    let mut rows: Vec<Element<'_, Message>> = Vec::new();
    // Clients first by leading number (ascending), then alphabetically.
    let mut roots = rs.root_containers();
    roots.sort_by_key(|c| node_sort_key(&c.name));
    for c in roots {
        push_container(&mut rows, rs, c.id, 0, cur);
    }
    if rows.is_empty() {
        rows.push(text("(no receivers yet)").size(11).into());
    }

    let list = Column::with_children(rows).spacing(2).width(Length::Fill);

    column![
        row![hide_btn, add_root]
            .spacing(4)
            .align_y(Alignment::Center),
        scrollable(list).height(Length::Fill),
    ]
    .spacing(6)
    .height(Length::Fill)
    .into()
}

/// Append a container row and, when expanded, its child containers and
/// receivers (depth-first). `depth` drives indentation.
fn push_container<'a>(
    out:   &mut Vec<Element<'a, Message>>,
    rs:    &'a ReceiversState,
    id:    u64,
    depth: u16,
    cur:   Option<&RecvFocus>,
) {
    let Some(c) = rs.container_by_id(id) else { return; };
    let expanded = rs.is_expanded(id);
    let selected = rs.selected_container == Some(id) && rs.selected_receiver.is_none();

    let caret = if expanded { "\u{25BE}" } else { "\u{25B8}" }; // ▾ / ▸
    // A roomy, fixed-size hit target — the bare glyph was painfully small to
    // click. Centered so the larger box still reads as a tidy chevron.
    let caret_btn = focus::highlight_themed(
        button(
            container(text(caret).font(ICON_FONT).size(buttons::TEXT_SIZE + 4))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
        )
            .on_press(Message::ReceiverContainerToggle(id))
            .width(Length::Fixed(28.0))
            .height(Length::Fixed(28.0))
            .padding(0)
            .style(buttons::secondary),
        cur == Some(&RecvFocus::ContainerCaret(id)),
    );
    // 🗁 open folder for an expanded container, 🗀 closed for collapsed.
    let folder = if expanded { "\u{1F5C1}" } else { "\u{1F5C0}" };
    let name_btn = focus::highlight_themed_w(
        button(
            row![
                text(folder).font(ICON_FONT).size(buttons::TEXT_SIZE),
                text(c.name.clone()).font(UI_FONT).size(buttons::TEXT_SIZE),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
            .on_press(Message::ReceiverContainerSelect(id))
            .padding(buttons::PADDING)
            .style(buttons::toggle(selected))
            .width(Length::Fill),
        cur == Some(&RecvFocus::ContainerName(id)),
        Length::Fill,
    );

    out.push(
        row![
            Space::with_width(Length::Fixed(depth as f32 * 12.0)),
            caret_btn,
            name_btn,
        ]
        .spacing(2)
        .align_y(Alignment::Center)
        .into(),
    );

    if !expanded {
        return;
    }

    // Child containers first, then receivers — same numeric-aware ordering.
    let mut kids = rs.child_containers(id);
    kids.sort_by_key(|c| node_sort_key(&c.name));
    for kid in kids {
        push_container(out, rs, kid.id, depth + 1, cur);
    }
    let mut recvs = rs.receivers_in(id);
    recvs.sort_by_key(|r| node_sort_key(&r.name));
    for r in recvs {
        let selected = rs.selected_receiver == Some(r.id);
        // A ● at the end of the row flags this receiver's SSH state: green when
        // a session is live, amber when one exists but its ssh process exited
        // (still shown so the failure output stays readable). No dot when there
        // is no session. Colors mirror the detail pane's connected/disconnected
        // labels; the glyph comes from ICON_FONT (UI_FONT is Latin-only).
        let mut content = row![
            // 🖧 networked-device glyph stands in for a receiver.
            text("\u{1F5A7}").font(ICON_FONT).size(buttons::TEXT_SIZE),
            text(r.name.clone()).font(UI_FONT).size(buttons::TEXT_SIZE),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        if let Some(ssh) = rs.ssh.iter().find(|s| s.receiver == r.id) {
            let dot = if ssh.exited {
                iced::Color::from_rgb8(210, 140, 110)
            } else {
                iced::Color::from_rgb8(120, 200, 120)
            };
            content = content
                .push(Space::with_width(Length::Fill))
                .push(
                    text("\u{25CF}") // ●
                        .font(ICON_FONT)
                        .size(buttons::TEXT_SIZE)
                        .color(dot),
                );
        }
        out.push(
            row![
                Space::with_width(Length::Fixed((depth + 1) as f32 * 12.0 + 8.0)),
                focus::highlight_themed_w(
                    button(content)
                        .on_press(Message::ReceiverSelect(r.id))
                        .padding(buttons::PADDING)
                        .style(buttons::toggle(selected))
                        .width(Length::Fill),
                    cur == Some(&RecvFocus::Receiver(r.id)),
                    Length::Fill,
                ),
            ]
            .spacing(2)
            .align_y(Alignment::Center)
            .into(),
        );
    }
}

// ── right: detail pane ──────────────────────────────────────────────────────

fn detail<'a>(ctx: &ReceiverCtx<'a>, cur: Option<&RecvFocus>) -> Element<'a, Message> {
    let rs = ctx.state;
    let body: Element<'a, Message> = if rs.selected_receiver.is_some() {
        receiver_detail(ctx, cur)
    } else if let Some(id) = rs.selected_container {
        container_detail(ctx, id, cur)
    } else {
        container(
            text("Select a client/location to add receivers, or a receiver to edit it.")
                .size(12),
        )
        .padding(16)
        .into()
    };

    match &rs.status {
        Some(result) => {
            let (msg, ok) = match result {
                Ok(m)  => (m.clone(), true),
                Err(m) => (m.clone(), false),
            };
            let line = text(msg).size(11).color(if ok {
                iced::Color::from_rgb8(120, 200, 120)
            } else {
                iced::Color::from_rgb8(220, 120, 120)
            });
            column![body, line].spacing(6).height(Length::Fill).into()
        }
        None => body,
    }
}

fn container_detail<'a>(ctx: &ReceiverCtx<'a>, id: u64, cur: Option<&RecvFocus>) -> Element<'a, Message> {
    let rs = ctx.state;
    let Some(c) = rs.container_by_id(id) else {
        return text("Container not found.").size(12).into();
    };

    let header = row![
        focus::highlight_themed_w(
            text_input("Name", &c.name)
                .id(text_input::Id::new(RECV_CNAME_INPUT))
                .on_input(move |s| Message::ReceiverContainerRenamed(id, s))
                .size(14)
                .width(Length::Fill),
            cur == Some(&RecvFocus::CRename),
            Length::Fill,
        ),
        focus::highlight_themed(
            button(text("Delete").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::ReceiverContainerDelete(id))
                .padding(buttons::PADDING)
                .style(buttons::danger),
            cur == Some(&RecvFocus::CDelete),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let actions = row![
        focus::highlight_themed(
            button(text("+ Receiver").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::ReceiverAdd(id))
                .padding(buttons::PADDING)
                .style(buttons::primary),
            cur == Some(&RecvFocus::CAddReceiver),
        ),
        focus::highlight_themed(
            button(text("+ Sub-location").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::ReceiverContainerAdd(Some(id)))
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            cur == Some(&RecvFocus::CAddSubLocation),
        ),
    ]
    .spacing(6);

    // Bulk SSH over the whole branch (this container plus its sub-locations),
    // so "connect this client" is one click instead of one per receiver. Both
    // buttons are inert with nothing to act on, hence `on_press_maybe`.
    let under = rs.receivers_under(id);
    // An exited pane counts as connectable (Connect All retries it) *and* as
    // something to clear, so the two counts can overlap.
    let idle = under.iter().filter(|r| !rs.is_connected(r.id)).count();
    let live = under.iter()
        .filter(|r| rs.ssh.iter().any(|s| s.receiver == r.id))
        .count();
    let bulk_ssh = row![
        focus::highlight_themed(
            button(
                text(format!("Connect All ({idle})")).font(UI_FONT).size(buttons::TEXT_SIZE)
            )
                .on_press_maybe((idle > 0).then_some(Message::ReceiverConnectAll(id)))
                .padding(buttons::PADDING)
                .style(buttons::primary),
            cur == Some(&RecvFocus::CConnectAll),
        ),
        focus::highlight_themed(
            button(
                text(format!("Disconnect All ({live})")).font(UI_FONT).size(buttons::TEXT_SIZE)
            )
                .on_press_maybe((live > 0).then_some(Message::ReceiverDisconnectAll(id)))
                .padding(buttons::PADDING)
                .style(buttons::danger),
            cur == Some(&RecvFocus::CDisconnectAll),
        ),
    ]
    .spacing(6);

    // Reparent this container. Its own subtree is excluded (moving a branch
    // inside itself would detach it), and "(top level)" promotes it to a client.
    let move_self = row![
        text("Move to").size(12).width(Length::Fixed(90.0)),
        focus::highlight_themed_w(
            pick_list(
                rs.container_choices(Some(id), true),
                Some(rs.choice_for(c.parent)),
                move |choice| Message::ReceiverContainerMoveTo(id, choice.id),
            )
            .text_size(12)
            .width(Length::Fill),
            cur == Some(&RecvFocus::CMoveSelf),
            Length::Fill,
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut col = column![header, actions, bulk_ssh, move_self].spacing(12);

    // Bulk move: the common cleanup is receivers parked at a location's root
    // that belong in one of its sub-locations, so offer it only when this
    // container directly holds any.
    let held = rs.receivers_in(id).len();
    if held > 0 {
        col = col.push(
            row![
                text(format!(
                    "Move {held} receiver{} to",
                    if held == 1 { "" } else { "s" },
                ))
                .size(12)
                .width(Length::Fixed(150.0)),
                focus::highlight_themed_w(
                    pick_list(
                        rs.container_choices(None, false)
                            .into_iter()
                            .filter(|choice| choice.id != Some(id))
                            .collect::<Vec<_>>(),
                        // Always unselected: this is an action, not a stored field.
                        None::<crate::receivers::ContainerChoice>,
                        move |choice| Message::ReceiverMoveAll(id, choice.id.unwrap_or(id)),
                    )
                    .placeholder("pick a destination")
                    .text_size(12)
                    .width(Length::Fill),
                    cur == Some(&RecvFocus::CMoveAll),
                    Length::Fill,
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }

    col.push(import_section(ctx, cur))
        .height(Length::Fill)
        .into()
}

/// The DB/CSV import controls shown under a selected container.
fn import_section<'a>(ctx: &ReceiverCtx<'a>, cur: Option<&RecvFocus>) -> Element<'a, Message> {
    let rs = ctx.state;
    let Some(draft) = &rs.import else {
        // No import in progress — offer the two entry points.
        return column![
            text("Import receivers").size(13),
            row![
                focus::highlight_themed(
                    button(text("From database").font(UI_FONT).size(buttons::TEXT_SIZE))
                        .on_press(Message::ReceiverImportDbStart)
                        .padding(buttons::PADDING)
                        .style(buttons::secondary),
                    cur == Some(&RecvFocus::ImpDbStart),
                ),
                focus::highlight_themed(
                    button(text("From CSV").font(UI_FONT).size(buttons::TEXT_SIZE))
                        .on_press(Message::ReceiverImportCsvStart)
                        .padding(buttons::PADDING)
                        .style(buttons::secondary),
                    cur == Some(&RecvFocus::ImpCsvStart),
                ),
            ]
            .spacing(6),
            if ctx.db_connected {
                text("Database connected.").size(10)
                    .color(iced::Color::from_rgb8(120, 180, 120))
            } else {
                text("No database connected — open the Database tool to connect.")
                    .size(10)
                    .color(iced::Color::from_rgb8(180, 160, 120))
            },
        ]
        .spacing(8)
        .into();
    };

    // Source-specific picker (table list or CSV path) at the top.
    let source_row: Element<'a, Message> = match draft.source {
        ImportSource::Database => {
            let keys: Vec<String> = ctx.db_tables.iter().map(|t| t.key()).collect();
            let selected = if draft.origin.is_empty() { None } else { Some(draft.origin.clone()) };
            row![
                text("Table:").size(12).width(Length::Fixed(60.0)),
                focus::highlight_themed_w(
                    pick_list(keys, selected, Message::ReceiverImportTablePicked)
                        .placeholder("pick a table")
                        .text_size(12)
                        .width(Length::Fill),
                    cur == Some(&RecvFocus::ImpTable),
                    Length::Fill,
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        }
        ImportSource::Csv => row![
            text("File:").size(12).width(Length::Fixed(60.0)),
            focus::highlight_themed_w(
                text_input("/path/to/receivers.csv", &draft.csv_path)
                    .id(text_input::Id::new(RECV_CSV_PATH_INPUT))
                    .on_input(Message::ReceiverImportCsvPathEdited)
                    .size(12)
                    .width(Length::Fill),
                cur == Some(&RecvFocus::ImpCsvPath),
                Length::Fill,
            ),
            focus::highlight_themed(
                button(text("Load").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::ReceiverImportCsvLoad)
                    .padding(buttons::PADDING)
                    .style(buttons::secondary),
                cur == Some(&RecvFocus::ImpCsvLoad),
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into(),
    };

    let mut col = column![
        text("Import receivers").size(13),
        source_row,
    ]
    .spacing(8);

    if draft.loading {
        col = col.push(text("Loading columns…").size(11));
    }
    if let Some(err) = &draft.error {
        col = col.push(
            text(err.clone()).size(11).color(iced::Color::from_rgb8(220, 120, 120)),
        );
    }

    // Column mapping once the columns are known.
    if !draft.columns.is_empty() {
        // A pick-list of the available columns, prefixed with "(none)".
        let col_options = || {
            let mut opts: Vec<String> = vec![NONE_OPTION.to_string()];
            opts.extend(draft.columns.iter().cloned());
            opts
        };
        let selected_of = |current: &Option<String>| {
            Some(current.clone().unwrap_or_else(|| NONE_OPTION.to_string()))
        };

        // Name / Host: column mapping only.
        let map_row = |label: &'a str, field: MapField, current: &Option<String>| {
            row![
                text(label).size(12).width(Length::Fixed(90.0)),
                focus::highlight_themed_w(
                    pick_list(col_options(), selected_of(current), move |s| {
                        let col = if s == NONE_OPTION { None } else { Some(s) };
                        Message::ReceiverImportFieldMapped(field, col)
                    })
                    .text_size(12)
                    .width(Length::Fill),
                    cur == Some(&RecvFocus::MapCol(field)),
                    Length::Fill,
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        };

        // Username / Password / Port: a column OR a literal value typed once and
        // applied to every imported receiver (column wins when both are set).
        let lit_row = |label: &'a str, field: MapField, current: &Option<String>,
                       literal: &str, placeholder: &'a str, secure: bool, input_id: &'static str| {
            row![
                text(label).size(12).width(Length::Fixed(90.0)),
                focus::highlight_themed_w(
                    pick_list(col_options(), selected_of(current), move |s| {
                        let col = if s == NONE_OPTION { None } else { Some(s) };
                        Message::ReceiverImportFieldMapped(field, col)
                    })
                    .text_size(12)
                    .width(Length::Fill),
                    cur == Some(&RecvFocus::MapCol(field)),
                    Length::FillPortion(1),
                ),
                focus::highlight_themed_w(
                    text_input(placeholder, literal)
                        .id(text_input::Id::new(input_id))
                        .on_input(move |s| Message::ReceiverImportLiteralEdited(field, s))
                        .secure(secure)
                        .size(12)
                        .width(Length::Fill),
                    cur == Some(&RecvFocus::MapLiteral(field)),
                    Length::FillPortion(1),
                ),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        };

        col = col
            .push(text("Map columns (host required; or type a value to apply to all):").size(11))
            .push(map_row("Name", MapField::Name, &draft.map.name))
            .push(map_row("Host / URL", MapField::Host, &draft.map.host))
            .push(lit_row("Username", MapField::Username, &draft.map.username,
                          &draft.user_value, "value for all", false, RECV_LIT_USER_INPUT))
            .push(lit_row("Password", MapField::Password, &draft.map.password,
                          &draft.pass_value, "value for all", true, RECV_LIT_PASS_INPUT))
            .push(lit_row("Port", MapField::Port, &draft.map.port,
                          &draft.port_value, "22", false, RECV_LIT_PORT_INPUT));

        // Optional row filter: only import rows matching a column comparison.
        let mut filter_opts: Vec<String> = vec![NONE_OPTION.to_string()];
        filter_opts.extend(draft.columns.iter().cloned());
        let filter_sel = Some(draft.filter_column.clone().unwrap_or_else(|| NONE_OPTION.to_string()));
        let filter_row = row![
            text("Only where").size(12).width(Length::Fixed(90.0)),
            focus::highlight_themed_w(
                pick_list(filter_opts, filter_sel, |s| {
                    let col = if s == NONE_OPTION { None } else { Some(s) };
                    Message::ReceiverImportFilterColumn(col)
                })
                .placeholder("column")
                .text_size(12)
                .width(Length::Fill),
                cur == Some(&RecvFocus::FilterColumn),
                Length::FillPortion(2),
            ),
            focus::highlight_themed_w(
                pick_list(ImportFilterOp::ALL.to_vec(), Some(draft.filter_op),
                          Message::ReceiverImportFilterOp)
                    .text_size(12)
                    .width(Length::Fill),
                cur == Some(&RecvFocus::FilterOp),
                Length::FillPortion(2),
            ),
            focus::highlight_themed_w(
                text_input("value", &draft.filter_value)
                    .id(text_input::Id::new(RECV_FILTER_VALUE_INPUT))
                    .on_input(Message::ReceiverImportFilterValue)
                    .size(12)
                    .width(Length::Fill),
                cur == Some(&RecvFocus::FilterValue),
                Length::FillPortion(2),
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        col = col.push(filter_row);

        let confirm = focus::highlight_themed(
            button(text("Import").font(UI_FONT).size(buttons::TEXT_SIZE))
                .padding(buttons::PADDING)
                .style(buttons::primary)
                .on_press_maybe(draft.is_ready().then_some(Message::ReceiverImportConfirm)),
            cur == Some(&RecvFocus::ImpConfirm),
        );
        col = col.push(row![confirm, cancel_btn(cur)].spacing(6));
    } else {
        col = col.push(cancel_btn(cur));
    }

    scrollable(col).height(Length::Fill).into()
}

fn cancel_btn<'a>(cur: Option<&RecvFocus>) -> Element<'a, Message> {
    focus::highlight_themed(
        button(text("Cancel").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::ReceiverImportCancel)
            .padding(buttons::PADDING)
            .style(buttons::secondary),
        cur == Some(&RecvFocus::ImpCancel),
    )
}

fn receiver_detail<'a>(ctx: &ReceiverCtx<'a>, cur: Option<&RecvFocus>) -> Element<'a, Message> {
    let rs = ctx.state;
    let Some(id) = rs.selected_receiver else {
        return text("No receiver selected.").size(12).into();
    };

    let field = |label: &'a str, value: &str, secure: bool,
                 on_input: fn(String) -> Message,
                 target: RecvFocus, input_id: &'static str| {
        let input = text_input(label, value)
            .id(text_input::Id::new(input_id))
            .on_input(on_input)
            .secure(secure)
            .size(13)
            .width(Length::Fill);
        row![
            text(label).size(12).width(Length::Fixed(80.0)),
            focus::highlight_themed_w(input, cur == Some(&target), Length::Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
    };

    // Which container holds this receiver — changing the pick moves it there.
    let location = row![
        text("Location").size(12).width(Length::Fixed(80.0)),
        focus::highlight_themed_w(
            pick_list(
                rs.container_choices(None, false),
                rs.receiver_by_id(id).map(|r| rs.choice_for(Some(r.container))),
                move |choice| Message::ReceiverMoveTo(id, choice.id.unwrap_or_default()),
            )
            .placeholder("pick a location")
            .text_size(13)
            .width(Length::Fill),
            cur == Some(&RecvFocus::RLocation),
            Length::Fill,
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    // Password gets its own row so an eye toggle can sit beside the input:
    // masked by default, revealed as plain text while `show_password` is set.
    // 👁 reveals, 🔒 re-masks — both from ICON_FONT (UI_FONT is Latin-only).
    let eye_glyph = if rs.show_password { "\u{1F512}" } else { "\u{1F441}" };
    let password_row = row![
        text("Password").size(12).width(Length::Fixed(80.0)),
        focus::highlight_themed_w(
            text_input("Password", &rs.password_input)
                .id(text_input::Id::new(RECV_PASS_INPUT))
                .on_input(Message::ReceiverPasswordEdited)
                .secure(!rs.show_password)
                .size(13)
                .width(Length::Fill),
            cur == Some(&RecvFocus::RPassword),
            Length::Fill,
        ),
        focus::highlight_themed(
            button(text(eye_glyph).font(ICON_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::ReceiverTogglePasswordVisibility)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            cur == Some(&RecvFocus::RPasswordEye),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let form = column![
        field("Name",     &rs.name_input, false, Message::ReceiverNameEdited,
              RecvFocus::RName, RECV_NAME_INPUT),
        field("Host",     &rs.host_input, false, Message::ReceiverHostEdited,
              RecvFocus::RHost, RECV_HOST_INPUT),
        field("Username", &rs.user_input, false, Message::ReceiverUserEdited,
              RecvFocus::RUser, RECV_USER_INPUT),
        password_row,
        field("Port",     &rs.port_input, false, Message::ReceiverPortEdited,
              RecvFocus::RPort, RECV_PORT_INPUT),
        location,
    ]
    .spacing(6);

    // Opens a file picker to choose any local file to scp to this receiver.
    let copy_btn = focus::highlight_themed(
        button(text("Copy file…").font(UI_FONT).size(buttons::TEXT_SIZE))
            .padding(buttons::PADDING)
            .style(buttons::secondary)
            .on_press(Message::ReceiverCopyPick),
        cur == Some(&RecvFocus::RCopy),
    );

    let actions = row![
        focus::highlight_themed(
            button(text("Connect (SSH)").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::ReceiverConnect(id))
                .padding(buttons::PADDING)
                .style(buttons::primary),
            cur == Some(&RecvFocus::RConnect),
        ),
        copy_btn,
        focus::highlight_themed(
            button(text("Delete").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::ReceiverDelete(id))
                .padding(buttons::PADDING)
                .style(buttons::danger),
            cur == Some(&RecvFocus::RDelete),
        ),
    ]
    .spacing(6);

    // The credential form + connect actions can be collapsed once an SSH pane
    // is live, handing the reclaimed height to the terminal below.
    let has_ssh = rs.ssh.iter().any(|s| s.receiver == id);
    let collapsed = has_ssh && rs.connection_collapsed;

    let mut col = column![].spacing(12);
    if collapsed {
        col = col.push(focus::highlight_themed(
            button(
                // ▸ / ▾ come from ICON_FONT: Liberation Sans is Latin-only and
                // renders them as tofu boxes.
                row![
                    text("\u{25B8}").font(ICON_FONT).size(buttons::TEXT_SIZE),
                    text("Connection details").font(UI_FONT).size(buttons::TEXT_SIZE),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .on_press(Message::ReceiverToggleConnectionForm)
            .padding(buttons::PADDING)
            .style(buttons::secondary),
            cur == Some(&RecvFocus::RToggleConnForm),
        ));
    } else {
        col = col.push(form).push(actions);
        if has_ssh {
            col = col.push(focus::highlight_themed(
                button(
                    row![
                        text("\u{25BE}").font(ICON_FONT).size(buttons::TEXT_SIZE),
                        text("Hide connection details").font(UI_FONT).size(buttons::TEXT_SIZE),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::ReceiverToggleConnectionForm)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
                cur == Some(&RecvFocus::RToggleConnForm),
            ));
        }
    }

    // Embedded SSH terminal, shown under the receiver it belongs to. The pane
    // persists after the session ends so its final output stays readable.
    if let Some(ssh) = rs.ssh.iter().find(|s| s.receiver == id) {
        let status = if ssh.exited {
            text("disconnected").size(11).color(iced::Color::from_rgb8(210, 140, 110))
        } else {
            text("connected").size(11).color(iced::Color::from_rgb8(120, 200, 120))
        };
        // While live: Disconnect. After exit: Reconnect to retry + Close to
        // dismiss the dead pane.
        let mut header = row![
            text(format!("SSH: {}", ssh.name)).size(12),
            status,
            Space::with_width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if ssh.exited {
            header = header
                .push(focus::highlight_themed(
                    button(text("Reconnect").font(UI_FONT).size(buttons::TEXT_SIZE))
                        .on_press(Message::ReceiverConnect(id))
                        .padding(buttons::PADDING)
                        .style(buttons::primary),
                    cur == Some(&RecvFocus::RSshReconnect),
                ))
                .push(focus::highlight_themed(
                    button(text("Close").font(UI_FONT).size(buttons::TEXT_SIZE))
                        .on_press(Message::ReceiverSshDisconnect(id))
                        .padding(buttons::PADDING)
                        .style(buttons::secondary),
                    cur == Some(&RecvFocus::RSshClose),
                ));
        } else {
            header = header.push(focus::highlight_themed(
                button(text("Disconnect").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::ReceiverSshDisconnect(id))
                    .padding(buttons::PADDING)
                    .style(buttons::danger),
                cur == Some(&RecvFocus::RSshDisconnect),
            ));
        }

        let term = terminal_ui::view(terminal_ui::View {
            id:         ssh.id,
            grid:       ssh.pane.grid.clone(),
            master:     ssh.pane.master(),
            focused:    ssh.focused,
            is_shell:   true,
            font_scale: ctx.font_scale,
            selection:  ssh.pane.selection,
            transcript: false,
            find:       None,
        });
        col = col.push(header).push(
            container(term)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(container::bordered_box),
        );
    }

    col.height(Length::Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receivers::ReceiversState;
    use crate::theme::TerminalFontScale;

    fn ctx_for(rs: &ReceiversState) -> ReceiverCtx<'_> {
        ReceiverCtx {
            state:        rs,
            db_connected: false,
            db_tables:    &[],
            font_scale:   TerminalFontScale::default(),
        }
    }

    #[test]
    fn tree_then_receiver_detail_in_order() {
        let mut rs = ReceiversState::load_empty_for_test();
        let client = rs.add_container(None);
        let r = rs.add_receiver(client);   // selects the receiver
        let t = focus_targets(&ctx_for(&rs));
        // The hide/show toggle leads, then AddRoot, then the client's caret +
        // name, then its receiver row.
        assert_eq!(t[0], RecvFocus::ToggleTree);
        assert_eq!(t[1], RecvFocus::AddRoot);
        assert_eq!(t[2], RecvFocus::ContainerCaret(client));
        assert_eq!(t[3], RecvFocus::ContainerName(client));
        assert_eq!(t[4], RecvFocus::Receiver(r));
        // Receiver selected → its form leads the detail stops.
        assert_eq!(t[5], RecvFocus::RName);
        assert!(t.contains(&RecvFocus::RConnect));
        assert!(t.contains(&RecvFocus::RDelete));
        assert!(t.contains(&RecvFocus::RLocation));
    }

    #[test]
    fn hiding_the_tree_drops_its_stops_but_keeps_the_toggle_and_detail() {
        let mut rs = ReceiversState::load_empty_for_test();
        let client = rs.add_container(None);
        let _r = rs.add_receiver(client);   // selects the receiver
        rs.tree_hidden = true;
        let t = focus_targets(&ctx_for(&rs));
        // Toggle still leads so the tree can be brought back by keyboard…
        assert_eq!(t[0], RecvFocus::ToggleTree);
        // …but none of the tree's own stops are reachable while hidden…
        assert!(!t.contains(&RecvFocus::AddRoot));
        assert!(!t.iter().any(|f| matches!(f, RecvFocus::ContainerName(_))));
        assert!(!t.iter().any(|f| matches!(f, RecvFocus::Receiver(_))));
        // …and the detail pane is unaffected.
        assert!(t.contains(&RecvFocus::RName));
    }

    #[test]
    fn collapsed_container_hides_its_children() {
        let mut rs = ReceiversState::load_empty_for_test();
        let client = rs.add_container(None);
        let _r = rs.add_receiver(client);
        rs.expanded.remove(&client);            // collapse it
        rs.selected_receiver = None;
        rs.selected_container = Some(client);
        let t = focus_targets(&ctx_for(&rs));
        // Caret + name present, but no receiver row while collapsed.
        assert!(t.contains(&RecvFocus::ContainerName(client)));
        assert!(!t.iter().any(|f| matches!(f, RecvFocus::Receiver(_))));
        // Container detail leads with its rename/delete stops.
        assert!(t.contains(&RecvFocus::CRename));
        assert!(t.contains(&RecvFocus::CAddReceiver));
        // No import in progress → the two entry points, no mapping stops.
        assert!(t.contains(&RecvFocus::ImpDbStart));
        assert!(!t.iter().any(|f| matches!(f, RecvFocus::MapCol(_))));
    }

    #[test]
    fn import_mapping_stops_appear_once_columns_load() {
        let mut rs = ReceiversState::load_empty_for_test();
        let client = rs.add_container(None);
        rs.selected_receiver = None;
        rs.selected_container = Some(client);
        rs.begin_csv_import(client);
        rs.set_import_columns(vec!["host".into(), "name".into()]);
        let t = focus_targets(&ctx_for(&rs));
        for want in [
            RecvFocus::ImpCsvPath,
            RecvFocus::MapCol(MapField::Host),
            RecvFocus::MapLiteral(MapField::Username),
            RecvFocus::FilterColumn,
            RecvFocus::FilterOp,
            RecvFocus::FilterValue,
            RecvFocus::ImpConfirm,
            RecvFocus::ImpCancel,
        ] {
            assert!(t.contains(&want), "missing {want:?}");
        }
    }
}
