//! User preferences persisted as JSON at `$HOME/.frms/prefs.json`.
//! Designed to grow — add fields here, give them a sensible default in
//! `Default`, and they'll round-trip automatically.

use std::path::{Path, PathBuf};

use iced::Color;
use serde_json::{json, Value};

use crate::theme::{FontScale, Mode, Palette, TerminalFontScale, ThemeColors};

#[derive(Debug, Clone)]
pub struct Prefs {
    /// Default working directory for new sessions. When set, the new-session
    /// dialog opens with the picker rooted here instead of `$HOME`.
    pub dev_dir:             Option<PathBuf>,
    pub palette:             Palette,
    pub mode:                Mode,
    pub font_scale:          FontScale,
    pub terminal_font_scale: TerminalFontScale,
    /// Share the *optional* tier of anonymous telemetry ([`crate::telemetry`]) —
    /// feature usage, errors, crash reports. On by default; the user can turn it
    /// off in the Profile tab. It does not cover the essential install/launch
    /// counts, which always report. Hand-written `Default` below keeps this
    /// `true` (a derived `Default` would make it `false`, so a missing/corrupt
    /// prefs file would silently opt out).
    pub telemetry:           bool,
    /// Whether the user has seen the first-run telemetry notice. Until this is
    /// `true` the notice modal is shown, so the disclosure lands before any
    /// optional data is collected.
    pub telemetry_notice_ack: bool,
    /// Whether the user has accepted the Non-Disclosure Agreement. Until `true`,
    /// the first-run NDA modal blocks the app (declining exits). This is the
    /// cross-format acceptance that replaced the deb-only debconf gate.
    pub nda_accepted:        bool,
    /// User-chosen accent for things that want to stand apart from the
    /// palette: submodule directories in the file browser, and note and doc
    /// categories. It started as the submodule-folder color. Chosen in the
    /// Profile tab; defaults to the built-in violet.
    pub accent_tint:         Color,
    /// The "you are here" color: the gradient along the bottom of the selected
    /// project / agent tab, and the label of every agent tab whose tool is
    /// running. `None` follows the theme ([`ThemeColors::current`] — light
    /// yellow, or mint on Yellows); a color picked in the Profile tab
    /// overrides it for every theme. Applied in [`Prefs::colors`].
    pub active_color:        Option<Color>,
    /// Which AI CLI a new Build agent pane uses by default — the quick "New
    /// Agent" shortcut launches this tool, and the "+ Agent" picker lists it
    /// first. Chosen in the Profile tab; defaults to Claude Code.
    pub default_tool:        crate::agent::AiTool,
    /// User-defined AI CLIs added through the "+ Add tool" editor — the source of
    /// truth, registered into the live [`crate::agent`] registry at launch so
    /// they behave like the built-in tools. Empty for a user who adds none.
    pub custom_tools:        Vec<crate::agent::CustomToolDef>,
    /// When true, the "+ Agent" picker hides tools that aren't on `PATH`, so the
    /// user only sees CLIs they actually have installed. Off by default (all
    /// presets shown); flipping it on is the opt-in PATH auto-detect. Falls back
    /// to showing all tools if nothing is installed, so the picker never empties.
    pub filter_tools_to_installed: bool,
    /// How much of the project the native chat panes (Research/Chat) may touch.
    /// They run the same Claude Code harness as a Build pane, in the session's
    /// working directory, so this is the ceiling on what that harness is handed:
    /// read-only, read plus file edits, or the full set including the shell
    /// (the default — a chat pane is expected to do the work, not just describe
    /// it). Chosen in the Profile tab; see [`crate::chat_api::ChatAccess`].
    pub chat_access:         crate::chat_api::ChatAccess,
    /// Short `ls` options automatically applied in Terminals-tab shells, as a
    /// canonically-ordered subset of [`LS_FLAGS`] (e.g. `"lha"`). Each new shell
    /// aliases `ls` to `ls -<flags>`; empty leaves `ls` untouched. Always read
    /// and written through [`Prefs::ls_flag`] / [`Prefs::set_ls_flag`] so the
    /// order can't drift and make the same set of checkboxes round-trip
    /// differently.
    pub ls_flags:            String,
    /// Whether this machine is an immutable/atomic OS where day-to-day work
    /// happens inside containers — Fedora Silverblue's `toolbox`, or
    /// `distrobox` anywhere. When on, a pinned shell terminal remembers the
    /// container it was left in and re-enters it on the next launch, and the
    /// Terminals tab badges whichever container each shell is currently inside.
    /// When off, none of that surfaces and shells always come back on the host.
    ///
    /// Defaults to whether either tool is on `PATH` (see
    /// [`container_tool_installed`]), so Silverblue users get it without
    /// configuring anything and users on a conventional distro never see it —
    /// overridable in either direction from the Profile tab.
    pub immutable_system:    bool,
    /// Path to the service-account key the proxy authenticates with
    /// (`auth.json`). Empty means the proxy falls back to Application Default
    /// Credentials. Stored here, not in a script, so it is never hard-coded.
    pub cloud_sql_credentials: String,
    /// The app version the user last dismissed the "What's New" screen on.
    /// `None` for a fresh install (no screen shown until an upgrade).
    pub last_seen_version:   Option<String>,
    /// Root URL of the user's BookStack instance (e.g. `https://wiki.example.com`)
    /// for the optional notes sync. Empty when the user hasn't set one up — the
    /// whole feature is off until this and the token below are filled in, so a
    /// user with no BookStack never touches it. See [`crate::bookstack`].
    pub bookstack_url:          String,
    /// The `id` half of the BookStack API token (`Token <id>:<secret>`). Stored
    /// in plaintext in `prefs.json`, same as [`Prefs::cloud_sql_credentials`].
    pub bookstack_token_id:     String,
    /// The `secret` half of the BookStack API token.
    pub bookstack_token_secret: String,
    /// Name of the BookStack shelf frms files its books under. Defaults to
    /// `frms`; the user can point the sync at an existing shelf instead.
    pub bookstack_shelf:        String,
    /// Whether the code editor shows a line-number gutter down its left edge.
    /// A global editor preference, toggled from the editor header; off by
    /// default so the plain buffer is what a fresh install shows.
    pub show_line_numbers:      bool,
    /// Whether frms raises a desktop notification when an agent needs attention
    /// (a Build pane stops on a question, or a Research/Chat reply finishes)
    /// while frms isn't the window the user is looking at. On by default; the
    /// Profile tab's Notifications toggle is the opt-out.
    pub notifications:          bool,
    /// The move-highlight — the flash on a tab a keyboard shortcut just slid to
    /// a new slot (Alt+←/→ for projects, Alt+Shift+←/→ for agents). These four
    /// tune how loud it is, all from the Profile tab, since taste varies a lot:
    /// overall strength (how bright/opaque the lit tab gets), 0..1.
    pub flash_brightness:       f32,
    /// Flair: size of the glow halo around a flashing tab, 0..1.
    pub flash_width:            f32,
    /// How long the flash pulses before it fades out, in seconds.
    pub flash_seconds:          f32,
    /// Flash color; `None` follows the theme's active ("you are here") color.
    pub flash_color:            Option<Color>,
    /// Fill color of a note pinned to the current project in the Notes list.
    /// `None` follows the theme's `primary` — the palette's most-present shade.
    /// A pick in the Profile tab overrides it for every theme.
    pub note_pinned_color:      Option<Color>,
    /// Fill color of a global note (shown in every project) in the Notes list.
    /// `None` follows the theme's `tertiary` — the palette's faintest shade, so
    /// out of the box a global note reads as the quieter sibling of a pinned one.
    /// A pick in the Profile tab overrides it for every theme.
    pub note_global_color:      Option<Color>,
}

