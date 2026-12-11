//! Phrase 32: "The desktop is the home screen — one click to everything."
//!
//! The Rustix home screen: a text-mode desktop shell with an animated boot
//! splash, a wallpaper, a Windows 11-inspired centered taskbar (Start,
//! Search, pinned apps, clock), and a Start menu with a working search
//! filter. Windows open in panels; the full window manager (animations,
//! dragging, minimize) lands in phrase 33 and the apps in phrase 34.
//!
//! Every design decision traces to docs/UX-RESEARCH.md: good defaults,
//! familiar metaphors, feedback on every action, and an always-visible
//! exit hatch (the shell is never hidden from the user).

use crate::interrupts;
use crate::serial_println;
use crate::theme;
use crate::vga::{self, Color, ColorCode};
use crate::{fs, mouse, rtc};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use pc_keyboard::{DecodedKey, HandleControl, KeyCode, KeyState, Keyboard, ScancodeSet1, layouts};

pub const SCREEN_W: usize = 80;
pub const SCREEN_H: usize = 25;
/// The taskbar is the last row of the screen (Windows 11 style, but it
/// never hides: no auto-hide tricks here).
pub const BAR_Y: usize = SCREEN_H - 1;

/// Blink rhythm: cursor/selection blink flips twice per second (18.2 ticks/s).
const BLINK_HALF_PERIOD: u64 = 9;

/// An app that can be launched. The icon is a two-cell bracket glyph —
/// honest ASCII, no pretending this is a pixel GUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppKind {
    Files,
    Monitor,
    Notes,
    Calc,
    Settings,
    Store,
    About,
}

impl AppKind {
    /// All apps, in Start-menu order.
    pub const ALL: [AppKind; 7] = [
        AppKind::Files,
        AppKind::Monitor,
        AppKind::Notes,
        AppKind::Calc,
        AppKind::Settings,
        AppKind::Store,
        AppKind::About,
    ];

    pub fn name(self) -> &'static str {
        match self {
            AppKind::Files => "Files",
            AppKind::Monitor => "Monitor",
            AppKind::Notes => "Notes",
            AppKind::Calc => "Calc",
            AppKind::Settings => "Settings",
            AppKind::Store => "Store",
            AppKind::About => "About",
        }
    }

    /// Two-cell icon shown next to the name.
    pub fn icon(self) -> &'static str {
        match self {
            AppKind::Files => "[F]",
            AppKind::Monitor => "[M]",
            AppKind::Notes => "[N]",
            AppKind::Calc => "[=]",
            AppKind::Settings => "[S]",
            AppKind::Store => "[+]",
            AppKind::About => "[?]",
        }
    }

    /// One-line description in the Start menu (Windows: app subtitles).
    pub fn desc(self) -> &'static str {
        match self {
            AppKind::Files => "browse the filesystem",
            AppKind::Monitor => "procs, memory, pci",
            AppKind::Notes => "notes that persist",
            AppKind::Calc => "a small calculator",
            AppKind::Settings => "themes and wallpaper",
            AppKind::Store => "all installable apps",
            AppKind::About => "what this OS is",
        }
    }

    /// Default window geometry.
    pub fn size(self) -> (usize, usize) {
        match self {
            AppKind::Files => (46, 14),
            AppKind::Monitor => (42, 12),
            AppKind::Notes => (38, 12),
            AppKind::Calc => (22, 12),
            AppKind::Settings => (36, 12),
            AppKind::Store => (44, 12),
            AppKind::About => (42, 12),
        }
    }
}

/// One open window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub kind: AppKind,
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
    /// Hidden to the taskbar (phrase 33); restored on re-launch.
    pub minimized: bool,
}

/// What a taskbar button launches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskKind {
    Start,
    Search,
    App(AppKind),
}

/// A clickable taskbar button: hit-testing uses the same math as drawing
/// (this function is pure, so tests can verify the layout).
pub fn taskbar_buttons() -> Vec<(TaskKind, &'static str, usize, usize)> {
    let items: [(TaskKind, &str); 5] = [
        (TaskKind::Start, " Start "),
        (TaskKind::Search, " Search "),
        (TaskKind::App(AppKind::Files), " Files "),
        (TaskKind::App(AppKind::Monitor), " Monitor "),
        (TaskKind::App(AppKind::Settings), " Settings "),
    ];
    let cluster: usize = items.iter().map(|(_, l)| l.len()).sum();
    // keep the cluster clear of the clock on the right (8 cells + margin)
    let usable = SCREEN_W - 10;
    let mut col = usable.saturating_sub(cluster) / 2;
    items
        .iter()
        .map(|(kind, label)| {
            let here = (*kind, *label, col, label.len());
            col += label.len();
            here
        })
        .collect()
}

/// Files app state: where the user is and what is selected.
pub struct FilesState {
    pub cwd: Vec<String>,
    pub sel: usize,
    /// Viewing a file: (path display, content lines).
    pub view: Option<(String, Vec<String>)>,
}

/// Notes app state: the text buffer (loaded from /notes.txt once).
pub struct NotesState {
    pub buffer: Vec<String>,
    pub loaded: bool,
    pub saved: bool,
}

/// Calc app state: classic immediate-execution calculator.
pub struct CalcState {
    pub acc: i64,
    pub cur: String,
    pub op: Option<char>,
    pub fresh: bool,
    pub err: bool,
}

impl CalcState {
    pub fn new() -> Self {
        CalcState { acc: 0, cur: String::from("0"), op: None, fresh: true, err: false }
    }

    /// One button press (shared by keyboard and mouse paths; tested).
    pub fn press(&mut self, key: char) {
        match key {
            '0'..='9' => {
                if self.err {
                    return;
                }
                if self.fresh {
                    self.cur.clear();
                    self.fresh = false;
                }
                if self.cur.len() < 12 && !(self.cur == "0" && key == '0') {
                    self.cur.push(key);
                } else if self.cur == "0" {
                    self.cur = String::new();
                    self.cur.push(key);
                }
            }
            '+' | '-' | '*' | '/' => {
                if self.err {
                    return;
                }
                if self.op.is_some() && !self.fresh {
                    // there is a pending left operand: fold it in
                    self.compute();
                } else {
                    // first operand of the chain
                    self.acc = self.cur.parse().unwrap_or(0);
                }
                self.op = Some(key);
                self.fresh = true;
                self.err = false;
            }
            '=' | '\n' => {
                if self.op.is_some() && !self.fresh {
                    self.compute();
                    self.op = None;
                    self.fresh = true;
                }
            }
            'C' | 'c' => {
                *self = CalcState::new();
            }
            _ => {}
        }
    }

    /// Folds the current entry into the accumulator: acc = acc <op> cur.
    fn compute(&mut self) {
        let b: i64 = self.cur.parse().unwrap_or(0);
        self.acc = match self.op {
            Some('+') => self.acc.wrapping_add(b),
            Some('-') => self.acc.wrapping_sub(b),
            Some('*') => self.acc.wrapping_mul(b),
            Some('/') => {
                if b == 0 {
                    self.err = true;
                    self.cur = String::from("cannot / 0");
                    return;
                }
                self.acc.wrapping_div(b)
            }
            _ => b,
        };
        self.cur = format!("{}", self.acc);
        self.fresh = true;
    }
}

