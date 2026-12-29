//! Database plugin body — rendered inside the right-side plugin panel.

use iced::widget::{
    button, checkbox, column, combo_box, container, mouse_area, pick_list, row, scrollable, text,
    text_editor, text_input, Column, Row, Space,
};
use iced::keyboard;
use iced::{Alignment, Background, Border, Color, Element, Font, Length, Theme};

use crate::app::Message;
use crate::cloud_sql::ProxyState;
use crate::db::{CopyFormat, DbEngine, QueryResult, RoutineRef};
use crate::db_panel::{ColRef, ConnState, DbPanel, Filter, FilterOp};
use crate::fonts::{ICON_FONT, UI_FONT};
use crate::theme::ThemeColors;
use crate::ui::buttons;
use crate::ui::focus;

pub const FIELD_HOST:     &str = "db-host";
pub const FIELD_PORT:     &str = "db-port";
pub const FIELD_DATABASE: &str = "db-database";
pub const FIELD_USER:     &str = "db-user";
pub const FIELD_PASSWORD: &str = "db-password";

// Ring-focusable text inputs (the combo_boxes and the SQL editor can't be
// focused by id in iced 0.13, so they stay on the panel's native focus_next Tab).
pub const FIELD_OBJECT_FILTER: &str = "db-object-filter";
pub const FIELD_LIMIT:         &str = "db-limit";
fn filter_value_id(i: usize) -> String { format!("db-filter-value-{i}") }

/// One stop on the DB panel's keyboard focus ring. Covers every control the ring
/// can drive — buttons, pick-lists (cycled on Enter, since iced can't key-open
/// them), toggle buttons, and the plain text inputs that take an id. The 7 history
/// `combo_box`es (host/port/database/user, proxy project/region/instance) and the
/// SQL `text_editor` are deliberately NOT stops: iced 0.13 can't focus them by id,
/// and the panel's existing `focus_next` Tab already walks them. The results grid's
/// per-row / per-cell copy buttons aren't stops either — a ring over an unbounded
/// data grid is an anti-pattern (click them, or Copy all).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DbFocus {
    // ── connection section ──
    FormToggle,
    Reset,
    UseProxy,
    ProxyToggle,
    ProxyAction,
    ProxyCredsPick,
    ProxyCredsClear,
    ProxyInstall,
    Engine,         // pick-list (cycles)
    Password,       // text input
    Connect,
    Disconnect,
    // ── builder toggle ──
    Row1Toggle,
    ModeBuilder,
    ModeSql,
    // ── sql mode ──
    SqlRun,
    // ── tables column ──
    TablesSearch,   // text input
    TablesGroup,
    Table(String),
    JoinLeftTable(String),  // pick-list (cycles), keyed by joined table key
    JoinLeftCol(String),    // pick-list (cycles)
    JoinRightCol(String),   // pick-list (cycles)
    ObjectsGroup,
    Routine(String),
    // ── fields column ──
    FieldsAll,
    Column(String, String), // (table_key, column)
    // ── filters column ──
    FilterAdd,
    FilterConj(usize),
    FilterRemove(usize),
    FilterColumn(usize),    // pick-list (cycles)
    FilterOp(usize),        // pick-list (cycles)
    FilterValue(usize),     // text input
    Limit,                  // text input
    // ── group-by column ──
    GroupColumn(String, String),
    // ── query column ──
    QueryRun,
    QueryClear,
    SelectedFieldRemove(usize),
    // ── results ──
    RoutineClose,
    ResultsFormat,          // pick-list (cycles)
    CopyAll,
    Refresh,
}

impl DbFocus {
    /// The text-input id to focus when the ring lands here, or `None` for a
    /// button/pick-list (reached by blurring every field — see [`crate::ui::focus`]).
    pub fn text_input_id(&self) -> Option<text_input::Id> {
        match self {
            DbFocus::Password       => Some(text_input::Id::new(FIELD_PASSWORD)),
            DbFocus::TablesSearch   => Some(text_input::Id::new(FIELD_OBJECT_FILTER)),
            DbFocus::Limit          => Some(text_input::Id::new(FIELD_LIMIT)),
            DbFocus::FilterValue(i) => Some(text_input::Id::new(filter_value_id(*i))),
            _ => None,
        }
    }

    /// The message this stop activates on Enter/Space. Buttons map to their own
    /// `on_press`; pick-lists cycle to their next option (they can't be
    /// key-opened); text inputs return `None` (they handle their own keys).
    pub fn activate(&self, panel: &DbPanel) -> Option<Message> {
        match self {
            DbFocus::FormToggle      => Some(Message::DbFormToggleCollapsed),
            DbFocus::Reset           => Some(Message::DbReset),
            DbFocus::UseProxy        => Some(Message::DbUseProxyToggled(!panel.config.use_proxy)),
            DbFocus::ProxyToggle     => Some(Message::DbProxyToggleCollapsed),
            DbFocus::ProxyAction     => match panel.proxy {
                ProxyState::Starting   => None,
                ProxyState::Running(_) => Some(Message::DbProxyStop),
                _                      => Some(Message::DbProxyStart { then_connect: false }),
            },
            DbFocus::ProxyCredsPick  => Some(Message::DbProxyCredentialsPick),
            DbFocus::ProxyCredsClear => Some(Message::DbProxyCredentialsCleared),
            DbFocus::ProxyInstall    => Some(Message::DbProxyInstall),
            DbFocus::Connect         => Some(Message::DbConnect),
            DbFocus::Disconnect      => Some(Message::DbDisconnect),
            DbFocus::Row1Toggle      => Some(Message::DbRow1ToggleCollapsed),
            DbFocus::ModeBuilder     => Some(Message::DbSetSqlMode(false)),
            DbFocus::ModeSql         => Some(Message::DbSetSqlMode(true)),
            DbFocus::SqlRun          => (!panel.query_running).then_some(Message::DbRunSql),
            DbFocus::TablesGroup     => Some(Message::DbTablesToggleCollapsed),
            DbFocus::Table(k)        => Some(Message::DbTableToggled(k.clone())),
            DbFocus::ObjectsGroup    => Some(Message::DbObjectsToggleCollapsed),
            DbFocus::Routine(k)      => panel.routines.iter().find(|r| r.key() == *k)
                .map(|r| Message::DbRoutineSelected(r.clone())),
            DbFocus::FieldsAll       => Some(Message::DbFieldsSelectAll(!panel.all_fields_selected())),
            DbFocus::Column(t, c)    => Some(Message::DbColumnToggled(t.clone(), c.clone())),
            DbFocus::FilterAdd       => (!panel.available_cols().is_empty())
                .then_some(Message::DbFilterAdd),
            DbFocus::FilterConj(i)   => Some(Message::DbFilterConjToggled(*i)),
            DbFocus::FilterRemove(i) => Some(Message::DbFilterRemoved(*i)),
            DbFocus::GroupColumn(t, c) => Some(Message::DbGroupToggled(t.clone(), c.clone())),
            DbFocus::QueryRun        => (!panel.query_running).then_some(Message::DbRunQuery),
            DbFocus::QueryClear      => Some(Message::DbResetTables),
            DbFocus::SelectedFieldRemove(i) => Some(Message::DbFieldRemoved(*i)),
            DbFocus::RoutineClose    => Some(Message::DbRoutineClosed),
            DbFocus::CopyAll         => Some(Message::DbCopyResults),
            DbFocus::Refresh         => Some(Message::DbRefreshResults),

            // pick-lists — cycle to the next option
            DbFocus::Engine          => cycle_engine(panel),
            DbFocus::FilterColumn(i) => cycle_filter_column(panel, *i),
            DbFocus::FilterOp(i)     => cycle_filter_op(panel, *i),
            DbFocus::JoinLeftTable(k) => cycle_join_left_table(panel, k),
            DbFocus::JoinLeftCol(k)  => cycle_join_left_col(panel, k),
            DbFocus::JoinRightCol(k) => cycle_join_right_col(panel, k),
            DbFocus::ResultsFormat   => cycle_copy_format(panel),

            // text inputs handle their own keys
            DbFocus::Password | DbFocus::TablesSearch | DbFocus::Limit
            | DbFocus::FilterValue(_) => None,
        }
    }
}

fn cycle_next<T: Clone + PartialEq>(options: &[T], current: &T) -> Option<T> {
    if options.is_empty() { return None; }
    let pos = options.iter().position(|o| o == current).unwrap_or(0);
    Some(options[(pos + 1) % options.len()].clone())
}

fn cycle_engine(panel: &DbPanel) -> Option<Message> {
    cycle_next(&DbEngine::ALL, &panel.config.engine).map(Message::DbEngineChanged)
}

fn cycle_copy_format(panel: &DbPanel) -> Option<Message> {
    cycle_next(&CopyFormat::ALL, &panel.copy_format).map(Message::DbCopyFormatChanged)
}

fn cycle_filter_column(panel: &DbPanel, i: usize) -> Option<Message> {
    let avail = panel.available_cols();
    let f = panel.filters.get(i)?;
    let current = ColRef { table: f.table.clone(), column: f.column.clone() };
    let next = if current.column.is_empty() {
        avail.first().cloned()?
    } else {
        cycle_next(&avail, &current)?
    };
    Some(Message::DbFilterColumnChanged(i, next))
}

fn cycle_filter_op(panel: &DbPanel, i: usize) -> Option<Message> {
    let f = panel.filters.get(i)?;
    cycle_next(&FilterOp::ALL, &f.op).map(|op| Message::DbFilterOpChanged(i, op))
}