/// Defaults for the move-highlight, deliberately on the calm side — the flash
/// is a nudge, not a klaxon — and all turned up or down in the Profile tab.
pub const FLASH_BRIGHTNESS_DEFAULT: f32 = 0.55;
pub const FLASH_WIDTH_DEFAULT:      f32 = 0.45;
pub const FLASH_SECONDS_DEFAULT:    f32 = 2.0;
/// Range the Profile-tab pulse-length slider spans.
pub const FLASH_SECONDS_MIN: f32 = 0.5;
pub const FLASH_SECONDS_MAX: f32 = 5.0;

/// The Profile-tab colors set with the color picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickedColor {
    /// [`Prefs::accent_tint`].
    Accent,
    /// [`Prefs::active_color`].
    Active,
    /// [`Prefs::flash_color`].
    Flash,
    /// [`Prefs::note_pinned_color`].
    NotePinned,
    /// [`Prefs::note_global_color`].
    NoteGlobal,
}

/// True when a container tool frms knows how to re-enter is installed. Only
/// ever consulted for the *default* of [`Prefs::immutable_system`] — once the
/// user has saved prefs, their explicit choice wins whatever is on `PATH`.
fn container_tool_installed() -> bool {
    crate::port::shell::on_path("toolbox") || crate::port::shell::on_path("distrobox")
}