/// The desktop: owns the keyboard decode state, window list, Start menu,
/// toast queue, and theme. One instance lives in the kernel main loop.
pub struct Desktop {
    keyboard: Keyboard<layouts::Us104Key, ScancodeSet1>,
    /// Set when the user asks for the shell (Start menu, or a hotkey);
    /// the main loop reads and resets it.
    pub exit_to_shell: bool,
    theme: theme::Theme,
    windows: Vec<Window>,
    focused: Option<usize>,
    menu_open: bool,
    menu_sel: usize,
    menu_filter: String,
    prev_left: bool,
    ctrl_down: bool,
    alt_down: bool,
    /// Active title-bar drag: (window index, grab offset x, y).
    drag: Option<(usize, usize, usize)>,
    /// Alt+Tab switcher selection (index into visible windows).
    switcher: Option<usize>,
    /// Per-app state (phrase 34): real content for real windows.
    pub files: FilesState,
    pub notes: NotesState,
    pub calc: CalcState,
    /// Wallpaper pattern (phrase 35, persisted next to the theme).
    wall: theme::Pattern,
    /// Settings app: which theme row the keyboard is on.
    settings_sel: usize,
    /// First-run welcome overlay (shown until Enter; never again).
    welcome: bool,
    last_mouse: (i16, i16, bool),
    toast: Option<(String, u64)>,
    last_blink: u64,
}

impl Desktop {
    pub fn new() -> Self {
        Desktop {
            keyboard: Keyboard::new(
                ScancodeSet1::new(),
                layouts::Us104Key,
                HandleControl::Ignore,
            ),
            exit_to_shell: false,
            theme: theme::load(),
            windows: Vec::new(),
            focused: None,
            menu_open: false,
            menu_sel: 0,
            menu_filter: String::new(),
            prev_left: false,
            ctrl_down: false,
            alt_down: false,
            drag: None,
            switcher: None,
            files: FilesState { cwd: Vec::new(), sel: 0, view: None },
            notes: NotesState { buffer: Vec::new(), loaded: false, saved: false },
            calc: CalcState::new(),
            wall: theme::load_pattern(),
            settings_sel: 0,
            welcome: fs::kind_at(&[String::from("var"), String::from("firstboot")]).is_none(),
            last_mouse: (0, 0, false),
            toast: None,
            last_blink: 0,
        }
    }

    /// Enters the desktop (after the splash): paints everything and greets
    /// the user exactly once — the onboarding moment, never a nag.
    pub fn enter(&mut self) {
        // the Notes app and the Files browser expect /notes.txt; seed it
        // idempotently so the desktop never boots without it
        if fs::kind_at(&[String::from("notes.txt")]).is_none() {
            let empty: Vec<String> = Vec::new();
            let _ = fs::write_file(
                &empty,
                "/notes.txt",
                "Welcome to Rustix Notes!\nType here and press F2 to save.\n",
                false,
            );
        }
        serial_println!("desktop: home screen ready ({} theme)", self.theme.name);
        self.show_toast("Welcome to Rustix - Ctrl+Esc opens Start");
        self.render();
    }

    // ------------------------------------------------------------------
    // input paths
    // ------------------------------------------------------------------

    /// Feeds one scancode into the desktop's keyboard state machine.
    pub fn process_scancode(&mut self, scancode: u8) {
        let event = match self.keyboard.add_byte(scancode) {
            Ok(Some(event)) => Some(event),
            _ => None,
        };
        if let Some(event) = event {
            // pc_keyboard 0.7 does not expose modifier state on KeyEvent,
            // so Ctrl is tracked here from the control-key events themselves
            match (event.code, event.state) {
                (KeyCode::LControl, KeyState::Down) | (KeyCode::RControl, KeyState::Down) => {
                    self.ctrl_down = true
                }
                (KeyCode::LControl, KeyState::Up) | (KeyCode::RControl, KeyState::Up) => {
                    self.ctrl_down = false
                }
                (KeyCode::LAlt, KeyState::Down) => {
                    self.alt_down = true
                }
                (KeyCode::LAlt, KeyState::Up) => {
                    self.alt_down = false;
                    // releasing Alt commits the pending Alt+Tab choice
                    self.commit_switcher();
                }
                _ => {}
            }
            let ctrl = self.ctrl_down;
            let key = self.keyboard.process_keyevent(event);
            match key {
                Some(DecodedKey::Unicode(ch)) => self.key_char(ch),
                Some(DecodedKey::RawKey(code)) => self.key_raw(code, ctrl),
                None => {}
            }
            self.render();
        }
    }

    fn key_raw(&mut self, code: KeyCode, ctrl: bool) {
        if self.welcome {
            if code == KeyCode::Escape {
                self.dismiss_welcome();
            }
            return;
        }
        if self.menu_open {
            match code {
                KeyCode::ArrowUp => {
                    self.menu_sel = self.menu_sel.saturating_sub(1);
                }
                KeyCode::ArrowDown => {
                    let max = self.filtered_apps().len();
                    if self.menu_sel < max {
                        self.menu_sel += 1;
                    }
                }
                KeyCode::Escape => self.close_menu(),
                _ => {}
            }
            return;
        }
        if code == KeyCode::Escape {
            // Esc closes the focused window — one obvious way out.
            if let Some(idx) = self.focused {
                self.close_window(idx);
            }
            return;
        }
        // Ctrl+Left/Right/Up move the focused window; Ctrl+Down minimizes
        // (the Windows Win+Down habit, keyboard-only edition)
        if ctrl && self.focused.is_some() && !self.menu_open {
            let idx = self.focused.unwrap();
            match code {
                KeyCode::ArrowLeft => self.move_window(idx, -2, 0),
                KeyCode::ArrowRight => self.move_window(idx, 2, 0),
                KeyCode::ArrowUp => self.move_window(idx, 0, -1),
                KeyCode::ArrowDown => self.minimize_window(idx),
                _ => {}
            }
            return;
        }
        // app keyboard paths: the focused window gets the arrows / F-keys
        if let Some(idx) = self.focused {
            let kind = self.windows[idx].kind;
            if kind == AppKind::Files {
                self.files_key_raw(code);
            } else if kind == AppKind::Notes && code == KeyCode::F2 {
                self.notes_save();
            } else if kind == AppKind::Settings {
                match code {
                    KeyCode::ArrowUp => {
                        self.settings_sel = self.settings_sel.saturating_sub(1)
                    }
                    KeyCode::ArrowDown => {
                        if self.settings_sel + 1 < theme::PRESETS.len() {
                            self.settings_sel += 1;
                        }
                    }
                    KeyCode::ArrowLeft => self.cycle_pattern(false),
                    KeyCode::ArrowRight => self.cycle_pattern(true),
                    _ => {}
                }
            }
        }
    }

    /// Clamps a window position into the desktop (pure; tests cover it).
    pub fn clamp_pos(x: isize, y: isize, w: usize, h: usize) -> (usize, usize) {
        let max_x = (SCREEN_W - w) as isize;
        let max_y = (BAR_Y - 1 - h) as isize;
        let x = x.clamp(0, max_x.max(0)) as usize;
        let y = y.clamp(0, max_y.max(0)) as usize;
        (x, y)
    }

    fn move_window(&mut self, idx: usize, dx: isize, dy: isize) {
        if idx >= self.windows.len() {
            return;
        }
        let w = self.windows[idx];
        let (nx, ny) = Self::clamp_pos(w.x as isize + dx, w.y as isize + dy, w.w, w.h);
        let win = &mut self.windows[idx];
        win.x = nx;
        win.y = ny;
        serial_println!("desktop: moved {} window to ({},{})", win.kind.name(), nx, ny);
    }