/// Index of `joined_key` in `selected_tables`, or `None` if it isn't a join.
fn join_idx(panel: &DbPanel, joined_key: &str) -> Option<usize> {
    panel.selected_tables.iter().position(|k| k == joined_key).filter(|i| *i >= 1)
}

fn cycle_join_left_table(panel: &DbPanel, jk: &str) -> Option<Message> {
    let idx = join_idx(panel, jk)?;
    let options = &panel.selected_tables[..idx];
    let cond = panel.joins.get(jk).cloned().unwrap_or_default();
    let next = if cond.left_table.is_empty() {
        options.first().cloned()?
    } else {
        cycle_next(options, &cond.left_table)?
    };
    Some(Message::DbJoinLeftTableChanged(jk.to_string(), next))
}

fn cycle_join_left_col(panel: &DbPanel, jk: &str) -> Option<Message> {
    let cond = panel.joins.get(jk).cloned().unwrap_or_default();
    let cols = panel.columns_by_table.get(&cond.left_table).cloned().unwrap_or_default();
    let next = if cond.left_col.is_empty() {
        cols.first().cloned()?
    } else {
        cycle_next(&cols, &cond.left_col)?
    };
    Some(Message::DbJoinLeftColChanged(jk.to_string(), next))
}

fn cycle_join_right_col(panel: &DbPanel, jk: &str) -> Option<Message> {
    let cond = panel.joins.get(jk).cloned().unwrap_or_default();
    let cols = panel.columns_by_table.get(jk).cloned().unwrap_or_default();
    let next = if cond.right_col.is_empty() {
        cols.first().cloned()?
    } else {
        cycle_next(&cols, &cond.right_col)?
    };
    Some(Message::DbJoinRightColChanged(jk.to_string(), next))
}

/// The DB panel's focus ring in visual (Tab) order — mirrors [`query_tab`]'s
/// layout exactly (connection section, then the builder grid columns left to
/// right, then the results toolbar), skipping the combo_boxes / SQL editor /
/// result-grid cells as noted on [`DbFocus`].
pub fn focus_targets(panel: &DbPanel, credentials: &str) -> Vec<DbFocus> {
    let mut v = Vec::new();
    connection_targets(&mut v, panel, credentials);
    if matches!(panel.conn_state, ConnState::Connected) {
        builder_targets(&mut v, panel);
    }
    v
}

fn connection_targets(v: &mut Vec<DbFocus>, panel: &DbPanel, credentials: &str) {
    v.push(DbFocus::FormToggle);
    v.push(DbFocus::Reset);
    if panel.form_collapsed {
        return;
    }
    let connected = matches!(panel.conn_state, ConnState::Connected);
    if !connected {
        v.push(DbFocus::UseProxy);
    }
    if panel.show_cloud_sql() {
        v.push(DbFocus::ProxyToggle);
        if !panel.proxy_collapsed {
            v.push(DbFocus::ProxyAction);
            v.push(DbFocus::ProxyCredsPick);
            if !credentials.trim().is_empty() {
                v.push(DbFocus::ProxyCredsClear);
            }
            if crate::cloud_sql::detect_binary().is_none() {
                v.push(DbFocus::ProxyInstall);
            }
        }
    }
    match &panel.conn_state {
        ConnState::Disconnected | ConnState::Failed(_) => {
            v.push(DbFocus::Engine);
            // host/port/database/user combo_boxes are native-Tab, not ring stops.
            v.push(DbFocus::Password);
            v.push(DbFocus::Connect);
        }
        ConnState::Connecting => {}
        ConnState::Connected => v.push(DbFocus::Disconnect),
    }
}

fn builder_targets(v: &mut Vec<DbFocus>, panel: &DbPanel) {
    v.push(DbFocus::Row1Toggle);
    v.push(DbFocus::ModeBuilder);
    v.push(DbFocus::ModeSql);
    if !panel.row1_collapsed {
        if panel.sql_mode {
            v.push(DbFocus::SqlRun); // SQL editor itself is native-Tab.
        } else {
            tables_targets(v, panel);
            fields_targets(v, panel);
            filters_targets(v, panel);
            group_targets(v, panel);
            query_targets(v, panel);
        }
    }
    results_targets(v, panel);
}

fn table_matches(panel: &DbPanel, hay: &str) -> bool {
    let needle = panel.object_filter.trim().to_ascii_lowercase();
    needle.is_empty() || hay.to_ascii_lowercase().contains(&needle)
}

fn tables_targets(v: &mut Vec<DbFocus>, panel: &DbPanel) {
    v.push(DbFocus::TablesSearch);
    v.push(DbFocus::TablesGroup);
    if !panel.tables_collapsed {
        for t in panel.tables.iter().filter(|t| table_matches(panel, &t.key())) {
            v.push(DbFocus::Table(t.key()));
        }
    }
    if panel.selected_tables.len() > 1 {
        for jk in &panel.selected_tables[1..] {
            v.push(DbFocus::JoinLeftTable(jk.clone()));
            v.push(DbFocus::JoinLeftCol(jk.clone()));
            v.push(DbFocus::JoinRightCol(jk.clone()));
        }
    }
    if !panel.routines.is_empty() {
        v.push(DbFocus::ObjectsGroup);
        if !panel.objects_collapsed {
            for r in panel.routines.iter()
                .filter(|r| table_matches(panel, &r.key()) || table_matches(panel, r.kind.tag()))
            {
                v.push(DbFocus::Routine(r.key()));
            }
        }
    }
}

fn fields_targets(v: &mut Vec<DbFocus>, panel: &DbPanel) {
    if panel.selected_tables.is_empty() {
        return;
    }
    v.push(DbFocus::FieldsAll);
    for table_key in &panel.selected_tables {
        if panel.loading_columns.contains(table_key) {
            continue;
        }
        if let Some(cols) = panel.columns_by_table.get(table_key) {
            for c in cols {
                v.push(DbFocus::Column(table_key.clone(), c.clone()));
            }
        }
    }
}

fn filters_targets(v: &mut Vec<DbFocus>, panel: &DbPanel) {
    v.push(DbFocus::FilterAdd);
    for (i, f) in panel.filters.iter().enumerate() {
        if i > 0 {
            v.push(DbFocus::FilterConj(i));
        }
        v.push(DbFocus::FilterRemove(i));
        v.push(DbFocus::FilterColumn(i));
        v.push(DbFocus::FilterOp(i));
        if f.op.takes_value() {
            v.push(DbFocus::FilterValue(i));
        }
    }
    v.push(DbFocus::Limit);
}

fn group_targets(v: &mut Vec<DbFocus>, panel: &DbPanel) {
    if panel.selected_tables.is_empty() {
        return;
    }
    for table_key in &panel.selected_tables {
        if panel.loading_columns.contains(table_key) {
            continue;
        }
        if let Some(cols) = panel.columns_by_table.get(table_key) {
            for c in cols {
                v.push(DbFocus::GroupColumn(table_key.clone(), c.clone()));
            }
        }
    }
}

fn query_targets(v: &mut Vec<DbFocus>, panel: &DbPanel) {
    v.push(DbFocus::QueryRun);
    v.push(DbFocus::QueryClear);
    for i in 0..panel.selected_cols.len() {
        v.push(DbFocus::SelectedFieldRemove(i));
    }
}

fn results_targets(v: &mut Vec<DbFocus>, panel: &DbPanel) {
    if panel.selected_routine.is_some() {
        v.push(DbFocus::RoutineClose);
        return;
    }
    v.push(DbFocus::ResultsFormat);
    v.push(DbFocus::CopyAll);
    v.push(DbFocus::Refresh);
}

// ── disconnected: connection form ─────────────────────────────────────────────

fn connection_form<'a>(panel: &'a DbPanel, cur: Option<&DbFocus>) -> Element<'a, Message> {
    let cfg = &panel.config;

    let engine_field = labeled_field(
        "Engine",
        focus::highlight_themed(
            pick_list(&DbEngine::ALL[..], Some(cfg.engine), Message::DbEngineChanged)
                .text_size(12)
                .font(UI_FONT)
                .width(Length::Fill),
            cur == Some(&DbFocus::Engine),
        ),
    );
    let host_field = labeled_field(
        "Host",
        combo_box(&panel.host_combo, "localhost", Some(&cfg.host), Message::DbHostEdited)
            .on_input(Message::DbHostEdited)
            .font(UI_FONT)
            .size(12.0)
            .width(Length::Fill)
            .into(),
    );
    let port_field = labeled_field(
        "Port",
        combo_box(&panel.port_combo, "5432", Some(&panel.port_str), Message::DbPortEdited)
            .on_input(Message::DbPortEdited)
            .font(UI_FONT)
            .size(12.0)
            .width(Length::Fill)
            .into(),
    );
    let database_field = labeled_field(
        "Database",
        combo_box(&panel.database_combo, "postgres", Some(&cfg.database), Message::DbDatabaseEdited)
            .on_input(Message::DbDatabaseEdited)
            .font(UI_FONT)
            .size(12.0)
            .width(Length::Fill)
            .into(),
    );
    let user_field = labeled_field(
        "User",
        combo_box(&panel.user_combo, "postgres", Some(&cfg.user), Message::DbUserEdited)
            .on_input(Message::DbUserEdited)
            .font(UI_FONT)
            .size(12.0)
            .width(Length::Fill)
            .into(),
    );
    let password_field = labeled_field(
        "Password",
        focus::highlight_themed(
            text_input("", &cfg.password)
                .id(text_input::Id::new(FIELD_PASSWORD))
                .on_input(Message::DbPasswordEdited)
                .on_submit(Message::DbFieldSubmitted(FIELD_PASSWORD))
                .secure(true)
                .size(12)
                .width(Length::Fill),
            cur == Some(&DbFocus::Password),
        ),
    );
    // Connect sits in the 4th cell of the second row, bottom-aligned with the
    // inputs via an empty spacer label.
    let connect_field = labeled_field(
        "",
        focus::highlight_themed(
            button(text("Connect").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::DbConnect)
                .padding(buttons::PADDING)
                .style(buttons::primary)
                .width(Length::Fill),
            cur == Some(&DbFocus::Connect),
        ),
    );

    let row1 = row![engine_field, host_field, port_field]
        .spacing(8)
        .width(Length::Fill);
    let row2 = row![database_field, user_field, password_field, connect_field]
        .spacing(8)
        .width(Length::Fill);

    let mut col = Column::new().spacing(8).width(Length::Fill).push(row1).push(row2);

    if let ConnState::Failed(err) = &panel.conn_state {
        col = col.push(
            text(format!("Error: {err}"))
                .size(11)
                .color(Color::from_rgb8(239, 68, 68)),
        );
    }

    col.into()
}