/// The `ls` short options the Profile tab offers, in the order they're shown
/// and assembled into the alias. `ls` treats these as an unordered set, so
/// fixing the order here is purely so a given set of checkboxes always produces
/// the same string in `prefs.json`.
pub const LS_FLAGS: [(char, &str); 5] = [
    ('l', "long listing"),
    ('h', "human-readable sizes"),
    ('a', "include dotfiles"),
    ('t', "newest first"),
    ('r', "reverse order"),
];

impl Default for Prefs {
    fn default() -> Self {
        Self {
            dev_dir:             None,
            palette:             Palette::default(),
            mode:                Mode::default(),
            font_scale:          FontScale::default(),
            terminal_font_scale: TerminalFontScale::default(),
            telemetry:           true,
            telemetry_notice_ack: false,
            nda_accepted:        false,
            accent_tint:         crate::ui::buttons::ACCENT_TINT,
            active_color:        None,
            default_tool:       crate::agent::AiTool::default(),
            custom_tools:       Vec::new(),
            filter_tools_to_installed: false,
            chat_access:         crate::chat_api::ChatAccess::default(),
            ls_flags:            String::new(),
            immutable_system:    container_tool_installed(),
            cloud_sql_credentials: String::new(),
            last_seen_version:   Some(crate::version::VERSION.to_string()),
            bookstack_url:          String::new(),
            bookstack_token_id:     String::new(),
            bookstack_token_secret: String::new(),
            bookstack_shelf:        DEFAULT_BOOKSTACK_SHELF.to_string(),
            show_line_numbers:      false,
            notifications:          true,
            flash_brightness:       FLASH_BRIGHTNESS_DEFAULT,
            flash_width:            FLASH_WIDTH_DEFAULT,
            flash_seconds:          FLASH_SECONDS_DEFAULT,
            flash_color:            None,
            note_pinned_color:      None,
            note_global_color:      None,
        }
    }
}

/// Default shelf name the notes sync files its books under. A first-run empty
/// `bookstack_shelf` also resolves to this, so the feature works out of the box
/// once the URL and token are set.
pub const DEFAULT_BOOKSTACK_SHELF: &str = "frms";

/// Keep only recognised flags, in [`LS_FLAGS`] order, without repeats. Applied
/// on load as well as on every toggle, so a hand-edited `prefs.json` can't feed
/// arbitrary text into the alias the shells run.
fn normalize_ls_flags(raw: &str) -> String {
    LS_FLAGS.iter()
        .map(|(f, _)| *f)
        .filter(|f| raw.contains(*f))
        .collect()
}

/// Parse a `#RRGGBB` (or bare `RRGGBB`) hex string into a color. Returns `None`
/// on any malformed input so callers can fall back to the default.
pub(crate) fn color_from_hex(s: &str) -> Option<Color> {
    let s = s.trim().strip_prefix('#').unwrap_or(s.trim());
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(Color::from_rgb8(r, g, b))
}