    fn key_char(&mut self, ch: char) {
        // first-run overlay swallows everything except Enter/Esc
        if self.welcome {
            if ch == '\n' || ch == '\x1b' {
                self.dismiss_welcome();
            }
            return;
        }
        // pc_keyboard's Us104Key layout decodes Escape to Unicode 0x1B,
        // so ALL Escape handling lives here, not in key_raw
        if ch == '\x1b' {
            if self.ctrl_down {
                // Ctrl+Esc toggles Start (the classic, always discoverable)
                self.toggle_menu();
            } else if self.menu_open {
                self.close_menu();
            } else if let Some(idx) = self.focused {
                // Esc closes the focused window — one obvious way out
                self.close_window(idx);
            }
            return;
        }
        if ch == '\t' {
            if self.alt_down {
                self.cycle_switcher();
            } else if !self.menu_open {
                self.cycle_focus();
            }
            return;
        }
        // app keyboard paths: the focused window gets the typing
        if !self.menu_open {
            if let Some(idx) = self.focused {
                let kind = self.windows[idx].kind;
                match kind {
                    AppKind::Files => self.files_key_char(ch),
                    AppKind::Notes => self.notes_key_char(ch),
                    AppKind::Settings => {
                        if ch == '\n' {
                            let name = theme::PRESETS[self.settings_sel].name;
                            self.apply_preset(&name);
                        }
                    }
                    AppKind::Calc => {
                        let key = match ch {
                            '\n' => '=',
                            '\u{8}' => 'C',
                            c => c,
                        };
                        self.calc.press(key);
                        if key == '=' {
                            serial_println!("calc: = {}", self.calc.cur);
                        }
                    }
                    _ => {}
                }
                self.render();
                return;
            }
        }
        if self.menu_open {
            match ch {
                '\n' => self.launch_selected(),
                '\u{8}' => {
                    self.menu_filter.pop();
                    self.menu_sel = 0;
                }
                c if c.is_ascii_graphic() => {
                    if self.menu_filter.len() < 20 {
                        for lc in c.to_lowercase() {
                            self.menu_filter.push(lc);
                        }
                        self.menu_sel = 0;
                    }
                }
                _ => {}
            }
        }
    }

    // ------------------------------------------------------------------
    // Start menu
    // ------------------------------------------------------------------

    /// Apps matching the search filter (name, icon word, or description).
    /// Pure: tests call this without touching the screen.
    pub fn filtered_apps(&self) -> Vec<AppKind> {
        let filter = self.menu_filter.trim().to_lowercase();
        if filter.is_empty() {
            return AppKind::ALL.to_vec();
        }
        AppKind::ALL
            .iter()
            .copied()
            .filter(|k| {
                format!("{} {} {}", k.name(), k.icon(), k.desc()).to_lowercase().contains(&filter)
            })
            .collect()
    }

    fn toggle_menu(&mut self) {
        if self.menu_open {
            self.close_menu();
        } else {
            self.open_menu();
        }
    }

    fn open_menu(&mut self) {
        self.menu_filter.clear();
        self.menu_sel = 0;
        self.menu_open = true;
        serial_println!("desktop: start menu open");
        // Windows 11's Start menu "pops up from the bottom": play a short
        // slide-up so the click feels acknowledged (UX-RESEARCH §2).
        let (x, y, w, h) = self.menu_rect();
        self.render();
        for grow in 2..=h {
            self.draw_menu_clipped(x, y + h - grow, w, grow);
            interrupts::sleep_ms(14);
        }
        self.render();
    }

    fn close_menu(&mut self) {
        self.menu_open = false;
        serial_println!("desktop: start menu closed");
        self.render();
    }

    /// Geometry of the Start menu: bottom-anchored above the taskbar,
    /// horizontally centered (Windows 11).
    fn menu_rect(&self) -> (usize, usize, usize, usize) {
        let w = 38;
        let h = 13;
        let x = (SCREEN_W - w) / 2;
        let y = BAR_Y - h;
        (x, y, w, h)
    }

    fn launch_selected(&mut self) {
        let apps = self.filtered_apps();
        if self.menu_sel < apps.len() {
            let kind = apps[self.menu_sel];
            self.launch(kind);
        } else {
            // the last row is always "Exit to shell"
            self.close_menu();
            serial_println!("desktop: exit to shell requested");
            self.exit_to_shell = true;
        }
    }

    // ------------------------------------------------------------------
    // windows
    // ------------------------------------------------------------------

    /// Opens an app window (single instance per app: launching twice just
    /// focuses the open one — like taskbar clicks in Windows).
    pub fn launch(&mut self, kind: AppKind) {
        self.menu_open = false;
        if let Some(idx) = self.windows.iter().position(|w| w.kind == kind) {
            self.raise(idx);
            let top = self.windows.len() - 1;
            if self.windows[top].minimized {
                self.windows[top].minimized = false;
                serial_println!("desktop: restored {} window", kind.name());
            } else {
                serial_println!("desktop: focused open {} window", kind.name());
            }
            return;
        }
        let (w, h) = kind.size();
        let count = self.windows.len();
        // cascade new windows so two windows are both visible
        let x = 2 + (count % 4) * 3;
        let y = 1 + (count % 4);
        let (x, y) = Self::clamp_pos(x as isize, y as isize, w, h);
        self.windows.push(Window { kind, x, y, w, h, minimized: false });
        self.focused = Some(self.windows.len() - 1);
        if kind == AppKind::Notes && !self.notes.loaded {
            self.notes.loaded = true;
            if let Ok(text) = fs::read_file(&Vec::new(), "/notes.txt") {
                self.notes.buffer = text.lines().map(String::from).collect();
            }
        }
        serial_println!("desktop: opened {} window", kind.name());
        let idx = self.windows.len() - 1;
        self.animate_open(idx);
        self.show_toast(&format!("{} opened", kind.name()));
    }

    /// The window grows out of its title strip over four frames.
    fn animate_open(&mut self, idx: usize) {
        let h = self.windows[idx].h;
        for rows in [2usize, h / 3, 2 * h / 3, h].iter() {
            let rows = *rows;
            self.render_except(idx);
            self.draw_window_clipped(idx, rows);
            interrupts::sleep_ms(18);
        }
        self.render();
    }

    fn raise(&mut self, idx: usize) {
        if idx < self.windows.len() {
            let w = self.windows.remove(idx);
            self.windows.push(w);
            self.focused = Some(self.windows.len() - 1);
        }
    }

    fn close_window(&mut self, idx: usize) {
        if idx >= self.windows.len() {
            return;
        }
        let kind = self.windows[idx].kind;
        if !self.windows[idx].minimized {
            // the window shrinks away before it dies (feedback on exit)
            let h = self.windows[idx].h;
            for rows in [h, h * 2 / 3, h / 3, 2].iter() {
                let rows = *rows;
                self.render_except(idx);
                self.draw_window_clipped(idx, rows);
                interrupts::sleep_ms(16);
            }
        }
        self.windows.remove(idx);
        self.focused = self.windows.len().checked_sub(1);
        serial_println!("desktop: closed {} window", kind.name());
        self.render();
    }

    fn minimize_window(&mut self, idx: usize) {
        if idx >= self.windows.len() || self.windows[idx].minimized {
            return;
        }
        let kind = self.windows[idx].kind;
        let h = self.windows[idx].h;
        for rows in [h, h * 2 / 3, h / 3, 2].iter() {
            let rows = *rows;
            self.render_except(idx);
            self.draw_window_clipped(idx, rows);
            interrupts::sleep_ms(16);
        }
        self.windows[idx].minimized = true;
        if self.focused == Some(idx) {
            self.focused = self.visible_windows().last().copied();
        }
        serial_println!("desktop: minimized {} window", kind.name());
        self.render();
    }

    /// Indices of windows that are not minimized, in z-order.
    fn visible_windows(&self) -> Vec<usize> {
        self.windows
            .iter()
            .enumerate()
            .filter(|(_, w)| !w.minimized)
            .map(|(i, _)| i)
            .collect()
    }

    /// Plain Tab: cycle focus across visible windows.
    fn cycle_focus(&mut self) {
        let visible = self.visible_windows();
        if visible.len() < 2 {
            return;
        }
        let cur = match self.focused {
            Some(i) => visible.iter().position(|&v| v == i).unwrap_or(0),
            None => 0,
        };
        let next = visible[(cur + 1) % visible.len()];
        self.raise(next);
    }

    /// Alt+Tab: open or advance the switcher overlay.
    fn cycle_switcher(&mut self) {
        let visible = self.visible_windows();
        if visible.is_empty() {
            return;
        }
        let next = match self.switcher {
            None => {
                self.switcher = Some(0);
                0
            }
            Some(i) => {
                let n = (i + 1) % visible.len();
                self.switcher = Some(n);
                n
            }
        };
        if let Some(&idx) = visible.get(next) {
            serial_println!("desktop: switcher on {}", self.windows[idx].kind.name());
        }
        self.render();
    }