fn field_label(label: &str) -> Element<'static, Message> {
    text(label.to_string()).font(UI_FONT).size(11).into()
}

/// A label stacked over its control, sized to share a row equally with sibling
/// fields — the building block of the horizontal connection form.
fn labeled_field<'a>(label: &'a str, control: Element<'a, Message>) -> Element<'a, Message> {
    column![field_label(label), control]
        .spacing(2)
        .width(Length::Fill)
        .into()
}

// ── connected: builder grid (2 rows × 3 cols) + results ───────────────────────

/// Compact connected banner shown inside the (collapsible) Connection section.
fn connected_view<'a>(panel: &'a DbPanel, cur: Option<&DbFocus>) -> Element<'a, Message> {
    row![
        text(format!(
            "Connected: {}@{}:{}/{}",
            panel.config.user, panel.config.host, panel.config.port, panel.config.database
        ))
        .font(UI_FONT)
        .size(11),
        Space::with_width(Length::Fill),
        focus::highlight_themed(
            button(text("Disconnect").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::DbDisconnect)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            cur == Some(&DbFocus::Disconnect),
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

// ── GCP Cloud SQL Auth Proxy ──────────────────────────────────────────────────

/// "Credentials file" as a browse control rather than a text field: a button
/// that opens the shared file picker, showing the chosen key's name (its parent
/// folder too, since `auth.json` is rarely a distinguishing name), plus a Clear
/// button that hands the proxy back to gcloud's Application Default
/// Credentials. Nobody has to type or remember a path.
fn credentials_browse<'a>(configured: &'a str, cur: Option<&DbFocus>) -> Element<'a, Message> {
    let chosen = configured.trim();
    let label = if chosen.is_empty() {
        String::from("Choose auth.json\u{2026}")
    } else {
        let path = std::path::Path::new(chosen);
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
        let dir  = path.parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned());
        match (dir, name) {
            (Some(d), Some(n)) => format!("{d}/{n}"),
            (None,    Some(n)) => n,
            _                  => chosen.to_string(),
        }
    };

    let mut controls = row![
        focus::highlight_themed(
            button(text(label).font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::DbProxyCredentialsPick)
                .padding(buttons::PADDING)
                .style(buttons::secondary)
                .width(Length::Fill),
            cur == Some(&DbFocus::ProxyCredsPick),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if chosen.is_empty() {
        // Nothing chosen is a valid state, not an error — say what it means.
        controls = controls.push(
            text("gcloud ADC").font(UI_FONT).size(10).color(Color::from_rgb8(140, 140, 152)),
        );
    } else {
        controls = controls.push(focus::highlight_themed(
            button(text("Clear").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::DbProxyCredentialsCleared)
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            cur == Some(&DbFocus::ProxyCredsClear),
        ));
    }

    controls.into()
}

/// The call to action shown when there is no proxy on the machine — and
/// nothing at all when there is one.
///
/// Where the binary lives is frms' problem: `frms-setup-cloud-sql-proxy`
/// installs it and [`crate::cloud_sql::detect_binary`] finds it, so in the
/// normal case the user is never asked, told, or reminded about it. The only
/// moment it becomes their business is when it isn't installed yet, and then
/// the answer is one button, not a path.
fn install_prompt<'a>(cur: Option<&DbFocus>) -> Option<Element<'a, Message>> {
    if crate::cloud_sql::detect_binary().is_some() {
        return None;
    }
    Some(
        row![
            text("The Cloud SQL Proxy isn't installed yet.")
                .font(UI_FONT)
                .size(11)
                .color(Color::from_rgb8(239, 68, 68)),
            Space::with_width(Length::Fill),
            focus::highlight_themed(
                button(text("Install").font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::DbProxyInstall)
                    .padding(buttons::PADDING)
                    .style(buttons::primary),
                cur == Some(&DbFocus::ProxyInstall),
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into(),
    )
}

/// Collapsible "Cloud SQL Proxy" block, shown above the connection form
/// whenever "Use a proxy" is checked (or a proxy is still running).
///
/// Everything the proxy needs is editable here: the instance connection name
/// as three dropdown boxes (per connection, with typed history), and the
/// service-account key (machine-level, saved straight to prefs). Start brings
/// the listener up on loopback and points Host/Port at it; pressing Connect
/// with the proxy down starts it first.
fn cloud_sql_section<'a>(panel: &'a DbPanel, credentials: &'a str, cur: Option<&DbFocus>) -> Element<'a, Message> {
    let collapsed = panel.proxy_collapsed;
    let chevron = if collapsed { "\u{25B8}" } else { "\u{25BE}" }; // ▸ / ▾

    let (status, status_color) = match &panel.proxy {
        ProxyState::Stopped     => ("Stopped".to_string(), Color::from_rgb8(160, 160, 172)),
        ProxyState::Starting    => ("Starting…".to_string(), Color::from_rgb8(160, 160, 172)),
        ProxyState::Running(p)  => (
            format!("Listening on {}:{} (pid {})", p.spec.address, p.spec.port, p.pid),
            Color::from_rgb8(74, 222, 128),
        ),
        ProxyState::Failed(_)   => ("Failed".to_string(), Color::from_rgb8(239, 68, 68)),
    };

    // The card title already names this block, so the collapse bar carries only
    // the chevron and the live status.
    let header = focus::highlight_themed(
        button(
            row![
                text(chevron).font(ICON_FONT).size(11),
                text(status).font(UI_FONT).size(11).color(status_color),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .on_press(Message::DbProxyToggleCollapsed)
        .padding(buttons::PADDING)
        .style(buttons::secondary)
        .width(Length::Fill),
        cur == Some(&DbFocus::ProxyToggle),
    );

    let mut col = Column::new().spacing(8).width(Length::Fill).push(header);
    if collapsed {
        return col.into();
    }

    // The instance connection name as three boxes — the colons are implied by
    // the layout and added in the code (`DbConfig::cloud_sql_connection_name`).
    // Each box is a combo-box with its own dropdown of previously used values;
    // Project is prefilled from the chosen key's `project_id`.
    let segment = |state: &'a combo_box::State<String>, label: &'a str,
                   placeholder: &'a str, value: &'a String,
                   on_change: fn(String) -> Message| {
        labeled_field(
            label,
            combo_box(state, placeholder, Some(value), on_change)
                .on_input(on_change)
                .font(UI_FONT)
                .size(12.0)
                .width(Length::Fill)
                .into(),
        )
    };
    let project_field = segment(
        &panel.project_combo, "Project", "my-project",
        &panel.config.cloud_sql_project, Message::DbInstanceProjectEdited,
    );
    let region_field = segment(
        &panel.region_combo, "Region", "us-central1",
        &panel.config.cloud_sql_region, Message::DbInstanceRegionEdited,
    );
    let instance_only_field = segment(
        &panel.instance_combo, "Instance", "my-instance",
        &panel.config.cloud_sql_instance, Message::DbInstanceEdited,
    );

    // Start while stopped/failed, Stop while running; neither is pressable
    // mid-start, so a second click can't spawn a competing proxy.
    let action_btn: Element<'_, Message> = match &panel.proxy {
        ProxyState::Starting => button(text("Starting…").font(UI_FONT).size(buttons::TEXT_SIZE))
            .padding(buttons::PADDING)
            .style(buttons::secondary)
            .width(Length::Fill)
            .into(),
        ProxyState::Running(_) => button(text("Stop").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::DbProxyStop)
            .padding(buttons::PADDING)
            .style(buttons::danger)
            .width(Length::Fill)
            .into(),
        _ => button(text("Start").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::DbProxyStart { then_connect: false })
            .padding(buttons::PADDING)
            .style(buttons::primary)
            .width(Length::Fill)
            .into(),
    };
    let action = focus::highlight_themed(action_btn, cur == Some(&DbFocus::ProxyAction));

    let creds_field = labeled_field("Credentials file", credentials_browse(credentials, cur));

    let row1 = row![
        container(project_field).width(Length::FillPortion(3)),
        container(region_field).width(Length::FillPortion(3)),
        container(instance_only_field).width(Length::FillPortion(3)),
        container(labeled_field("", action)).width(Length::FillPortion(2)),
    ]
    .spacing(8)
    .width(Length::Fill);
    col = col.push(row1).push(creds_field);
    if let Some(prompt) = install_prompt(cur) {
        col = col.push(prompt);
    }

    match &panel.proxy {
        // The exact command that was run — copyable into a shell when the
        // proxy misbehaves and the user wants to reproduce it outside frms.
        ProxyState::Running(p) => {
            col = col.push(
                text(p.spec.command_line())
                    .font(UI_FONT)
                    .size(10)
                    .color(Color::from_rgb8(140, 140, 152)),
            );
        }
        ProxyState::Failed(err) => {
            col = col.push(
                text(err.clone())
                    .font(UI_FONT)
                    .size(11)
                    .color(Color::from_rgb8(239, 68, 68)),
            );
        }
        _ => {
            col = col.push(
                text("Start binds the instance to 127.0.0.1 and points Host/Port at it. \
                      Connect starts it for you if it isn't already up.")
                    .font(UI_FONT)
                    .size(10)
                    .color(Color::from_rgb8(140, 140, 152)),
            );
        }
    }

    col.into()
}

fn section_title(label: &str) -> Element<'static, Message> {
    container(text(label.to_string()).font(UI_FONT).size(12))
        .padding([4, 0])
        .into()
}

/// The full database tool, rendered in the per-project Database center tab:
/// a collapsible Connection section on top, then the builder grid (Row 1:
/// tables | fields | query) over the results table (Row 2).
pub fn query_tab<'a>(
    panel: &'a DbPanel,
    cloud_sql_creds: &'a str,
    colors: ThemeColors,
    neighbor_accent: Color,
    focus: Option<usize>,
) -> Element<'a, Message> {
    // Resolve the ring index to the stop it points at, so each control can light
    // exactly the one it owns.
    let targets = focus_targets(panel, cloud_sql_creds);
    let cur: Option<&DbFocus> = focus.and_then(|i| targets.get(i));

    let mut body = Column::new()
        .spacing(8)
        .width(Length::Fill)
        .height(Length::Fill)
        .push(connection_section(panel, cloud_sql_creds, colors, neighbor_accent, cur));

    if matches!(panel.conn_state, ConnState::Connected) {
        body = body.push(builder_and_results(panel, cur));
    }

    container(body)
        .padding([8, 10])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(query_bar_bg)
        .into()
}

/// A more saturated, mid-lit take on a theme accent for the vivid card tints.
/// The base palette is deliberately muted, so this pushes saturation up (and
/// pins lightness to a mid value) to make the hue read clearly when the fill is
/// also let go translucent. Alpha is left to the caller.
fn vivid(c: Color) -> Color {
    let (h, s, l) = crate::theme::to_hsl(c);
    crate::theme::from_hsl(h, (s * 1.8 + 0.12).min(1.0), l.clamp(0.52, 0.64))
}

/// Wrap a section in a prominent titled card so the proxy block and the
/// connection form read as clearly separate callouts. The card is tinted with
/// `accent` — a shade from the selected theme group, so switching groups
/// recolours it. The fill is a *vivid* (saturation-boosted) take on the accent
/// let partly through at `alpha`, so the panel shows faintly behind it; a
/// stronger line borders it, the title and its hairline carry the same vivid
/// colour, and a drop shadow lifts the whole card off the panel.
fn callout<'a>(
    title: &'a str,
    accent: Color,
    alpha: f32,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let tint = vivid(accent);
    let heading = column![
        text(title).font(UI_FONT).size(11).color(tint),
        container(Space::with_height(1))
            .width(Length::Fill)
            .style(move |_: &Theme| container::Style {
                background: Some(Background::Color(Color { a: 0.7, ..tint })),
                ..Default::default()
            }),
    ]
    .spacing(6)
    .width(Length::Fill);

    let inner = column![heading, content.into()]
        .spacing(10)
        .width(Length::Fill);

    container(inner)
        .padding(12)
        .width(Length::Fill)
        .style(move |_: &Theme| container::Style {
            // Transparent fill, a brighter solid outline. No shadow, no glow.
            background: Some(Background::Color(Color { a: alpha, ..tint })),
            border: Border {
                color:  Color { a: 1.0, ..tint },
                width:  1.5,
                radius: 6.0.into(),
            },
            ..Default::default()
        })
        .into()
}