/// Format a color as an uppercase `#RRGGBB` hex string (alpha dropped — the
/// colors kept in prefs are always opaque).
pub(crate) fn color_to_hex(c: Color) -> String {
    let ch = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", ch(c.r), ch(c.g), ch(c.b))
}

fn prefs_path() -> Option<PathBuf> {
    Some(crate::port::dirs::config()?.join("prefs.json"))
}

/// Read the `custom_tools` array from a loaded prefs document into owned
/// [`CustomToolDef`]s. Entries missing a label or binary are skipped (there's
/// nothing to launch); a missing `models` array just yields no extra models (the
/// implicit `Default` is added at registration). Lenient by design — a
/// hand-edited or older prefs file should degrade, not wipe the whole load.
fn parse_custom_tools(v: &Value) -> Vec<crate::agent::CustomToolDef> {
    use crate::agent::{CustomModelDef, CustomToolDef, slugify};
    let Some(arr) = v.get("custom_tools").and_then(Value::as_array) else { return Vec::new(); };
    let mut out = Vec::new();
    for t in arr {
        let str_at = |k: &str| t.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
        let label  = str_at("label");
        let binary = str_at("binary");
        if label.is_empty() || binary.is_empty() {
            continue;
        }
        let mut token = str_at("token");
        if token.is_empty() {
            token = slugify(&label);
        }
        let models = t.get("models").and_then(Value::as_array).map(|ms| {
            ms.iter().filter_map(|m| {
                let ml = m.get("label").and_then(Value::as_str).unwrap_or("").trim().to_string();
                let arg = m.get("cli_arg").and_then(Value::as_str).unwrap_or("").trim().to_string();
                if ml.is_empty() {
                    return None;
                }
                let mut mtok = m.get("token").and_then(Value::as_str).unwrap_or("").trim().to_string();
                if mtok.is_empty() {
                    mtok = slugify(&ml);
                }
                Some(CustomModelDef { label: ml, token: mtok, cli_arg: arg })
            }).collect()
        }).unwrap_or_default();
        out.push(CustomToolDef {
            label,
            token,
            binary,
            install_command: str_at("install_command"),
            login_hint:      str_at("login_hint"),
            models,
        });
    }
    out
}

/// Serialise custom tools back to the JSON shape [`parse_custom_tools`] reads.
fn custom_tools_json(tools: &[crate::agent::CustomToolDef]) -> Value {
    Value::Array(tools.iter().map(|t| json!({
        "label":           t.label,
        "token":           t.token,
        "binary":          t.binary,
        "install_command": t.install_command,
        "login_hint":      t.login_hint,
        "models": t.models.iter().map(|m| json!({
            "label":   m.label,
            "token":   m.token,
            "cli_arg": m.cli_arg,
        })).collect::<Vec<_>>(),
    })).collect())
}