    /// Releasing Alt commits the switcher selection.
    fn commit_switcher(&mut self) {
        if let Some(sel) = self.switcher.take() {
            let visible = self.visible_windows();
            if let Some(&idx) = visible.get(sel) {
                // capture the name first: raise() moves the window to the
                // top of the z-order, which invalidates the index
                let name = self.windows[idx].kind.name();
                self.raise(idx);
                serial_println!("desktop: switched to {} window", name);
                self.render();
            }
        }
    }

    // ------------------------------------------------------------------
    // mouse
    // ------------------------------------------------------------------

    /// Polls the PS/2 mouse: press starts actions/drags, holding moves the
    /// dragged window, release ends the drag. Renders when anything changed.
    pub fn poll_mouse(&mut self) {
        let m = mouse::state();
        let now = (m.x, m.y, m.left);
        let changed = now != self.last_mouse;
        self.last_mouse = now;
        let press = m.left && !self.prev_left;
        let release = !m.left && self.prev_left;
        self.prev_left = m.left;
        if press {
            self.press(m.x as usize, m.y as usize);
        } else if m.left {
            self.drag_step(m.x as usize, m.y as usize);
        }
        if release {
            self.drag = None;
        }
        if changed {
            self.render();
        }
    }

    fn press(&mut self, cx: usize, cy: usize) {
        if self.welcome {
            self.dismiss_welcome();
            return;
        }
        // 1. taskbar buttons
        if cy == BAR_Y {
            for (kind, _, col, w) in taskbar_buttons() {
                if cx >= col && cx < col + w {
                    match kind {
                        TaskKind::Start => self.toggle_menu(),
                        TaskKind::Search => {
                            self.menu_filter.clear();
                            self.menu_sel = 0;
                            self.open_menu();
                        }
                        TaskKind::App(k) => self.launch(k),
                    }
                    return;
                }
            }
            return;
        }
        // 2. start menu
        if self.menu_open {
            let (x, y, w, h) = self.menu_rect();
            if cx >= x && cx < x + w && cy >= y && cy < y + h {
                let apps = self.filtered_apps();
                let row = cy - y;
                if row >= 3 && row < 3 + apps.len() + 1 {
                    self.menu_sel = row - 3;
                    self.launch_selected();
                }
                return;
            }
            self.close_menu();
            return;
        }
        // 3. windows: topmost first; [X] closes, [–] minimizes, title drags
        for idx in (0..self.windows.len()).rev() {
            let win = self.windows[idx];
            if cx >= win.x && cx < win.x + win.w && cy >= win.y && cy < win.y + win.h {
                if self.focused != Some(idx) {
                    self.raise(idx);
                }
                if cy == win.y {
                    let close_col = win.x + win.w.saturating_sub(4);
                    let min_col = win.x + win.w.saturating_sub(8);
                    if cx >= close_col && cx < close_col + 2 {
                        self.close_window(idx);
                    } else if cx >= min_col && cx < min_col + 2 {
                        self.minimize_window(idx);
                    } else {
                        // grab the title bar: start a drag
                        self.drag = Some((idx, cx - win.x, cy - win.y));
                    }
                } else if cy > win.y {
                    // content clicks: Files selects rows, Calc presses buttons
                    match win.kind {
                        AppKind::Files => {
                            let row = cy - win.y - 2;
                            if row < self.files_entries().len() && row < win.h - 5 {
                                self.files.sel = row;
                            }
                        }
                        AppKind::Calc => {
                            if let Some(key) = self.calc_button_at(cx, cy, win.x, win.y) {
                                self.calc.press(key);
                                if key == '=' {
                                    serial_println!("calc: = {}", self.calc.cur);
                                }
                            }
                        }
                        AppKind::Settings => {
                            // theme rows sit at content rows 1..4
                            let row = cy - win.y - 3;
                            if row < theme::PRESETS.len() {
                                self.settings_sel = row;
                                let name = theme::PRESETS[row].name;
                                self.apply_preset(&name);
                            } else {
                                self.cycle_pattern(true);
                            }
                        }
                        _ => {}
                    }
                }
                return;
            }
        }
    }

    /// One mouse-move step while a title-bar drag is active.
    fn drag_step(&mut self, cx: usize, cy: usize) {
        if let Some((idx, gx, gy)) = self.drag {
            if idx < self.windows.len() {
                let w = self.windows[idx];
                let (nx, ny) = Self::clamp_pos(
                    cx as isize - gx as isize,
                    cy as isize - gy as isize,
                    w.w,
                    w.h,
                );
                let win = &mut self.windows[idx];
                win.x = nx;
                win.y = ny;
            }
        }
    }

    // ------------------------------------------------------------------
    // idle housekeeping
    // ------------------------------------------------------------------

    /// Called when no input is pending: drives blink and toast expiry.
    pub fn on_idle(&mut self) {
        let ticks = interrupts::ticks();
        let blink = (ticks / BLINK_HALF_PERIOD) % 2;
        if blink != self.last_blink {
            self.last_blink = blink;
            self.render();
        }
        if let Some((_, expiry)) = self.toast {
            if ticks >= expiry {
                self.toast = None;
                self.render();
            }
        }
    }

    /// Shows a transient notification (bottom-right, Windows toast style).
    /// Notifications appear once and disappear — the anti-nag rule from
    /// UX-RESEARCH §4.
    pub fn show_toast(&mut self, msg: &str) {
        let expiry = interrupts::ticks() + 5 * 18;
        self.toast = Some((String::from(msg), expiry));
        self.render();
    }

    // ------------------------------------------------------------------
    // rendering
    // ------------------------------------------------------------------

    /// Full repaint: wallpaper, windows, menu, toast, taskbar, cursor.
    /// Cheap by kernel standards (2000 cells) and immune to artifacts.
    pub fn render(&mut self) {
        self.render_layers(None);
    }

    /// Renders everything except window `skip` (used by the animations so
    /// the animating window can be drawn clipped on top of the rest).
    fn render_except(&mut self, skip: usize) {
        self.render_layers(Some(skip));
        self.paint_taskbar_and_cursor();
    }

    /// Wallpaper + windows + menu + toast (no taskbar/cursor: the
    /// animations repaint those once at the end).
    fn render_layers(&mut self, skip: Option<usize>) {
        let t = self.theme;
        // 1. wallpaper: the user's pattern — calm texture, not noise
        vga::fill(t.wall_bg);
        if self.wall.ch != b' ' {
            for row in (0..BAR_Y).step_by(self.wall.step) {
                for col in (0..SCREEN_W).step_by(self.wall.step) {
                    vga::write_cell(col, row, self.wall.ch, t.wall_fg, t.wall_bg);
                }
            }
        }
        // faint brand mark top-left: the desktop belongs to someone
        vga::write_text_at(1, 0, "rustix", Color::DarkGray, t.wall_bg);

        // 2. windows, bottom to top
        let count = self.windows.len();
        for idx in 0..count {
            if skip != Some(idx) {
                self.draw_window(idx);
            }
        }

        // 3. start menu overlay
        if self.menu_open {
            let (x, y, w, h) = self.menu_rect();
            self.draw_menu_at(x, y, w, h);
        }

        // 3b. Alt+Tab switcher overlay
        if self.switcher.is_some() {
            self.draw_switcher();
        }

        // 3c. first-run welcome overlay (the onboarding moment, once)
        if self.welcome {
            self.draw_welcome();
        }

        // 4. toast (transient notification strip, bottom-right)
        let ticks = interrupts::ticks();
        if let Some((msg, expiry)) = &self.toast {
            if ticks < *expiry && !self.menu_open {
                let text = format!("[ {} ]", msg);
                let col = SCREEN_W.saturating_sub(text.len() + 1);
                vga::write_text_at(col, BAR_Y - 2, &text, t.accent_fg, t.accent);
            }
        }

        self.paint_taskbar_and_cursor();
    }