/// The "Use a proxy" checkbox that sits atop the connection form and reveals
/// the Cloud SQL Proxy block. The proxy's own controls — including Stop — live
/// in [`cloud_sql_section`]; this just flips `use_proxy`.
fn use_proxy_toggle<'a>(panel: &'a DbPanel, cur: Option<&DbFocus>) -> Element<'a, Message> {
    focus::highlight_themed(
        checkbox("Use a proxy (Cloud SQL Auth Proxy)", panel.config.use_proxy)
            .on_toggle(Message::DbUseProxyToggled)
            .text_size(12)
            .font(UI_FONT)
            .size(16)
            .spacing(8),
        cur == Some(&DbFocus::UseProxy),
    )
}

/// Collapsible "Connection" section: a clickable header showing the current
/// connection status, with the connection form (disconnected) or a compact
/// connected banner tucked beneath it when expanded.
fn connection_section<'a>(
    panel: &'a DbPanel,
    credentials: &'a str,
    colors: ThemeColors,
    neighbor_accent: Color,
    cur: Option<&DbFocus>,
) -> Element<'a, Message> {
    let collapsed = panel.form_collapsed;
    let chevron = if collapsed { "\u{25B8}" } else { "\u{25BE}" }; // ▸ / ▾

    let status = match &panel.conn_state {
        ConnState::Disconnected => "Disconnected".to_string(),
        ConnState::Connecting   => "Connecting…".to_string(),
        ConnState::Connected    => format!(
            "{}@{}:{}/{}",
            panel.config.user, panel.config.host, panel.config.port, panel.config.database
        ),
        ConnState::Failed(_)    => "Connection failed".to_string(),
    };
    let status_color = match &panel.conn_state {
        ConnState::Connected => Color::from_rgb8(74, 222, 128),
        ConnState::Failed(_) => Color::from_rgb8(239, 68, 68),
        _                    => Color::from_rgb8(160, 160, 172),
    };

    let header = focus::highlight_themed(
        button(
            row![
                text(chevron).font(ICON_FONT).size(11),
                text("Connection").font(UI_FONT).size(12),
                text(status).font(UI_FONT).size(11).color(status_color),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .on_press(Message::DbFormToggleCollapsed)
        .padding(buttons::PADDING)
        .style(buttons::secondary)
        .width(Length::Fill),
        cur == Some(&DbFocus::FormToggle),
    );

    // Always reachable, in every connection state — this is the way out when a
    // connect never comes back or the server drops the connection mid-query and
    // the panel is left waiting on replies that will never arrive.
    let reset = focus::highlight_themed(
        button(text("Reset").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::DbReset)
            .padding(buttons::PADDING)
            .style(buttons::danger),
        cur == Some(&DbFocus::Reset),
    );

    let header_row = row![header, reset]
        .spacing(6)
        .width(Length::Fill)
        .align_y(Alignment::Center);

    let mut col = Column::new().spacing(8).width(Length::Fill).push(header_row);

    if !collapsed {
        // Proxy first: the "Use a proxy" toggle and, when it's on (or a proxy
        // is still running), the proxy form sit above the connection form — the
        // tunnel has to be up before there's anything on loopback to dial. Once
        // connected the toggle is hidden and the form becomes a compact banner,
        // but a live proxy stays shown so Stop is always reachable.
        let connected = matches!(panel.conn_state, ConnState::Connected);
        if !connected {
            col = col.push(container(use_proxy_toggle(panel, cur)).padding([0, 4]));
        }
        if panel.show_cloud_sql() {
            col = col.push(callout(
                "Cloud SQL Proxy",
                colors.primary,
                0.025,
                cloud_sql_section(panel, credentials, cur),
            ));
        }
        let inner: Element<'_, Message> = match &panel.conn_state {
            ConnState::Disconnected | ConnState::Failed(_) => connection_form(panel, cur),
            ConnState::Connecting => {
                text("Connecting… (Reset if it doesn't come back)").font(UI_FONT).size(12).into()
            }
            ConnState::Connected  => connected_view(panel, cur),
        };
        col = col.push(callout("Database connection", neighbor_accent, 0.025, inner));
    }

    col.into()
}

/// Builder grid (Row 1, collapsible) stacked over the results table (Row 2).
/// Row 1 has two modes: the visual query builder, or a free-hand SQL editor that
/// runs any statement verbatim — switched with the Builder / SQL segmented tabs.
fn builder_and_results<'a>(panel: &'a DbPanel, cur: Option<&DbFocus>) -> Element<'a, Message> {
    let collapsed = panel.row1_collapsed;
    let chevron = if collapsed { "\u{25B8}" } else { "\u{25BE}" }; // ▸ / ▾

    let collapse_btn = focus::highlight_themed(
        button(text(chevron).font(ICON_FONT).size(11))
            .on_press(Message::DbRow1ToggleCollapsed)
            .padding(buttons::PADDING)
            .style(buttons::secondary),
        cur == Some(&DbFocus::Row1Toggle),
    );

    let mode_builder = focus::highlight_themed(
        button(text("Builder").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::DbSetSqlMode(false))
            .padding(buttons::PADDING)
            .style(buttons::toggle(!panel.sql_mode)),
        cur == Some(&DbFocus::ModeBuilder),
    );
    let mode_sql = focus::highlight_themed(
        button(text("SQL").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press(Message::DbSetSqlMode(true))
            .padding(buttons::PADDING)
            .style(buttons::toggle(panel.sql_mode)),
        cur == Some(&DbFocus::ModeSql),
    );

    let toggle = row![collapse_btn, mode_builder, mode_sql]
        .spacing(6)
        .align_y(Alignment::Center);

    let mut col = Column::new()
        .spacing(8)
        .width(Length::Fill)
        .height(Length::Fill)
        .push(toggle);

    if !collapsed {
        let row1: Element<'_, Message> = if panel.sql_mode {
            sql_editor_row(panel, cur)
        } else {
            builder_row(panel, cur)
        };
        col = col.push(
            container(row1)
                .width(Length::Fill)
                .height(Length::FillPortion(2)),
        );
    }

    // Row 2 spans the full width; it takes all remaining height (and the whole
    // area when the builder is collapsed).
    let results_height = if collapsed { Length::Fill } else { Length::FillPortion(3) };
    col = col.push(
        container(results_section(panel, cur))
            .width(Length::Fill)
            .height(results_height),
    );

    col.into()
}