impl Prefs {
    pub fn load() -> Self {
        let Some(path)  = prefs_path()                               else { return Self::default(); };
        let Ok(bytes)   = std::fs::read(&path)                       else { return Self::default(); };
        let Ok(v)       = serde_json::from_slice::<Value>(&bytes)    else { return Self::default(); };

        // Register custom tools up front — `default_tool` (and later every saved
        // pane) resolves its tool by token through the live registry, so the
        // registry has to be populated before any of those lookups run.
        let custom_tools = parse_custom_tools(&v);
        for def in &custom_tools {
            crate::agent::register_custom_tool(def);
        }

        Self {
            custom_tools,
            dev_dir: v.get("dev_dir")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
            palette: v.get("palette")
                .and_then(Value::as_str)
                .and_then(Palette::from_str)
                .unwrap_or_default(),
            mode: v.get("mode")
                .and_then(Value::as_str)
                .and_then(Mode::from_str)
                .unwrap_or_default(),
            font_scale: v.get("font_scale")
                .and_then(Value::as_str)
                .and_then(FontScale::from_str)
                .unwrap_or_default(),
            terminal_font_scale: v.get("terminal_font_scale")
                .and_then(Value::as_str)
                .and_then(TerminalFontScale::from_str)
                .unwrap_or_default(),
            // Absent key → on (opt-out, not opt-in).
            telemetry: v.get("telemetry").and_then(Value::as_bool).unwrap_or(true),
            // Absent key → not yet acknowledged (show the first-run notice).
            telemetry_notice_ack: v.get("telemetry_notice_ack").and_then(Value::as_bool).unwrap_or(false),
            // Absent key → not yet accepted (show the NDA gate).
            nda_accepted: v.get("nda_accepted").and_then(Value::as_bool).unwrap_or(false),
            // Absent/invalid → the built-in violet default. `submodule_color`
            // is the key this setting shipped under before it grew past
            // submodule folders; still read so an older prefs file keeps the
            // color the user picked (the next save writes the new key).
            accent_tint: v.get("accent_tint")
                .or_else(|| v.get("submodule_color"))
                .and_then(Value::as_str)
                .and_then(color_from_hex)
                .unwrap_or(crate::ui::buttons::ACCENT_TINT),
            // Absent/invalid → follow the theme's own active color.
            active_color: v.get("active_color")
                .and_then(Value::as_str)
                .and_then(color_from_hex),
            // Absent/unknown → Claude Code (the original single tool).
            default_tool: v.get("default_tool")
                .and_then(Value::as_str)
                .and_then(crate::agent::AiTool::from_str)
                .unwrap_or_default(),
            // Absent → off (show every preset, no PATH filtering).
            filter_tools_to_installed: v.get("filter_tools_to_installed")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            // Absent/unknown → full access, matching a Build pane's reach.
            chat_access: v.get("chat_access")
                .and_then(Value::as_str)
                .and_then(crate::chat_api::ChatAccess::from_str)
                .unwrap_or_default(),
            // Absent → no flags, i.e. `ls` is left exactly as the shell has it.
            ls_flags: v.get("ls_flags")
                .and_then(Value::as_str)
                .map(normalize_ls_flags)
                .unwrap_or_default(),
            // Absent → fall back to detection, so an existing prefs file written
            // before this key still lights the feature up on Silverblue.
            immutable_system: v.get("immutable_system")
                .and_then(Value::as_bool)
                .unwrap_or_else(container_tool_installed),
            cloud_sql_credentials: v.get("cloud_sql_credentials")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_default(),
            last_seen_version: v.get("last_seen_version")
                .and_then(Value::as_str)
                .map(str::to_string),
            // All absent → the feature is simply off (empty config), which is
            // the right default for anyone without a BookStack instance.
            bookstack_url: v.get("bookstack_url")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_default(),
            bookstack_token_id: v.get("bookstack_token_id")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_default(),
            bookstack_token_secret: v.get("bookstack_token_secret")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_default(),
            // Absent/empty → the default shelf name.
            bookstack_shelf: v.get("bookstack_shelf")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| DEFAULT_BOOKSTACK_SHELF.to_string()),
            // Absent → off, i.e. the plain buffer with no gutter.
            show_line_numbers: v.get("show_line_numbers")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            // Absent → on; notifications are a help, not a surprise, and the
            // toggle is there to turn them off.
            notifications: v.get("notifications")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            // Absent/out-of-range → the calm built-in defaults.
            flash_brightness: v.get("flash_brightness")
                .and_then(Value::as_f64)
                .map(|f| (f as f32).clamp(0.1, 1.0))
                .unwrap_or(FLASH_BRIGHTNESS_DEFAULT),
            flash_width: v.get("flash_width")
                .and_then(Value::as_f64)
                .map(|f| (f as f32).clamp(0.0, 1.0))
                .unwrap_or(FLASH_WIDTH_DEFAULT),
            flash_seconds: v.get("flash_seconds")
                .and_then(Value::as_f64)
                .map(|f| (f as f32).clamp(FLASH_SECONDS_MIN, FLASH_SECONDS_MAX))
                .unwrap_or(FLASH_SECONDS_DEFAULT),
            // Absent/invalid → follow the theme's active color.
            flash_color: v.get("flash_color")
                .and_then(Value::as_str)
                .and_then(color_from_hex),
            // Absent/invalid → follow the theme (primary for pinned, tertiary
            // for global); a stored pick overrides it in every theme.
            note_pinned_color: v.get("note_pinned_color")
                .and_then(Value::as_str)
                .and_then(color_from_hex),
            note_global_color: v.get("note_global_color")
                .and_then(Value::as_str)
                .and_then(color_from_hex),
        }
    }

    pub fn save(&self) {
        let Some(path) = prefs_path() else { return; };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let v = json!({
            "dev_dir":             self.dev_dir.as_ref().map(|p| p.to_string_lossy().into_owned()),
            "palette":             self.palette.as_str(),
            "mode":                self.mode.as_str(),
            "font_scale":          self.font_scale.as_str(),
            "terminal_font_scale": self.terminal_font_scale.as_str(),
            "telemetry":           self.telemetry,
            "telemetry_notice_ack": self.telemetry_notice_ack,
            "nda_accepted":        self.nda_accepted,
            "accent_tint":         color_to_hex(self.accent_tint),
            "active_color":        self.active_color.map(color_to_hex),
            "default_tool":        self.default_tool.as_str(),
            "custom_tools":        custom_tools_json(&self.custom_tools),
            "filter_tools_to_installed": self.filter_tools_to_installed,
            "chat_access":         self.chat_access.as_str(),
            "ls_flags":            self.ls_flags,
            "immutable_system":    self.immutable_system,
            "cloud_sql_credentials": self.cloud_sql_credentials,
            "last_seen_version":    self.last_seen_version,
            "bookstack_url":          self.bookstack_url,
            "bookstack_token_id":     self.bookstack_token_id,
            "bookstack_token_secret": self.bookstack_token_secret,
            "bookstack_shelf":        self.bookstack_shelf,
            "show_line_numbers":      self.show_line_numbers,
            "notifications":          self.notifications,
            "flash_brightness":       self.flash_brightness,
            "flash_width":            self.flash_width,
            "flash_seconds":          self.flash_seconds,
            "flash_color":            self.flash_color.map(color_to_hex),
            "note_pinned_color":      self.note_pinned_color.map(color_to_hex),
            "note_global_color":      self.note_global_color.map(color_to_hex),
        });
        if let Ok(bytes) = serde_json::to_vec_pretty(&v) {
            let _ = std::fs::write(&path, bytes);
        }
    }

    /// Resolve the directory the new-session picker should open in.
    /// Falls back to `$HOME`, then `.`, if `dev_dir` is unset or invalid.
    pub fn new_session_start_dir(&self) -> PathBuf {
        if let Some(d) = self.dev_dir.as_deref() {
            if Path::new(d).is_dir() {
                return d.to_path_buf();
            }
        }
        crate::port::dirs::home().unwrap_or_else(|| PathBuf::from("."))
    }

    /// The theme's colors, with the user's [`Prefs::active_color`] (if they
    /// picked one) in place of the theme's own.
    pub fn colors(&self) -> ThemeColors {
        let mut colors = ThemeColors::for_theme(self.palette, self.mode);
        if let Some(c) = self.active_color {
            colors.current = c;
        }
        colors
    }

    /// The color `which` currently resolves to — the user's pick, or its
    /// default when they haven't made one.
    pub fn picked_color(&self, which: PickedColor) -> Color {
        match which {
            PickedColor::Accent => self.accent_tint,
            PickedColor::Active => self.colors().current,
            PickedColor::Flash  => self.flash_color.unwrap_or_else(|| self.colors().current),
            PickedColor::NotePinned => self.note_pinned_color.unwrap_or_else(|| self.colors().primary),
            PickedColor::NoteGlobal => self.note_global_color.unwrap_or_else(|| self.colors().tertiary),
        }
    }

    /// Whether the user has moved `which` off its default — i.e. whether a
    /// Reset has anything to undo. The accent is compared at `#RRGGBB`
    /// precision, since that is what a stored pick round-trips through.
    pub fn picked_color_is_custom(&self, which: PickedColor) -> bool {
        match which {
            PickedColor::Accent => {
                color_to_hex(self.accent_tint) != color_to_hex(crate::ui::buttons::ACCENT_TINT)
            }
            PickedColor::Active => self.active_color.is_some(),
            PickedColor::Flash  => self.flash_color.is_some(),
            PickedColor::NotePinned => self.note_pinned_color.is_some(),
            PickedColor::NoteGlobal => self.note_global_color.is_some(),
        }
    }

    /// Set `which`; `None` returns it to its default.
    pub fn set_picked_color(&mut self, which: PickedColor, color: Option<Color>) {
        match which {
            PickedColor::Accent => {
                self.accent_tint = color.unwrap_or(crate::ui::buttons::ACCENT_TINT);
            }
            PickedColor::Active => self.active_color = color,
            PickedColor::Flash  => self.flash_color = color,
            PickedColor::NotePinned => self.note_pinned_color = color,
            PickedColor::NoteGlobal => self.note_global_color = color,
        }
    }

    /// Whether the `ls` short option `flag` is switched on.
    pub fn ls_flag(&self, flag: char) -> bool {
        self.ls_flags.contains(flag)
    }

    /// Switch an `ls` short option on or off, re-normalising so the stored
    /// string stays in [`LS_FLAGS`] order.
    pub fn set_ls_flag(&mut self, flag: char, on: bool) {
        let mut raw: String = self.ls_flags.chars().filter(|c| *c != flag).collect();
        if on {
            raw.push(flag);
        }
        self.ls_flags = normalize_ls_flags(&raw);
    }

    /// Whether the optional BookStack notes sync is set up — a URL and both
    /// halves of the API token. The Sync affordance stays hidden until this is
    /// true, so a user without a BookStack instance never meets the feature.
    pub fn bookstack_configured(&self) -> bool {
        !self.bookstack_url.trim().is_empty()
            && !self.bookstack_token_id.trim().is_empty()
            && !self.bookstack_token_secret.trim().is_empty()
    }

    /// The connection config the sync engine needs. The shelf falls back to the
    /// default name when the field was cleared.
    pub fn bookstack_config(&self) -> crate::bookstack::Config {
        let shelf = self.bookstack_shelf.trim();
        crate::bookstack::Config {
            base_url:     self.bookstack_url.trim().to_string(),
            token_id:     self.bookstack_token_id.trim().to_string(),
            token_secret: self.bookstack_token_secret.trim().to_string(),
            shelf_name:   if shelf.is_empty() { DEFAULT_BOOKSTACK_SHELF.to_string() } else { shelf.to_string() },
        }
    }

    /// The command a new shell should alias `ls` to — `ls -lha` and friends —
    /// or `None` when no flags are picked and `ls` should be left alone.
    pub fn ls_command(&self) -> Option<String> {
        if self.ls_flags.is_empty() {
            return None;
        }
        Some(format!("ls -{}", self.ls_flags))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ls_flags_stay_in_canonical_order_however_they_were_toggled() {
        let mut p = Prefs::default();
        assert_eq!(p.ls_command(), None, "no flags → `ls` is left alone");

        // Toggled in reverse of the display order…
        for f in ['a', 'h', 'l'] {
            p.set_ls_flag(f, true);
        }
        assert_eq!(p.ls_flags, "lha");
        assert_eq!(p.ls_command().unwrap(), "ls -lha");

        // …and toggling one off leaves the rest in order.
        p.set_ls_flag('h', false);
        assert_eq!(p.ls_flags, "la");
        assert!(!p.ls_flag('h'));
    }

    #[test]
    fn hand_edited_flags_are_filtered_to_the_offered_set() {
        // Anything not in LS_FLAGS is dropped rather than reaching the alias.
        assert_eq!(normalize_ls_flags("l; rm -rf /"), "lr");
        assert_eq!(normalize_ls_flags("llll"), "l");
        assert_eq!(normalize_ls_flags(""), "");
    }
}