    /// Taskbar + cursor: the last layer of every paint.
    fn paint_taskbar_and_cursor(&mut self) {
        let t = self.theme;
        self.draw_taskbar();
        let ticks = interrupts::ticks();
        // cursor: a blinking block — the desk is alive even at rest
        let m = mouse::state();
        if (ticks / BLINK_HALF_PERIOD) % 2 == 0 {
            vga::write_cell_code(
                m.x as usize,
                m.y as usize,
                0xdb,
                ColorCode::new(Color::White, Color::Black),
            );
        }
    }

    /// First-run overlay: the six shortcuts that matter, once. Writes
    /// /var/firstboot so it never nags again (the anti-nag rule).
    fn draw_welcome(&mut self) {
        let t = self.theme;
        let w = 44;
        let h = 11;
        let x = (SCREEN_W - w) / 2;
        let y = (BAR_Y - h) / 2;
        vga::draw_panel(x, y, w, h, " Welcome to Rustix ", t.accent_fg, t.menu_bg);
        let lines = [
            "A tiny OS in pure Rust - this is your home screen.",
            "",
            "  Ctrl+Esc   open Start (then just type to search)",
            "  Alt+Tab    switch windows",
            "  Ctrl+arrows  move / minimize the focused window",
            "  Esc        close the focused window",
            "  F1         help (all shortcuts)",
            "",
            "     press Enter to start - this tip won't repeat",
        ];
        for (i, line) in lines.iter().enumerate() {
            vga::write_text_at(x + 2, y + 1 + i, line, t.win_fg, t.menu_bg);
        }
    }

    fn dismiss_welcome(&mut self) {
        self.welcome = false;
        let empty: Vec<String> = Vec::new();
        let var: Vec<String> = vec![String::from("var")];
        if fs::kind_at(&var).is_none() {
            fs::mkdir(&empty, "/var").ok();
        }
        fs::write_file(&empty, "/var/firstboot", "seen\n", false).ok();
        serial_println!("welcome: dismissed");
        self.render();
        self.show_toast("Ctrl+Esc opens Start - happy exploring");
    }

    /// Settings: cycles the wallpaper pattern (Left/Right) and applies
    /// theme presets (Enter on a row).
    fn apply_preset(&mut self, name: &str) {
        self.theme = theme::by_name(name);
        match theme::save(&self.theme, &self.wall) {
            Ok(()) => {
                serial_println!("settings: theme {} applied", name);
                self.show_toast(&format!("Theme: {}", self.theme.name));
            }
            Err(e) => self.show_toast(&format!("settings: {}", e)),
        }
        self.render();
    }

    fn cycle_pattern(&mut self, forward: bool) {
        let names: Vec<&str> = theme::PATTERNS.iter().map(|p| p.name).collect();
        let cur = names.iter().position(|n| *n == self.wall.name).unwrap_or(0);
        let next = if forward {
            (cur + 1) % names.len()
        } else {
            (cur + names.len() - 1) % names.len()
        };
        self.wall = theme::PATTERNS[next];
        match theme::save(&self.theme, &self.wall) {
            Ok(()) => {
                serial_println!("settings: pattern {} applied", self.wall.name);
                self.show_toast(&format!("Wallpaper: {}", self.wall.name));
            }
            Err(e) => self.show_toast(&format!("settings: {}", e)),
        }
        self.render();
    }

    /// The Settings app body (phrase 35): themes with Enter, patterns with
    /// Left/Right — everything revertible, nothing buried.
    fn draw_settings(&mut self, cx: usize, cy: usize, w: usize, h: usize) {
        let t = self.theme;
        vga::write_text_at(
            cx,
            cy,
            "Theme (enter applies, instantly revertible):",
            Color::DarkGray,
            t.win_bg,
        );
        for (i, preset) in theme::PRESETS.iter().enumerate() {
            let active = preset.name == self.theme.name;
            let (fg, bg) = if active {
                (t.accent_fg, t.accent)
            } else {
                (t.win_fg, t.win_bg)
            };
            let label = format!(" {} {}", preset.icon_of(), preset.name);
            for (j, b) in label.bytes().enumerate() {
                vga::write_cell_code(cx + j, cy + 1 + i, b, ColorCode::new(fg, bg));
            }
        }
        let pattern_row = format!(
            "Wallpaper: {} (left/right cycles)",
            self.wall.name
        );
        vga::write_text_at(cx, cy + 6, &pattern_row[..pattern_row.len().min(w - 4)], t.win_fg, t.win_bg);
        let _ = h;
        vga::write_text_at(cx, cy + 8, "Click a theme or use the keyboard.", Color::DarkGray, t.win_bg);
    }

    /// Alt+Tab overlay: centered panel listing visible windows.
    fn draw_switcher(&mut self) {
        let t = self.theme;
        let visible = self.visible_windows();
        if visible.is_empty() {
            return;
        }
        let w = 34;
        let h = visible.len() + 3;
        let x = (SCREEN_W - w) / 2;
        let y = (BAR_Y - h) / 2;
        vga::draw_panel(x, y, w, h, " Switch windows ", t.accent_fg, t.menu_bg);
        let sel = self.switcher.unwrap_or(0);
        for (row, &idx) in visible.iter().enumerate() {
            let kind = self.windows[idx].kind;
            let selected = row == sel;
            let (fg, bg) = if selected {
                (t.accent_fg, t.accent)
            } else {
                (t.win_fg, t.menu_bg)
            };
            let text = format!(" {} {:<10}{}", kind.icon(), kind.name(), "Alt+Tab to switch");
            for (i, b) in text.bytes().enumerate() {
                vga::write_cell_code(x + 1 + i, y + 2 + row, b, ColorCode::new(fg, bg));
            }
        }
    }

    fn draw_taskbar(&mut self) {
        let t = self.theme;
        vga::fill_row(BAR_Y, t.bar_bg);
        for (kind, label, col, _w) in taskbar_buttons() {
            let state = match kind {
                TaskKind::App(k) => match self.windows.iter().find(|win| win.kind == k) {
                    Some(win) if !win.minimized => 1,      // open: accent
                    Some(_) => 2,                          // minimized: dim
                    None => 0,                             // closed: plain
                },
                TaskKind::Start => usize::from(self.menu_open),
                TaskKind::Search => 0,
            };
            let (fg, bg) = match state {
                1 => (t.accent_fg, t.accent),
                2 => (t.bar_bg, t.bar_fg),
                _ => (t.bar_fg, t.bar_bg),
            };
            for (i, b) in label.bytes().enumerate() {
                vga::write_cell_code(col + i, BAR_Y, b, ColorCode::new(fg, bg));
            }
        }
        // clock on the right: always there, always right (habit loop)
        let dt = rtc::datetime();
        let clock = format!(" {:02}:{:02} ", dt.hour, dt.minute);
        let col = SCREEN_W - clock.len();
        for (i, b) in clock.bytes().enumerate() {
            vga::write_cell_code(col + i, BAR_Y, b, ColorCode::new(t.bar_fg, t.bar_bg));
        }
    }

    fn draw_window(&mut self, idx: usize) {
        self.draw_window_clipped(idx, self.windows[idx].h);
    }