/// Row 1 — five columns: tables | fields | filters (WHERE) | group by | query.
fn builder_row<'a>(panel: &'a DbPanel, cur: Option<&DbFocus>) -> Element<'a, Message> {
    row![
        col_panel("Tables",   tables_list(panel, cur)),
        col_panel("Fields",   fields_list(panel, cur)),
        col_panel("Filters",  filters_col(panel, cur)),
        col_panel("Group by", group_col(panel, cur)),
        col_panel("Query",    query_col(panel, cur)),
    ]
    .spacing(8)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// Row 1 (SQL mode) — a free-hand editor for any statement. The user types or
/// pastes SQL of any kind (SELECT, INSERT, UPDATE, DELETE, DDL …) and Run sends
/// it to the connection verbatim; the outcome lands in the shared results row
/// below (a table for row-returning statements, an "N rows affected" line
/// otherwise).
fn sql_editor_row<'a>(panel: &'a DbPanel, cur: Option<&DbFocus>) -> Element<'a, Message> {
    let run = focus::highlight_themed(
        button(
            text(if panel.query_running { "Running…" } else { "Run" })
                .font(UI_FONT)
                .size(buttons::TEXT_SIZE),
        )
        .on_press_maybe((!panel.query_running).then_some(Message::DbRunSql))
        .padding(buttons::PADDING)
        .style(buttons::primary),
        cur == Some(&DbFocus::SqlRun),
    );

    let hint = text(
        "Type or paste any statement — SELECT, INSERT, UPDATE, DELETE, DDL. \
         Runs as-is against the connection.",
    )
    .font(UI_FONT)
    .size(11)
    .color(Color::from_rgb8(150, 150, 165));

    let actions = row![run, hint]
        .spacing(10)
        .align_y(Alignment::Center);

    let editor = text_editor(&panel.sql_input)
        .on_action(Message::DbSqlAction)
        // Route copy/cut/paste through the app's subprocess clipboard instead of
        // iced's built-in one, whose synchronous read freezes the app on Wayland
        // (see crate::clipboard). This is why pasting SQL used to hang the app.
        .key_binding(|kp| match kp.key.as_ref() {
            // App chords don't also edit the SQL (see `crate::app::is_app_chord`).
            _ if crate::app::is_app_chord(&kp.key, kp.modifiers) => None,
            keyboard::Key::Character("c") if kp.modifiers.command() => {
                Some(text_editor::Binding::Custom(Message::DbSqlCopy))
            }
            keyboard::Key::Character("x") if kp.modifiers.command() => {
                Some(text_editor::Binding::Custom(Message::DbSqlCut))
            }
            keyboard::Key::Character("v") if kp.modifiers.command() && !kp.modifiers.alt() => {
                Some(text_editor::Binding::Custom(Message::DbSqlPaste))
            }
            _ => text_editor::Binding::from_key_press(kp),
        })
        .font(Font::MONOSPACE)
        .size(12)
        .height(Length::Fill);

    let inner = column![actions, editor]
        .spacing(6)
        .width(Length::Fill)
        .height(Length::Fill);

    container(inner)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(6)
        .style(panel_box)
        .into()
}

/// One bordered column of the builder grid: a title over its (already
/// scroll-managed) body, each taking an equal third of the width.
fn col_panel<'a>(title: &str, body: Element<'a, Message>) -> Element<'a, Message> {
    container(
        column![section_title(title), body]
            .spacing(4)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::FillPortion(1))
    .height(Length::Fill)
    .padding(6)
    .style(panel_box)
    .into()
}

/// Col 1 — the table list. The first table picked is the base of the `FROM`;
/// each additional table is joined on. With no foreign keys to drive an
/// automatic join, every table stays selectable and the join condition is set
/// in the "Joins" section below (pre-filled from a foreign key when one exists).
fn tables_list<'a>(panel: &'a DbPanel, cur: Option<&DbFocus>) -> Element<'a, Message> {
    // Case-insensitive substring filter shared by the Tables and Objects groups.
    let needle = panel.object_filter.trim().to_ascii_lowercase();
    let matches = |hay: &str| needle.is_empty() || hay.to_ascii_lowercase().contains(&needle);

    let search = focus::highlight_themed(
        text_input("Search tables / objects…", &panel.object_filter)
            .id(text_input::Id::new(FIELD_OBJECT_FILTER))
            .on_input(Message::DbObjectFilterChanged)
            .font(UI_FONT)
            .size(11)
            .width(Length::Fill),
        cur == Some(&DbFocus::TablesSearch),
    );

    let mut col = Column::new().spacing(2).width(Length::Fill);

    // ── Tables (collapsible) ────────────────────────────────────────────────
    col = col.push(group_header(
        panel.tables_collapsed,
        "Tables",
        Message::DbTablesToggleCollapsed,
        cur == Some(&DbFocus::TablesGroup),
    ));
    if !panel.tables_collapsed {
        let shown: Vec<_> = panel.tables.iter().filter(|t| matches(&t.key())).collect();
        if shown.is_empty() {
            let msg = if panel.tables.is_empty() { "(no tables)" } else { "(no matches)" };
            col = col.push(container(text(msg).font(UI_FONT).size(11)).padding([1, 8]));
        } else {
            for t in shown {
                let key      = t.key();
                let selected = panel.selected_tables.iter().any(|k| *k == key);
                let marker   = if selected { "[x]" } else { "[ ]" };

                col = col.push(focus::highlight_themed(
                    button(text(format!("{marker} {key}")).font(UI_FONT).size(buttons::TEXT_SIZE))
                        .on_press(Message::DbTableToggled(key.clone()))
                        .padding(buttons::PADDING)
                        .style(if selected { buttons::primary } else { buttons::secondary })
                        .width(Length::Fill),
                    cur == Some(&DbFocus::Table(key.clone())),
                ));
            }
        }
    }

    // Joins — one ON editor per non-base table (everything after the first).
    if panel.selected_tables.len() > 1 {
        col = col
            .push(Space::with_height(8))
            .push(
                text("Joins")
                    .font(UI_FONT)
                    .size(11)
                    .color(Color::from_rgb8(150, 150, 165)),
            );

        for idx in 1..panel.selected_tables.len() {
            col = col.push(join_cond_row(panel, idx, cur));
        }
    }

    // ── Objects (collapsible) — stored procedures and functions. Selecting one
    // opens its source in the results row (rather than toggling it into the
    // query like a table).
    if !panel.routines.is_empty() {
        col = col.push(Space::with_height(8)).push(group_header(
            panel.objects_collapsed,
            "Objects",
            Message::DbObjectsToggleCollapsed,
            cur == Some(&DbFocus::ObjectsGroup),
        ));

        if !panel.objects_collapsed {
            let shown: Vec<_> = panel
                .routines
                .iter()
                .filter(|r| matches(&r.key()) || matches(r.kind.tag()))
                .collect();
            if shown.is_empty() {
                col = col.push(container(text("(no matches)").font(UI_FONT).size(11)).padding([1, 8]));
            } else {
                for r in shown {
                    let selected = panel.selected_routine.as_ref() == Some(r);
                    col = col.push(focus::highlight_themed(
                        button(
                            text(format!("{}  {}", r.kind.tag(), r.key()))
                                .font(UI_FONT)
                                .size(buttons::TEXT_SIZE),
                        )
                        .on_press(Message::DbRoutineSelected(r.clone()))
                        .padding(buttons::PADDING)
                        .style(if selected { buttons::primary } else { buttons::secondary })
                        .width(Length::Fill),
                        cur == Some(&DbFocus::Routine(r.key())),
                    ));
                }
            }
        }
    }

    column![search, scrollable(col).width(Length::Fill).height(Length::Fill)]
        .spacing(6)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// A clickable group header (Tables / Objects) in the table column: a chevron