    /// Draws a window clipped to its top `clip_rows` rows — the primitive
    /// behind the open/close/minimize animations (phrase 33).
    fn draw_window_clipped(&mut self, idx: usize, clip_rows: usize) {
        let t = self.theme;
        let win = self.windows[idx];
        let rows = clip_rows.min(win.h);
        let focused = self.focused == Some(idx);
        // body panel first, then the title strip painted INSIDE the top
        // border segment (so the border corners stay intact)
        vga::draw_panel(win.x, win.y, win.w, rows, "", t.win_fg, t.win_bg);
        let (fg, bg) = if focused {
            (t.accent_fg, t.accent)
        } else {
            (t.bar_fg, t.bar_bg)
        };
        for col in win.x + 1..win.x + win.w - 1 {
            vga::write_cell_code(col, win.y, b' ', ColorCode::new(fg, bg));
        }
        let title = format!(" {} {} ", win.kind.icon(), win.kind.name());
        for (i, b) in title.bytes().enumerate() {
            if i + 1 < win.w - 9 {
                vga::write_cell_code(win.x + 1 + i, win.y, b, ColorCode::new(fg, bg));
            }
        }
        let close = "[X]";
        let close_col = win.x + win.w - close.len() - 1;
        for (i, b) in close.bytes().enumerate() {
            vga::write_cell_code(close_col + i, win.y, b, ColorCode::new(fg, bg));
        }
        // [–] minimize button next to [X] (Windows title-bar habit)
        let mini = "[-]";
        let mini_col = win.x + win.w - mini.len() - 5;
        for (i, b) in mini.bytes().enumerate() {
            vga::write_cell_code(mini_col + i, win.y, b, ColorCode::new(fg, bg));
        }
        // body content only when the clip reveals it (animations)
        if rows < 4 {
            return;
        }
        let cx = win.x + 2;
        let cy = win.y + 2;
        match win.kind {
            AppKind::About => self.draw_about(cx, cy, win.w, rows),
            AppKind::Files => self.draw_files(cx, cy, win.w, rows),
            AppKind::Monitor => self.draw_monitor(cx, cy, win.w, rows),
            AppKind::Notes => self.draw_notes(cx, cy, win.w, rows),
            AppKind::Calc => self.draw_calc(cx, cy, win.w, rows),
            AppKind::Settings => self.draw_settings(cx, cy, win.w, rows),
            _ => {
                let note = format!("The {} app lands in phrase 36.", win.kind.name());
                vga::write_text_at(cx, cy, &note, t.win_fg, t.win_bg);
                vga::write_text_at(cx, cy + 1, "Esc closes this window.", Color::DarkGray, t.win_bg);
            }
        }
    }

    fn draw_about(&mut self, cx: usize, cy: usize, w: usize, h: usize) {
        let t = self.theme;
        let lines = [
            format!("Rustix v{} - a tiny OS in Rust.", crate::VERSION),
            format!("{} phrases, one commit each.", crate::PHRASES.len()),
            format!("Processes: {} | PCI: {}", crate::proc::count(), crate::pci::scan().len()),
            String::from("Windows taught defaults;"),
            String::from("Linux taught freedom."),
            String::from("We copied the first and"),
            String::from("refused the dark patterns."),
        ];
        for (i, line) in lines.iter().enumerate() {
            if i + 2 <= h.saturating_sub(2) && line.len() <= w - 4 {
                vga::write_text_at(cx, cy + i, line, t.win_fg, t.win_bg);
            }
        }
    }

    fn draw_menu_at(&mut self, x: usize, y: usize, w: usize, h: usize) {
        let t = self.theme;
        vga::draw_panel(x, y, w, h, " Start ", t.accent_fg, t.menu_bg);
        // search row with a blinking caret (feedback that typing lands here)
        let blink_on = (interrupts::ticks() / BLINK_HALF_PERIOD) % 2 == 0;
        let caret = if blink_on { 0xdb } else { b' ' };
        let search = format!(" Search: {} ", self.menu_filter);
        for (i, b) in search.bytes().enumerate() {
            vga::write_cell_code(
                x + 2 + i,
                y + 1,
                b,
                ColorCode::new(t.win_fg, t.menu_bg),
            );
        }
        vga::write_cell_code(
            x + 2 + search.len(),
            y + 1,
            caret,
            ColorCode::new(t.accent_fg, t.menu_bg),
        );
        // app rows
        let apps = self.filtered_apps();
        for (row, kind) in apps.iter().enumerate() {
            let selected = row == self.menu_sel;
            let (fg, bg) = if selected {
                (t.accent_fg, t.accent)
            } else {
                (t.win_fg, t.menu_bg)
            };
            let text = format!(" {} {:<9}{}", kind.icon(), kind.name(), kind.desc());
            for (i, b) in text.bytes().enumerate() {
                vga::write_cell_code(x + 1 + i, y + 3 + row, b, ColorCode::new(fg, bg));
            }
        }
        // always-last row: the way back to the shell (never hide the exit)
        let shell_selected = self.menu_sel == apps.len();
        let (fg, bg) = if shell_selected {
            (t.accent_fg, t.accent)
        } else {
            (t.win_fg, t.menu_bg)
        };
        let text = format!(" [_] {:<9}{}", "Shell", "exit to the shell");
        for (i, b) in text.bytes().enumerate() {
            vga::write_cell_code(x + 1 + i, y + 3 + apps.len(), b, ColorCode::new(fg, bg));
        }
        // hint footer
        let hint = "arrows + enter launch | esc closes";
        vga::write_text_at(x + 2, y + h - 1, hint, Color::DarkGray, t.menu_bg);
    }

    /// Slide-up animation helper: draws a clipped menu of `clip_h` rows.
    fn draw_menu_clipped(&mut self, x: usize, y: usize, w: usize, clip_h: usize) {
        let t = self.theme;
        if clip_h >= 3 {
            vga::draw_panel(x, y, w, clip_h, " Start ", t.accent_fg, t.menu_bg);
        }
    }


}

// ----------------------------------------------------------------------
// apps (phrase 34): real content for the desktop's windows
// ----------------------------------------------------------------------

impl Desktop {
    /// Files: directory listing + file viewer, keyboard and mouse.
    fn draw_files(&mut self, cx: usize, cy: usize, w: usize, h: usize) {
        let t = self.theme;
        let path = if self.files.view.is_some() {
            self.files.view.as_ref().unwrap().0.clone()
        } else {
            fs::display(&self.files.cwd)
        };
        let head = format!(" Path: {}", path);
        vga::write_text_at(cx, cy - 1, &head, t.win_fg, t.win_bg);
        if let Some((_, lines)) = &self.files.view {
            // viewer mode: file contents, one row per line
            for (i, line) in lines.iter().enumerate() {
                if i + 1 >= h - 2 {
                    break;
                }
                vga::write_text_at(cx, cy + i, line, t.win_fg, t.win_bg);
            }
            vga::write_text_at(
                cx,
                cy + h - 3,
                "backspace: back to the folder",
                Color::DarkGray,
                t.win_bg,
            );
            return;
        }
        let entries = fs::ls(&self.files.cwd, ".").unwrap_or_default();
        let rows = h - 4;
        for (i, (name, is_dir)) in entries.iter().enumerate().take(rows) {
            let selected = i == self.files.sel;
            let (fg, bg) = if selected {
                (t.accent_fg, t.accent)
            } else if *is_dir {
                (Color::Cyan, t.win_bg)
            } else {
                (t.win_fg, t.win_bg)
            };
            let label = if *is_dir {
                format!("{}/", name)
            } else {
                name.clone()
            };
            for (j, b) in label.bytes().enumerate() {
                vga::write_cell_code(cx + j, cy + i, b, ColorCode::new(fg, bg));
            }
            if selected {
                for j in label.len()..w - 4 {
                    vga::write_cell_code(cx + j, cy + i, b' ', ColorCode::new(fg, bg));
                }
            }
        }
        vga::write_text_at(
            cx,
            cy + h - 3,
            "enter: open | backspace: up | click selects",
            Color::DarkGray,
            t.win_bg,
        );
    }

    fn files_entries(&self) -> Vec<(String, bool)> {
        fs::ls(&self.files.cwd, ".").unwrap_or_default()
    }

    /// Enter on the selected Files row: directories descend, files open a
    /// read-only viewer.
    fn files_enter(&mut self) {
        let entries = self.files_entries();
        let sel = self.files.sel;
        let Some((name, is_dir)) = entries.get(sel).cloned() else {
            return;
        };
        if is_dir {
            self.files.cwd.push(name);
            self.files.sel = 0;
            serial_println!("files: cd {}", fs::display(&self.files.cwd));
        } else {
            let mut path = fs::display(&self.files.cwd);
            path.push_str(&name);
            match fs::read_file(&self.files.cwd, &name) {
                Ok(text) => {
                    let lines: Vec<String> = text.lines().map(String::from).collect();
                    serial_println!("files: view {}", path);
                    self.files.view = Some((path, lines));
                }
                Err(_) => {
                    serial_println!("files: view {}", path);
                    self.files.view =
                        Some((path, vec![String::from("(empty file)")]));
                }
            }
        }
    }

    fn files_key_raw(&mut self, code: KeyCode) {
        let count = self.files_entries().len();
        match code {
            KeyCode::ArrowUp => self.files.sel = self.files.sel.saturating_sub(1),
            KeyCode::ArrowDown => {
                if count > 0 && self.files.sel + 1 < count {
                    self.files.sel += 1;
                }
            }
            _ => {}
        }
    }

    fn files_key_char(&mut self, ch: char) {
        match ch {
            '\n' => self.files_enter(),
            '\u{8}' => {
                if self.files.view.is_some() {
                    self.files.view = None;
                } else if !self.files.cwd.is_empty() {
                    self.files.cwd.pop();
                    self.files.sel = 0;
                    serial_println!("files: cd {}", fs::display(&self.files.cwd));
                }
            }
            _ => {}
        }
    }

    /// Monitor: the task-manager view — time, heap, processes, PCI.
    fn draw_monitor(&mut self, cx: usize, cy: usize, w: usize, h: usize) {
        let t = self.theme;
        let ticks = interrupts::ticks();
        let dt = rtc::datetime();
        let secs = ticks as f64 / interrupts::TICKS_PER_SECOND;
        let line1 = format!("up {}s | {:02}:{:02}:{:02} UTC", secs as u64, dt.hour, dt.minute, dt.second);
        vga::write_text_at(cx, cy, &line1, t.win_fg, t.win_bg);
        let (total, free) = crate::heap::stats();
        let line2 = format!(
            "heap {}/{} KiB used",
            (total - free) / 1024,
            total / 1024
        );
        vga::write_text_at(cx, cy + 1, &line2, t.win_fg, t.win_bg);
        vga::write_text_at(cx, cy + 3, "PID  NAME             TICKS", Color::DarkGray, t.win_bg);
        for (i, (pid, name, state, pticks)) in crate::proc::ps().iter().enumerate() {
            if i + 1 >= h - 5 {
                break;
            }
            let row = format!("{:<4} {:<16} {}", pid, name, pticks);
            let fg = if *state == crate::proc::State::Running {
                Color::LightCyan
            } else {
                t.win_fg
            };
            vga::write_text_at(cx, cy + 4 + i, &row[..row.len().min(w - 4)], fg, t.win_bg);
        }
        let pci = format!("{} PCI devices on bus 0", crate::pci::scan().len());
        vga::write_text_at(cx, cy + h - 2, &pci, Color::DarkGray, t.win_bg);
    }

    /// Notes: type text, F2 saves to /notes.txt.
    fn draw_notes(&mut self, cx: usize, cy: usize, w: usize, h: usize) {
        let t = self.theme;
        let status = if self.notes.saved { "saved" } else { "unsaved" };
        let head = format!(" F2 saves | /notes.txt | {}", status);
        vga::write_text_at(cx, cy - 1, &head, Color::DarkGray, t.win_bg);
        let rows = h - 2;
        for (i, line) in self.notes.buffer.iter().enumerate().take(rows) {
            let text = &line[..line.len().min(w - 4)];
            vga::write_text_at(cx, cy + i, text, t.win_fg, t.win_bg);
        }
        // blinking caret at the end of the last line
        if self.notes.buffer.len() < rows {
            let last = self.notes.buffer.last().map(String::len).unwrap_or(0);
            if (interrupts::ticks() / BLINK_HALF_PERIOD) % 2 == 0 && last + 1 < w - 4 {
                vga::write_cell_code(
                    cx + last,
                    cy + self.notes.buffer.len(),
                    0xdb,
                    ColorCode::new(t.accent_fg, t.win_bg),
                );
            }
        }
    }

    fn notes_key_char(&mut self, ch: char) {
        const MAX_LINES: usize = 40;
        match ch {
            '\n' => {
                if self.notes.buffer.len() < MAX_LINES {
                    self.notes.buffer.push(String::new());
                }
            }
            '\u{8}' => {
                let empty = self.notes.buffer.is_empty();
                if empty {
                    return;
                }
                let last = self.notes.buffer.len() - 1;
                if self.notes.buffer[last].pop().is_none() && self.notes.buffer.len() > 1 {
                    self.notes.buffer.remove(last);
                }
            }
            c if c.is_ascii_graphic() || c == ' ' => {
                let last = self.notes.buffer.len() - 1;
                if self.notes.buffer[last].len() < 72 {
                    self.notes.buffer[last].push(c);
                }
            }
            _ => {}
        }
        self.notes.saved = false;
    }

    fn notes_save(&mut self) {
        if self.notes.buffer.is_empty() {
            self.notes.buffer.push(String::new());
        }
        let text = self.notes.buffer.join("\n");
        match fs::write_file(&Vec::new(), "/notes.txt", &text, false) {
            Ok(()) => {
                self.notes.saved = true;
                serial_println!("notes: saved {} lines to /notes.txt", self.notes.buffer.len());
                self.show_toast("Notes saved to /notes.txt");
            }
            Err(e) => self.show_toast(&format!("notes: {}", e)),
        }
    }

    /// Calc: button grid, mouse and keyboard share the same press() path.
    fn draw_calc(&mut self, cx: usize, cy: usize, w: usize, _h: usize) {
        let t = self.theme;
        // display: two rows (acc + op, current entry right-aligned)
        let mut op = String::new();
        if let Some(o) = self.calc.op {
            op.push(o);
        }
        let disp = format!("{:>16}", &self.calc.cur[..self.calc.cur.len().min(16)]);
        vga::write_text_at(cx, cy - 1, &op, t.win_fg, t.win_bg);
        vga::write_text_at(cx + 2, cy, &disp[..disp.len().min(w - 4)], t.win_fg, t.win_bg);
        if self.calc.err {
            vga::write_text_at(cx + 2, cy + 1, "error - press C", Color::LightRed, t.win_bg);
        }
        const ROWS: [[char; 4]; 4] = [
            ['7', '8', '9', '/'],
            ['4', '5', '6', '*'],
            ['1', '2', '3', '-'],
            ['0', 'C', '=', '+'],
        ];
        for (r, row) in ROWS.iter().enumerate() {
            for (c, key) in row.iter().enumerate() {
                let bx = cx + c * 5;
                let by = cy + 2 + r * 2;
                let label = format!(" {}  ", key);
                for (i, b) in label.bytes().enumerate() {
                    vga::write_cell_code(bx + i, by, b, ColorCode::new(t.accent_fg, t.accent));
                }
            }
        }
    }

    /// Maps a click position onto a calc button (None = miss).
    fn calc_button_at(&self, cx: usize, cy: usize, win_x: usize, win_y: usize) -> Option<char> {
        const ROWS: [[char; 4]; 4] = [
            ['7', '8', '9', '/'],
            ['4', '5', '6', '*'],
            ['1', '2', '3', '-'],
            ['0', 'C', '=', '+'],
        ];
        if cx < win_x + 2 || cy < win_y + 4 {
            return None;
        }
        let c = (cx - win_x - 2) / 5;
        let r = (cy - win_y - 4) / 2;
        if r < 4 && c < 4 && (cy - win_y - 4) % 2 == 0 && (cx - win_x - 2) % 5 < 3 {
            Some(ROWS[r][c])
        } else {
            None
        }
    }