/// reflecting the collapsed state beside the label, toggling on press.
fn group_header(collapsed: bool, label: &str, msg: Message, ringed: bool) -> Element<'static, Message> {
    let chevron = if collapsed { "\u{25B8}" } else { "\u{25BE}" }; // ▸ / ▾
    focus::highlight_themed(
        button(
            row![
                text(chevron).font(ICON_FONT).size(11),
                text(label.to_string()).font(UI_FONT).size(11),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(msg)
        .padding(buttons::PADDING)
        .style(buttons::secondary)
        .width(Length::Fill),
        ringed,
    )
}

/// One JOIN ON editor for the table at `idx` in `selected_tables` (idx >= 1).
/// Picks the left table (any table included before this one), the left column,
/// and this table's column to match on. Pre-filled from a foreign key when one
/// links them; otherwise blank for the user to complete. While incomplete the
/// generated SQL falls back to a CROSS JOIN, which the Query preview shows.
fn join_cond_row<'a>(panel: &'a DbPanel, idx: usize, cur: Option<&DbFocus>) -> Element<'a, Message> {
    let joined_key = panel.selected_tables[idx].clone();
    let short = joined_key.rsplit('.').next().unwrap_or(&joined_key).to_string();
    let cond = panel.joins.get(&joined_key).cloned().unwrap_or_default();

    // Left side may be any table included before this one.
    let left_tables: Vec<String> = panel.selected_tables[..idx].to_vec();
    let left_sel = (!cond.left_table.is_empty()).then(|| cond.left_table.clone());

    let jk = joined_key.clone();
    let left_table_pick = focus::highlight_themed(
        pick_list(left_tables, left_sel, move |t| {
            Message::DbJoinLeftTableChanged(jk.clone(), t)
        })
        .placeholder("left table")
        .text_size(11)
        .font(UI_FONT)
        .width(Length::Fill),
        cur == Some(&DbFocus::JoinLeftTable(joined_key.clone())),
    );

    // Columns of the chosen left table (empty until one is picked / loaded).
    let left_cols: Vec<String> = panel
        .columns_by_table
        .get(&cond.left_table)
        .cloned()
        .unwrap_or_default();
    let left_col_sel = (!cond.left_col.is_empty()).then(|| cond.left_col.clone());
    let jk = joined_key.clone();
    let left_col_pick = focus::highlight_themed(
        pick_list(left_cols, left_col_sel, move |c| {
            Message::DbJoinLeftColChanged(jk.clone(), c)
        })
        .placeholder("left column")
        .text_size(11)
        .font(UI_FONT)
        .width(Length::Fill),
        cur == Some(&DbFocus::JoinLeftCol(joined_key.clone())),
    );

    // Columns of this (joined) table.
    let right_cols: Vec<String> = panel
        .columns_by_table
        .get(&joined_key)
        .cloned()
        .unwrap_or_default();
    let right_col_sel = (!cond.right_col.is_empty()).then(|| cond.right_col.clone());
    let jk = joined_key.clone();
    let right_col_pick = focus::highlight_themed(
        pick_list(right_cols, right_col_sel, move |c| {
            Message::DbJoinRightColChanged(jk.clone(), c)
        })
        .placeholder(format!("{short} column"))
        .text_size(11)
        .font(UI_FONT)
        .width(Length::Fill),
        cur == Some(&DbFocus::JoinRightCol(joined_key.clone())),
    );

    let inner = Column::new()
        .spacing(4)
        .width(Length::Fill)
        .push(text(format!("join {short} on")).font(UI_FONT).size(11))
        .push(left_table_pick)
        .push(left_col_pick)
        .push(
            row![text("=").font(UI_FONT).size(12), right_col_pick]
                .spacing(6)
                .align_y(Alignment::Center),
        );

    container(inner)
        .padding([4, 6])
        .width(Length::Fill)
        .style(field_row_bg)
        .into()
}

/// Col 2 — fields of the selected tables, each a checkbox toggling membership
/// in the result set.
fn fields_list<'a>(panel: &'a DbPanel, cur: Option<&DbFocus>) -> Element<'a, Message> {
    if panel.selected_tables.is_empty() {
        return text("Select a table to list its fields.")
            .font(UI_FONT)
            .size(11)
            .into();
    }

    // "All fields" toggles every available column on/off at once.
    let all_selected = panel.all_fields_selected();
    let all_marker   = if all_selected { "[x]" } else { "[ ]" };
    let all_btn = focus::highlight_themed(
        button(
            text(format!("{all_marker} All fields")).font(UI_FONT).size(buttons::TEXT_SIZE),
        )
        .on_press(Message::DbFieldsSelectAll(!all_selected))
        .padding(buttons::PADDING)
        .style(if all_selected { buttons::primary } else { buttons::secondary })
        .width(Length::Fill),
        cur == Some(&DbFocus::FieldsAll),
    );

    let mut col = Column::new().spacing(2).width(Length::Fill);
    for table_key in &panel.selected_tables {
        col = col.push(
            text(table_key.clone()).font(UI_FONT).size(11).color(Color::from_rgb8(150, 150, 165)),
        );

        if panel.loading_columns.contains(table_key) {
            col = col.push(container(text("loading…").size(11)).padding([1, 12]));
            continue;
        }
        let Some(cols) = panel.columns_by_table.get(table_key) else {
            col = col.push(container(text("(no columns)").size(11)).padding([1, 12]));
            continue;
        };

        for c in cols {
            let is_selected = panel.is_col_selected(table_key, c);
            let marker = if is_selected { "[x]" } else { "[ ]" };
            col = col.push(focus::highlight_themed(
                button(text(format!("{marker} {c}")).font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::DbColumnToggled(table_key.clone(), c.clone()))
                    .padding(buttons::PADDING)
                    .style(if is_selected { buttons::primary } else { buttons::secondary })
                    .width(Length::Fill),
                cur == Some(&DbFocus::Column(table_key.clone(), c.clone())),
            ));
        }
    }

    column![all_btn, scrollable(col).width(Length::Fill).height(Length::Fill)]
        .spacing(4)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Col 3 — WHERE-clause builder. Each row picks a column and operator, plus a
/// value for value-taking operators; rows after the first carry an AND/OR
/// toggle. "+ Add filter" appends a row pre-filled with the first available
/// column, so the generated SQL updates the moment a value is typed.
fn filters_col<'a>(panel: &'a DbPanel, cur: Option<&DbFocus>) -> Element<'a, Message> {
    let avail = panel.available_cols();

    let add_btn = focus::highlight_themed(
        button(text("+ Add filter").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press_maybe((!avail.is_empty()).then_some(Message::DbFilterAdd))
            .padding(buttons::PADDING)
            .style(buttons::primary)
            .width(Length::Fill),
        cur == Some(&DbFocus::FilterAdd),
    );

    let mut col = Column::new().spacing(6).width(Length::Fill);
    if panel.filters.is_empty() {
        col = col.push(
            text("No filters — every row is returned. Add one to build a WHERE clause.")
                .font(UI_FONT)
                .size(11),
        );
    } else {
        for (i, f) in panel.filters.iter().enumerate() {
            col = col.push(filter_row(i, f, &avail, cur));
        }
    }

    // Row cap. Blank = no LIMIT (all rows); a number caps the result set. Pinned
    // below the filter list so it's always reachable regardless of filter count.
    let limit = row![
        text("Limit").font(UI_FONT).size(11),
        focus::highlight_themed(
            text_input("all rows", &panel.limit_input)
                .id(text_input::Id::new(FIELD_LIMIT))
                .on_input(Message::DbLimitChanged)
                .font(UI_FONT)
                .size(11)
                .width(Length::Fixed(90.0)),
            cur == Some(&DbFocus::Limit),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    column![
        add_btn,
        scrollable(col).width(Length::Fill).height(Length::Fill),
        limit,
    ]
    .spacing(6)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// One WHERE-clause condition: an AND/OR connector (or a "where" label on the
/// first row) and remove button up top, then the column / operator pickers and
/// the value input stacked beneath — kept vertical to fit the narrow column.
fn filter_row<'a>(i: usize, f: &'a Filter, avail: &[ColRef], cur: Option<&DbFocus>) -> Element<'a, Message> {
    let connector: Element<'_, Message> = if i == 0 {
        text("where").font(UI_FONT).size(11).into()
    } else {
        focus::highlight_themed(
            button(text(f.conj.sql()).font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::DbFilterConjToggled(i))
                .padding(buttons::PADDING)
                .style(buttons::secondary),
            cur == Some(&DbFocus::FilterConj(i)),
        )
    };

    let remove = focus::highlight_themed(
        button(text("\u{2715}").font(ICON_FONT).size(11))
            .on_press(Message::DbFilterRemoved(i))
            .padding([2, 6])
            .style(buttons::danger),
        cur == Some(&DbFocus::FilterRemove(i)),
    );

    let selected_col = (!f.column.is_empty()).then(|| ColRef {
        table:  f.table.clone(),
        column: f.column.clone(),
    });
    let column_pick = focus::highlight_themed(
        pick_list(
            avail.to_vec(),
            selected_col,
            move |c| Message::DbFilterColumnChanged(i, c),
        )
        .placeholder("column")
        .text_size(11)
        .font(UI_FONT)
        .width(Length::Fill),
        cur == Some(&DbFocus::FilterColumn(i)),
    );

    let op_pick = focus::highlight_themed(
        pick_list(
            &FilterOp::ALL[..],
            Some(f.op),
            move |op| Message::DbFilterOpChanged(i, op),
        )
        .text_size(11)
        .font(UI_FONT)
        .width(Length::Fill),
        cur == Some(&DbFocus::FilterOp(i)),
    );

    let mut inner = Column::new()
        .spacing(4)
        .width(Length::Fill)
        .push(
            row![connector, Space::with_width(Length::Fill), remove]
                .spacing(6)
                .align_y(Alignment::Center),
        )
        .push(column_pick)
        .push(op_pick);

    // IS NULL / IS NOT NULL stand alone — no value to enter.
    if f.op.takes_value() {
        inner = inner.push(focus::highlight_themed(
            text_input("value", &f.value)
                .id(text_input::Id::new(filter_value_id(i)))
                .on_input(move |s| Message::DbFilterValueChanged(i, s))
                .font(UI_FONT)
                .size(11)
                .width(Length::Fill),
            cur == Some(&DbFocus::FilterValue(i)),
        ));
    }

    container(inner)
        .padding([4, 6])
        .width(Length::Fill)
        .style(field_row_bg)
        .into()
}