    fn calc_show(&self) -> &str {
        &self.calc.cur
    }
}

// ----------------------------------------------------------------------
// splash: the boot animation (startup support, not vanity)
// ----------------------------------------------------------------------

/// Animated boot splash: brand moment + staged progress, then straight to
/// the desktop. Under two seconds total — boot must feel instant.
pub fn splash() {
    use Color::*;
    vga::fill(Black);

    let logo = [
        "        _ _ _   _  _      ",
        "  _ __ (_) | | | (_)_ __ ",
        " | '_ \\| | | | | | '_ \\",
        " | |_) | | | |_| | | | | |",
        " | .__/|_._|\\__, |_|_| |_|",
        " |_|        |___/         ",
    ];
    let x = (SCREEN_W - logo[0].len()) / 2;
    for (i, row) in logo.iter().enumerate() {
        vga::write_text_at(x, 4 + i, row, LightBlue, Black);
    }
    let sub = format!("v{} - {} phrases, one commit at a time", crate::VERSION, crate::PHRASES.len());
    vga::write_text_at((SCREEN_W - sub.len()) / 2, 11, &sub, DarkGray, Black);

    let stages: [(&str, usize); 5] = [
        ("probing devices", 18),
        ("mounting filesystem", 42),
        ("starting init", 64),
        ("composing desktop", 86),
        ("welcome", 100),
    ];
    let spinner = b"\\|/-";
    let mut frame: usize = 0;
    let mut pct: usize = 0;
    for (msg, target) in stages {
        while pct < target {
            pct += 3;
            if pct > target {
                pct = target;
            }
            vga::draw_progress(20, 14, 40, pct, Cyan, Black);
            vga::write_cell_code(
                17,
                14,
                spinner[frame % spinner.len()],
                ColorCode::new(LightBlue, Black),
            );
            let pad = format!("{:<26}", msg);
            vga::write_text_at(20, 16, &pad, LightGray, Black);
            frame += 1;
            interrupts::sleep_ms(25);
        }
    }
    vga::write_text_at(
        (SCREEN_W - 28) / 2,
        18,
        "starting the Rustix desktop...",
        Cyan,
        Black,
    );
    interrupts::sleep_ms(200);
}

// ----------------------------------------------------------------------
// on-metal tests (logic only; render paths need a screen)
// ----------------------------------------------------------------------

#[test_case]
fn test_taskbar_buttons_fit_and_ordered() {
    let buttons = taskbar_buttons();
    assert_eq!(buttons.len(), 5);
    assert_eq!(buttons[0].0, TaskKind::Start);
    // buttons sit side by side (col[i] + w[i] == col[i+1]), fully on screen
    // and clear of the clock area on the right
    for pair in buttons.windows(2) {
        assert_eq!(pair[0].2 + pair[0].3, pair[1].2);
    }
    for (.., col, w) in &buttons {
        assert!(col + w <= SCREEN_W - 10, "cluster must stay clear of the clock");
    }
}

#[test_case]
fn test_launch_is_single_instance_and_focuses() {
    let mut d = Desktop::new();
    d.launch(AppKind::Files);
    assert_eq!(d.windows.len(), 1);
    d.launch(AppKind::Monitor);
    assert_eq!(d.windows.len(), 2);
    d.launch(AppKind::Files);
    assert_eq!(d.windows.len(), 2, "second Files launch must not open a second window");
    let top = d.focused.unwrap();
    assert_eq!(d.windows[top].kind, AppKind::Files, "re-launch focuses the existing window");
}

#[test_case]
fn test_close_window_focuses_next() {
    let mut d = Desktop::new();
    d.launch(AppKind::Files);
    d.launch(AppKind::About);
    d.launch(AppKind::Notes);
    assert_eq!(d.windows.len(), 3);
    d.close_window(2);
    assert_eq!(d.windows.len(), 2);
    assert_eq!(d.focused, Some(1), "closing the top window focuses the next one");
    d.close_window(0);
    d.close_window(0);
    assert_eq!(d.windows.len(), 0);
    assert_eq!(d.focused, None);
}

#[test_case]
fn test_start_menu_filter() {
    let mut d = Desktop::new();
    d.menu_filter.clear();
    assert_eq!(d.filtered_apps().len(), AppKind::ALL.len());
    d.menu_filter = String::from("file");
    let apps = d.filtered_apps();
    assert_eq!(apps, vec![AppKind::Files]);
    d.menu_filter = String::from("zzz");
    assert!(d.filtered_apps().is_empty(), "no match must yield an empty list");
    d.menu_filter = String::from("persist");
    assert!(
        d.filtered_apps().contains(&AppKind::Notes),
        "descriptions match too (Notes: 'a scratchpad that persists')"
    );
}

#[test_case]
fn test_calc_press_sequences() {
    let mut c = CalcState::new();
    for k in "7+3=".chars() {
        c.press(k);
    }
    assert_eq!(c.cur, "10", "7+3 must be 10");
    // the display still shows 10: chain with *2= to get 20
    for k in "*2=".chars() {
        c.press(k);
    }
    assert_eq!(c.cur, "20", "10*2 must be 20");
    c.press('C');
    for k in "5/0=".chars() {
        c.press(k);
    }
    assert!(c.err, "division by zero must set the error flag");
}

#[test_case]
fn test_files_navigation() {
    // self-contained subtree (the test kernel's fs starts empty)
    let cwd: Vec<String> = Vec::new();
    fs::mkdir(&cwd, "/navtest").ok();
    fs::write_file(&cwd, "/navtest/leaf.txt", "hello", false).ok();
    let mut d = Desktop::new();
    d.files.cwd = Vec::new();
    d.files.sel = 0;
    let entries = d.files_entries();
    let idx = entries.iter().position(|(n, dir)| n == "navtest" && *dir).unwrap();
    d.files.sel = idx;
    d.files_enter();
    assert_eq!(d.files.cwd, vec![String::from("navtest")], "entering a dir must cd");
    // open the file inside it: the viewer shows its contents
    d.files.sel = 0;
    d.files_enter();
    assert!(d.files.view.is_some(), "opening a file must show the viewer");
    assert_eq!(d.files.view.as_ref().unwrap().1, vec![String::from("hello")]);
    d.files_key_char('\u{8}');
    assert!(d.files.view.is_none(), "backspace leaves the viewer");
    d.files_key_char('\u{8}');
    assert!(d.files.cwd.is_empty(), "backspace goes back up");
    fs::rm(&cwd, "/navtest/leaf.txt").ok();
    fs::rm(&cwd, "/navtest").ok();
}

#[test_case]
fn test_notes_type_and_save() {
    let mut d = Desktop::new();
    d.notes.buffer = vec![String::from("ab")];
    d.notes_key_char('c');
    assert_eq!(d.notes.buffer[0], "abc");
    d.notes_key_char('\n');
    d.notes_key_char('d');
    assert_eq!(d.notes.buffer[1], "d");
    d.notes_key_char('\u{8}');
    assert_eq!(d.notes.buffer[1], "");
    d.notes_save();
    assert!(d.notes.saved);
    assert_eq!(fs::read_file(&Vec::new(), "/notes.txt"), Ok(String::from("abc\n")));
    // restore the default note file for other boots/tests
    fs::write_file(
        &Vec::new(),
        "/notes.txt",
        "Welcome to Rustix Notes!\nType here and press F2 to save.\n",
        false,
    )
    .ok();
}

#[test_case]
fn test_exit_to_shell_flag() {
    let mut d = Desktop::new();
    d.menu_open = true;
    d.menu_sel = 0;
    d.exit_to_shell = false;
    // select the shell row (last) and press enter via launch_selected
    d.menu_sel = AppKind::ALL.len();
    d.launch_selected();
    assert!(d.exit_to_shell, "choosing Shell must request the shell");
    assert!(!d.menu_open, "menu must close on exit");
}