/// Col 4 — GROUP BY builder. Lists the fields of the selected tables (mirroring
/// the Fields column) as toggles; checked columns are added to the GROUP BY in
/// the order they were picked, so the generated SQL collapses rows on them.
fn group_col<'a>(panel: &'a DbPanel, cur: Option<&DbFocus>) -> Element<'a, Message> {
    if panel.selected_tables.is_empty() {
        return text("Select a table to group on its fields.")
            .font(UI_FONT)
            .size(11)
            .into();
    }

    let mut col = Column::new().spacing(2).width(Length::Fill);
    for table_key in &panel.selected_tables {
        col = col.push(
            text(table_key.clone()).font(UI_FONT).size(11).color(Color::from_rgb8(150, 150, 165)),
        );

        if panel.loading_columns.contains(table_key) {
            col = col.push(container(text("loading…").size(11)).padding([1, 12]));
            continue;
        }
        let Some(cols) = panel.columns_by_table.get(table_key) else {
            col = col.push(container(text("(no columns)").size(11)).padding([1, 12]));
            continue;
        };

        for c in cols {
            let is_grouped = panel.is_grouped(table_key, c);
            let marker = if is_grouped { "[x]" } else { "[ ]" };
            col = col.push(focus::highlight_themed(
                button(text(format!("{marker} {c}")).font(UI_FONT).size(buttons::TEXT_SIZE))
                    .on_press(Message::DbGroupToggled(table_key.clone(), c.clone()))
                    .padding(buttons::PADDING)
                    .style(if is_grouped { buttons::primary } else { buttons::secondary })
                    .width(Length::Fill),
                cur == Some(&DbFocus::GroupColumn(table_key.clone(), c.clone())),
            ));
        }
    }

    scrollable(col).width(Length::Fill).height(Length::Fill).into()
}

/// Col 5 — the live generated SQL, a reorderable list of the picked fields, and
/// the Run / Clear actions. (Clear empties the builder; resetting the connection
/// itself lives in the Connection header.)
fn query_col<'a>(panel: &'a DbPanel, cur: Option<&DbFocus>) -> Element<'a, Message> {
    let sql = panel.build_select().unwrap_or_else(|| "—".to_string());

    let sql_box = container(text(sql).font(Font::MONOSPACE).size(11))
        .padding(6)
        .width(Length::Fill)
        .style(sql_box_bg);

    let actions = row![
        focus::highlight_themed(
            button(
                text(if panel.query_running { "Running…" } else { "Run" })
                    .font(UI_FONT)
                    .size(buttons::TEXT_SIZE),
            )
            .on_press_maybe((!panel.query_running).then_some(Message::DbRunQuery))
            .padding(buttons::PADDING)
            .style(buttons::primary),
            cur == Some(&DbFocus::QueryRun),
        ),
        focus::highlight_themed(
            button(text("Clear").font(UI_FONT).size(buttons::TEXT_SIZE))
                .on_press(Message::DbResetTables)
                .padding(buttons::PADDING)
                .style(buttons::danger),
            cur == Some(&DbFocus::QueryClear),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let fields = selected_fields_list(panel, cur);

    column![
        actions,
        sql_box,
        text("Result columns (drag to reorder):").font(UI_FONT).size(11),
        fields,
    ]
    .spacing(6)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// The ordered list of picked result columns. Each row is draggable by mouse to
/// reorder it (grab anywhere on the row and drag over another); the ✕ removes
/// it. Empty selection means "all columns" (`*`).
fn selected_fields_list<'a>(panel: &'a DbPanel, cur: Option<&DbFocus>) -> Element<'a, Message> {
    if panel.selected_cols.is_empty() {
        return container(
            text("No fields picked — all columns of the selected tables are returned.")
                .font(UI_FONT)
                .size(11),
        )
        .padding([2, 0])
        .into();
    }

    let mut col = Column::new().spacing(2).width(Length::Fill);
    for (i, c) in panel.selected_cols.iter().enumerate() {
        let short_table = c.table.rsplit('.').next().unwrap_or(&c.table);
        let label = format!("{short_table}.{}", c.column);
        let dragging = panel.dragging_field == Some(i);

        let remove = focus::highlight_themed(
            button(text("\u{2715}").font(ICON_FONT).size(11))
                .on_press(Message::DbFieldRemoved(i))
                .padding([2, 6])
                .style(buttons::danger),
            cur == Some(&DbFocus::SelectedFieldRemove(i)),
        );

        let row_inner = row![
            // ⬍ (U+2B0D), not ↕ (U+2195): the bundled Noto Sans Symbols 2 has
            // no Arrows block, so ↕ drew as a tofu box.
            text("\u{2B0D}").font(ICON_FONT).size(12), // drag handle
            text(label).font(UI_FONT).size(11).width(Length::Fill),
            remove,
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let styled = container(row_inner)
            .padding([3, 4])
            .width(Length::Fill)
            .style(if dragging { field_row_drag_bg } else { field_row_bg });

        // The whole row is a drag target: press to pick it up, drag over any
        // other row to move it there (handled live in `update`), release to drop.
        let area = mouse_area(styled)
            .interaction(iced::mouse::Interaction::Grab)
            .on_press(Message::DbFieldDragStart(i))
            .on_enter(Message::DbFieldDragOver(i))
            .on_release(Message::DbFieldDragEnd);

        col = col.push(area);
    }

    scrollable(col).width(Length::Fill).height(Length::Fill).into()
}

/// Row 2 — the results table. Spans all three builder columns. When a stored
/// procedure/function is selected from the Objects list, its source takes over
/// this row instead.
fn results_section<'a>(panel: &'a DbPanel, cur: Option<&DbFocus>) -> Element<'a, Message> {
    if let Some(routine) = &panel.selected_routine {
        return routine_source_view(panel, routine, cur);
    }

    let count = panel.query_result.as_ref().map(|r| r.rows.len());
    let title = match count {
        Some(n) => format!("Results ({n})"),
        None    => "Results".to_string(),
    };

    let body: Element<'_, Message> = if let Some(err) = &panel.query_error {
        container(
            text(format!("Query error: {err}"))
                .size(11)
                .color(Color::from_rgb8(239, 68, 68)),
        )
        .padding(6)
        .into()
    } else if let Some(status) = &panel.statement_status {
        // A non-row-returning statement (UPDATE/DELETE/DDL) ran from the SQL
        // pane — report what it changed instead of an empty table.
        container(
            text(status.clone())
                .font(UI_FONT)
                .size(12)
                .color(Color::from_rgb8(74, 222, 128)),
        )
        .padding(8)
        .into()
    } else if let Some(result) = &panel.query_result {
        if result.columns.is_empty() {
            container(text("Query returned no columns.").font(UI_FONT).size(11))
                .padding(6)
                .into()
        } else {
            results_table(result)
        }
    } else {
        container(text("Run the query to see results here.").font(UI_FONT).size(12))
            .padding(12)
            .into()
    };

    // Refresh re-runs the last query so the list reflects current data. Enabled
    // whenever a query exists (or can be built) and none is already in flight.
    let can_refresh =
        !panel.query_running && (!panel.query.is_empty() || panel.build_select().is_some());
    let refresh = focus::highlight_themed(
        button(
            text(if panel.query_running { "Refreshing…" } else { "Refresh" })
                .font(UI_FONT)
                .size(buttons::TEXT_SIZE),
        )
        .on_press_maybe(can_refresh.then_some(Message::DbRefreshResults))
        .padding(buttons::PADDING)
        .style(buttons::secondary),
        cur == Some(&DbFocus::Refresh),
    );

    // Copy the whole result set — header row included — in the picked format.
    // The same format drives the per-record copy buttons in the table's gutter.
    let has_rows = panel
        .query_result
        .as_ref()
        .is_some_and(|r| !r.columns.is_empty() && !r.rows.is_empty());
    let format_pick = focus::highlight_themed(
        pick_list(
            &CopyFormat::ALL[..],
            Some(panel.copy_format),
            Message::DbCopyFormatChanged,
        )
        .text_size(11)
        .font(UI_FONT)
        .padding([2, 6]),
        cur == Some(&DbFocus::ResultsFormat),
    );
    let copy_all = focus::highlight_themed(
        button(text("Copy all").font(UI_FONT).size(buttons::TEXT_SIZE))
            .on_press_maybe(has_rows.then_some(Message::DbCopyResults))
            .padding(buttons::PADDING)
            .style(buttons::secondary),
        cur == Some(&DbFocus::CopyAll),
    );

    let mut header = row![section_title(&title)].spacing(6).align_y(Alignment::Center);
    if let Some(notice) = &panel.copy_notice {
        header = header.push(
            text(notice.clone())
                .font(UI_FONT)
                .size(11)
                .color(Color::from_rgb8(74, 222, 128)),
        );
    }
    let header = header
        .push(Space::with_width(Length::Fill))
        .push(format_pick)
        .push(copy_all)
        .push(refresh);

    container(
        column![header, body]
            .spacing(4)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(6)
    .style(panel_box)
    .into()
}

/// Source view for a selected stored procedure/function: a header naming the
/// routine with a ✕ to dismiss it, over the fetched DDL in a monospace box.
fn routine_source_view<'a>(panel: &'a DbPanel, routine: &'a RoutineRef, cur: Option<&DbFocus>) -> Element<'a, Message> {
    let title = format!("{} {}", routine.kind.tag(), routine.key());

    let close = focus::highlight_themed(
        button(text("\u{2715}").font(ICON_FONT).size(11))
            .on_press(Message::DbRoutineClosed)
            .padding([2, 6])
            .style(buttons::secondary),
        cur == Some(&DbFocus::RoutineClose),
    );

    let header = row![
        text(format!("Source — {title}")).font(UI_FONT).size(12).width(Length::Fill),
        close,
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let body: Element<'_, Message> = if panel.routine_loading {
        container(text("Loading source…").font(UI_FONT).size(11)).padding(6).into()
    } else if let Some(code) = &panel.routine_code {
        scrollable(
            container(text(code.clone()).font(Font::MONOSPACE).size(11))
                .padding(6)
                .width(Length::Fill)
                .style(sql_box_bg),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    } else {
        container(text("No source available.").font(UI_FONT).size(11)).padding(6).into()
    };

    container(
        column![header, body]
            .spacing(4)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(6)
    .style(panel_box)
    .into()
}

/// Fixed width of each results column. Columns no longer shrink to share the
/// pane — they keep this width so a wide result set overflows the pane and is
/// reached by scrolling horizontally rather than being squeezed unreadable.
const RESULT_COL_WIDTH: f32 = 180.0;

/// Width of the leading gutter column holding each row's copy-record button.
const RESULT_GUTTER_WIDTH: f32 = 34.0;

/// Render the result set as a grid that scrolls in both directions. Every column
/// is a fixed width, so when the columns together exceed the pane the table
/// overflows and a horizontal scrollbar appears; each cell carries a hairline
/// border so rows and columns read as a grid. Cells in ID columns are copyable —
/// click the value (or its Copy button) to put it on the clipboard.
fn results_table(result: &QueryResult) -> Element<'static, Message> {
    let id_cols: Vec<bool> = result.columns.iter().map(|c| is_id_column(c)).collect();

    // Frozen header row, kept outside the vertical scroll so the column titles
    // stay visible while the rows scroll beneath them. It opens with an empty
    // cell over the per-record copy gutter so the columns stay aligned.
    let mut header = Row::new().spacing(0);
    header = header.push(
        container(text("").font(UI_FONT).size(11))
            .width(Length::Fixed(RESULT_GUTTER_WIDTH))
            .padding([3, 6])
            .style(header_cell_box),
    );
    for c in &result.columns {
        header = header.push(
            container(text(c.clone()).font(UI_FONT).size(11))
                .width(Length::Fixed(RESULT_COL_WIDTH))
                .padding([3, 6])
                .style(header_cell_box),
        );
    }
    // The header scrolls horizontally too, but only ever driven programmatically
    // to match the body (see `DbResultsScrolled`); its own scrollbar is hidden so
    // the body owns the single visible horizontal bar.
    let header_scroll = scrollable(container(header).width(Length::Shrink))
        .id(results_header_scroll_id())
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(0).scroller_width(0),
        ))
        .width(Length::Fill);

    // Body: the data rows only. Shrink width so the grid takes just the columns'
    // combined width — letting it overflow the pane (and thus scroll) instead of
    // being compressed to fit.
    let mut grid = Column::new().spacing(0).width(Length::Shrink);
    for (row_idx, row_vals) in result.rows.iter().enumerate() {
        let mut r = Row::new().spacing(0).align_y(Alignment::Center);
        r = r.push(row_copy_cell(row_idx));
        for (i, v) in row_vals.iter().enumerate() {
            r = r.push(result_cell(v, id_cols.get(i).copied().unwrap_or(false)));
        }
        grid = grid.push(r);
    }

    let body_scroll = scrollable(grid)
        .id(results_body_scroll_id())
        .on_scroll(Message::DbResultsScrolled)
        .direction(scrollable::Direction::Both {
            vertical:   scrollable::Scrollbar::new(),
            horizontal: scrollable::Scrollbar::new(),
        })
        .width(Length::Fill)
        .height(Length::Fill);

    column![header_scroll, body_scroll]
        .spacing(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Scrollable id for the frozen results header (offset-synced to the body).
pub fn results_header_scroll_id() -> scrollable::Id {
    scrollable::Id::new("db-results-header")
}

/// Scrollable id for the results body (owns the visible scrollbars).
pub fn results_body_scroll_id() -> scrollable::Id {
    scrollable::Id::new("db-results-body")
}

/// The gutter cell leading each data row: a button that copies that one record
/// — labelled by the column names — in the format picked in the Results header.
fn row_copy_cell(row_idx: usize) -> Element<'static, Message> {
    // ❐ — the drop-shadowed square reads as "copy"; it is one of the few such
    // glyphs the bundled Noto Sans Symbols 2 actually carries.
    let copy = button(text("\u{2750}").font(ICON_FONT).size(10))
        .on_press(Message::DbCopyRow(row_idx))
        .padding([1, 4])
        .style(buttons::secondary);

    container(copy)
        .width(Length::Fixed(RESULT_GUTTER_WIDTH))
        .padding([3, 6])
        .style(cell_box)
        .into()
}

/// One results cell, a fixed width matching its column header (so cells line up
/// into a grid that scrolls horizontally) and bordered to form grid lines.
/// ID-column cells get a clickable (copy-on-press) value plus an explicit Copy
/// button; ordinary cells are plain text.
fn result_cell(value: &str, is_id: bool) -> Element<'static, Message> {
    let display: String = if value.chars().count() > 40 {
        format!("{}…", value.chars().take(40).collect::<String>())
    } else {
        value.to_string()
    };

    let inner: Element<'static, Message> = if is_id && value != "NULL" {
        let label = mouse_area(text(display).font(Font::MONOSPACE).size(11))
            .interaction(iced::mouse::Interaction::Pointer)
            .on_press(Message::DbCopyValue(value.to_string()));
        let copy = button(text("Copy").font(UI_FONT).size(9))
            .on_press(Message::DbCopyValue(value.to_string()))
            .padding([1, 5])
            .style(buttons::secondary);
        row![label, Space::with_width(Length::Fill), copy]
            .spacing(4)
            .align_y(Alignment::Center)
            .into()
    } else {
        text(display).font(Font::MONOSPACE).size(11).into()
    };

    container(inner)
        .width(Length::Fixed(RESULT_COL_WIDTH))
        .padding([3, 6])
        .style(cell_box)
        .into()
}

/// A column whose values are identifiers worth copying: exactly `id`, or any
/// `…_id` (case-insensitive). Kept deliberately narrow to avoid flagging
/// columns like `valid` or `width`.
fn is_id_column(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == "id" || n.ends_with("_id")
}

// ── styling ───────────────────────────────────────────────────────────────────

fn query_bar_bg(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(32, 32, 42))),
        border: Border { color: Color::from_rgb8(55, 55, 68), width: 0.0, radius: 0.0.into() },
        ..Default::default()
    }
}

/// Bordered box used for each builder column and the results pane.
fn panel_box(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(28, 28, 38))),
        border: Border { color: Color::from_rgb8(55, 55, 68), width: 1.0, radius: 4.0.into() },
        ..Default::default()
    }
}

/// Slightly darker inset behind the generated SQL.
fn sql_box_bg(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(22, 22, 30))),
        border: Border { color: Color::from_rgb8(55, 55, 68), width: 1.0, radius: 4.0.into() },
        ..Default::default()
    }
}

/// Header cell of the results table — filled, with grid-line borders.
fn header_cell_box(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(40, 40, 52))),
        border: Border { color: Color::from_rgb8(70, 70, 86), width: 1.0, radius: 0.0.into() },
        ..Default::default()
    }
}

/// Data cell of the results table — transparent fill, hairline grid borders.
fn cell_box(_theme: &Theme) -> container::Style {
    container::Style {
        border: Border { color: Color::from_rgb8(55, 55, 68), width: 1.0, radius: 0.0.into() },
        ..Default::default()
    }
}

/// A picked-field row in the reorder list (idle).
fn field_row_bg(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(34, 34, 44))),
        border: Border { color: Color::from_rgb8(55, 55, 68), width: 1.0, radius: 3.0.into() },
        ..Default::default()
    }
}

/// A picked-field row while it is being dragged — highlighted so the user can
/// see which field they have grabbed.
fn field_row_drag_bg(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb8(58, 58, 78))),
        border: Border { color: Color::from_rgb8(110, 110, 140), width: 1.0, radius: 3.0.into() },
        ..Default::default()
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disconnected_targets_are_the_connection_form() {
        let panel = DbPanel::default();
        assert_eq!(
            focus_targets(&panel, ""),
            vec![
                DbFocus::FormToggle, DbFocus::Reset, DbFocus::UseProxy,
                // host/port/database/user combo_boxes are native-Tab, not stops.
                DbFocus::Engine, DbFocus::Password, DbFocus::Connect,
            ],
        );
    }

    #[test]
    fn connected_targets_cover_the_builder_and_results() {
        let mut panel = DbPanel::default();
        panel.conn_state = ConnState::Connected;
        let t = focus_targets(&panel, "");
        // Connection header first, then the builder toggle, then the key builder
        // and results stops (combo_boxes / SQL editor / grid cells excluded).
        assert_eq!(&t[..2], &[DbFocus::FormToggle, DbFocus::Reset]);
        for want in [
            DbFocus::Disconnect,
            DbFocus::Row1Toggle, DbFocus::ModeBuilder, DbFocus::ModeSql,
            DbFocus::TablesSearch, DbFocus::TablesGroup,
            DbFocus::FilterAdd, DbFocus::Limit,
            DbFocus::QueryRun, DbFocus::QueryClear,
            DbFocus::ResultsFormat, DbFocus::CopyAll, DbFocus::Refresh,
        ] {
            assert!(t.contains(&want), "missing {want:?}");
        }
    }
}
