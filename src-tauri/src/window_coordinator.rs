use crate::config::settings::{AppMode, AppSettings};
use crate::platform;
use crate::platform::traits::{StealthConfig, StealthStatus};
use serde::Serialize;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
#[cfg(target_os = "windows")]
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tracing::warn;

#[cfg(target_os = "windows")]
use crate::platform::windows::stealth::{
    WindowsStealth, any_mouse_button_down, begin_window_drag_windows, cursor_inside_window_raw,
    cursor_position_raw, focus_window_synced, foreground_hwnd_raw, hide_window_instant,
    is_window_visible_raw, set_runtime_focus_unlock, set_window_focusable_style,
    set_window_rect_no_activate, show_window_focused_synced, show_window_no_activate,
};

const CONSOLE_HOST_ICON_BYTES: &[u8] = include_bytes!("../icons/console-host.jpg");
const RUNTIME_HOST_ICON_BYTES: &[u8] = include_bytes!("../icons/runtime-host.webp");

fn apply_window_runtime_icon(win: &WebviewWindow, label: &str) {
    let bytes = if matches!(label, "pill" | "notepad" | "snipper" | "mcq" | "coding") {
        CONSOLE_HOST_ICON_BYTES
    } else {
        RUNTIME_HOST_ICON_BYTES
    };
    if let Ok(img) = image::load_from_memory(bytes) {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        let _ = win.set_icon(tauri::image::Image::new_owned(rgba.into_raw(), w, h));
    }
}

pub const ALL_OVERLAY_LABELS: [&str; 9] = [
    "pill",
    "answer",
    "snipper",
    "settings",
    "onboarding",
    "updater",
    "notepad",
    "mcq",
    "coding",
];
pub const PILL_WIDTH_LOGICAL: i32 = 520;
pub const PILL_HEIGHT_COLLAPSED: i32 = 48;
pub const PILL_HEIGHT_BANNER: i32 = 88;
pub const PILL_HEIGHT_POPOVER: i32 = 236;
pub const TOP_MARGIN_LOGICAL: i32 = 14;
pub const MCQ_WIDTH_LOGICAL: i32 = 110;
pub const MCQ_HEIGHT_LOGICAL: i32 = 58;
pub const CODING_WIDTH_LOGICAL: i32 = 380;
pub const CODING_HEIGHT_LOGICAL: i32 = 320;

static POPOVER_WATCH_GEN: AtomicU64 = AtomicU64::new(0);
static PILL_BANNER_OPEN: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HudVisibilitySnapshot {
    pub app_mode: AppMode,
    pub hud_visible: bool,
    pub answer_open: bool,
    pub settings_open: bool,
    pub snipper_open: bool,
    pub onboarding_open: bool,
    pub updater_open: bool,
    pub notepad_open: bool,
    pub focus_unlocked: bool,
}

#[derive(Debug)]
struct CoordinatorState {
    app_mode: AppMode,
    hud_visible: bool,
    answer_open: bool,
    settings_open: bool,
    snipper_open: bool,
    onboarding_open: bool,
    updater_open: bool,
    notepad_open: bool,
    focus_unlocked: bool,
    settings_centered: bool,
    notepad_centered: bool,
    mcq_positioned: bool,
    coding_positioned: bool,
    pill_origin: Option<(i32, i32)>,
    pill_popover_open: bool,
    pill_banner_open: bool,
}

impl Default for CoordinatorState {
    fn default() -> Self {
        Self {
            app_mode: AppMode::Normal,
            hud_visible: true,
            answer_open: false,
            settings_open: false,
            snipper_open: false,
            onboarding_open: false,
            updater_open: false,
            notepad_open: false,
            focus_unlocked: false,
            settings_centered: false,
            notepad_centered: false,
            mcq_positioned: false,
            coding_positioned: false,
            pill_origin: None,
            pill_popover_open: false,
            pill_banner_open: false,
        }
    }
}

/// Returns true only when OS-level HWND flags or affinity need updating across windows.
pub fn stealth_hw_changed(prev: &StealthConfig, next: &StealthConfig) -> bool {
    prev.exclude_from_capture != next.exclude_from_capture
        || prev.non_activating != next.non_activating
        || prev.opaque_mode != next.opaque_mode
        || prev.click_through != next.click_through
        || prev.lock_cursor != next.lock_cursor
}

fn per_window_stealth_config(label: &str, config: &StealthConfig) -> StealthConfig {
    let mut cfg = config.clone();
    // Interactive windows (`settings`, `onboarding`, `snipper`, `updater`, `notepad`) must never become click-through.
    if !matches!(label, "pill" | "answer" | "mcq" | "coding") {
        cfg.click_through = false;
    }
    cfg
}

/// Owns unified visibility, positioning, and stealth state across all HUD windows atomically.
#[derive(Default)]
pub struct WindowCoordinator {
    state: Mutex<CoordinatorState>,
}

impl WindowCoordinator {
    pub fn snapshot(&self) -> HudVisibilitySnapshot {
        self.state.lock().map_or_else(
            |_| HudVisibilitySnapshot {
                app_mode: AppMode::Normal,
                hud_visible: true,
                answer_open: false,
                settings_open: false,
                snipper_open: false,
                onboarding_open: false,
                updater_open: false,
                notepad_open: false,
                focus_unlocked: false,
            },
            |guard| HudVisibilitySnapshot {
                app_mode: guard.app_mode,
                hud_visible: guard.hud_visible,
                answer_open: guard.answer_open,
                settings_open: guard.settings_open,
                snipper_open: guard.snipper_open,
                onboarding_open: guard.onboarding_open,
                updater_open: guard.updater_open,
                notepad_open: guard.notepad_open,
                focus_unlocked: guard.focus_unlocked,
            },
        )
    }

    fn emit_visibility(&self, app: &AppHandle) {
        let snap = self.snapshot();
        let _ = app.emit("hud:visibility-changed", &snap);
    }

    pub fn is_window_actually_visible(&self, app: &AppHandle, label: &str) -> bool {
        let Some(win) = app.get_webview_window(label) else {
            return false;
        };
        #[cfg(target_os = "windows")]
        {
            win.hwnd()
                .ok()
                .map(|raw| is_window_visible_raw(raw.0 as usize))
                .unwrap_or_else(|| win.is_visible().unwrap_or(false))
        }
        #[cfg(not(target_os = "windows"))]
        {
            win.is_visible().unwrap_or(false)
        }
    }

    pub fn initialize_hud(
        &self,
        app: &AppHandle,
        settings: &AppSettings,
    ) -> Result<StealthStatus, String> {
        let mut pill_status: Option<StealthStatus> = None;

        for label in ALL_OVERLAY_LABELS {
            if let Some(win) = app.get_webview_window(label) {
                apply_window_runtime_icon(&win, label);
                #[cfg(not(target_os = "windows"))]
                let _ = win.set_focusable(true);
                let allow_focus = label == "settings"
                    || label == "onboarding"
                    || label == "updater"
                    || label == "notepad";
                let per_win = per_window_stealth_config(label, &settings.stealth);
                let st = apply_window_stealth_state(&win, &per_win, allow_focus)?;
                if label == "pill" {
                    pill_status = Some(st);
                }
            }
        }

        if let Ok(mut guard) = self.state.lock() {
            guard.app_mode = settings.app_mode;
            guard.hud_visible = true;
        }

        match settings.app_mode {
            AppMode::Normal => {
                if let Some(pill) = app.get_webview_window("pill") {
                    let has_origin = self.state.lock().ok().and_then(|g| g.pill_origin).is_some();
                    let (x, y) =
                        self.position_pill_top_center(&pill, PILL_HEIGHT_COLLAPSED, has_origin)?;
                    if let Ok(mut guard) = self.state.lock() {
                        guard.pill_origin = Some((x, y));
                    }
                    show_no_activate(&pill, true)?;
                }
            }
            AppMode::Mcq => {
                if let Some(mcq) = app.get_webview_window("mcq") {
                    self.position_mode_overlay_top_right(
                        &mcq,
                        "mcq",
                        MCQ_WIDTH_LOGICAL,
                        MCQ_HEIGHT_LOGICAL,
                    )?;
                    show_no_activate(&mcq, true)?;
                }
            }
            AppMode::Coding => {
                if let Some(coding) = app.get_webview_window("coding") {
                    self.position_mode_overlay_top_right(
                        &coding,
                        "coding",
                        CODING_WIDTH_LOGICAL,
                        CODING_HEIGHT_LOGICAL,
                    )?;
                    show_no_activate(&coding, true)?;
                }
            }
        }

        if !settings.onboarding_completed
            && let Some(onboarding) = app.get_webview_window("onboarding")
        {
            if let Ok(mut guard) = self.state.lock() {
                guard.onboarding_open = true;
                guard.focus_unlocked = true;
            }
            set_focus_unlock_flag(true);
            let _ = onboarding.center();
            show_focused_window(&onboarding, &settings.stealth)?;
        }

        Ok(pill_status.unwrap_or_else(platform::current_stealth_status))
    }

    /// Re-asserts startup onboarding/pill surfaces once the OS event loop and WebViews have booted.
    pub fn ensure_startup_surfaces(&self, app: &AppHandle, settings: &AppSettings) {
        if !settings.onboarding_completed
            && self.snapshot().hud_visible
            && let Some(onboarding) = app.get_webview_window("onboarding")
        {
            let _ = onboarding.center();
            let _ = show_focused_window(&onboarding, &settings.stealth);
        }
    }

    pub fn apply_stealth_to_all(
        &self,
        app: &AppHandle,
        config: &StealthConfig,
    ) -> Result<StealthStatus, String> {
        let snap = self.snapshot();
        let mut pill_status: Option<StealthStatus> = None;
        for label in ALL_OVERLAY_LABELS {
            if let Some(win) = app.get_webview_window(label) {
                let window_focus_allowed = label == "settings"
                    || label == "onboarding"
                    || label == "updater"
                    || label == "notepad"
                    || (label == "snipper" && snap.snipper_open)
                    || (snap.focus_unlocked && label == "answer");
                let per_win = per_window_stealth_config(label, config);
                let st = apply_window_stealth_state(&win, &per_win, window_focus_allowed)?;
                if label == "pill" {
                    pill_status = Some(st);
                }
            }
        }
        let latest = pill_status.unwrap_or_else(platform::current_stealth_status);
        let _ = app.emit("hud:stealth-changed", &latest);
        Ok(latest)
    }

    /// Switches cleanly between Normal, MCQ, and Coding overlay modes without destroying existing windows or state.
    pub fn apply_mode(
        &self,
        app: &AppHandle,
        mode: AppMode,
        stealth: &StealthConfig,
        gap_px: u32,
    ) -> Result<HudVisibilitySnapshot, String> {
        let (answer_open, has_origin) = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| "coordinator lock poisoned".to_string())?;
            guard.app_mode = mode;
            guard.hud_visible = true;
            guard.snipper_open = false;
            guard.pill_popover_open = false;
            guard.pill_banner_open = false;
            guard.focus_unlocked =
                guard.settings_open || guard.onboarding_open || guard.updater_open || guard.notepad_open;
            (guard.answer_open, guard.pill_origin.is_some())
        };

        PILL_BANNER_OPEN.store(false, Ordering::Release);

        if let Some(snipper) = app.get_webview_window("snipper") {
            set_focusable_flag(&snipper, false);
            let _ = hide_instant(&snipper);
        }

        match mode {
            AppMode::Normal => {
                if let Some(mcq) = app.get_webview_window("mcq") {
                    let _ = hide_instant(&mcq);
                }
                if let Some(coding) = app.get_webview_window("coding") {
                    let _ = hide_instant(&coding);
                }
                if let Some(pill) = app.get_webview_window("pill") {
                    let per_win = per_window_stealth_config("pill", stealth);
                    let _ = apply_window_stealth_state(&pill, &per_win, false);
                    let _ = self.position_pill_top_center(&pill, PILL_HEIGHT_COLLAPSED, has_origin);
                    show_no_activate(&pill, true)?;
                }
                if answer_open {
                    let _ = self.open_answer_deck(app, gap_px);
                }
            }
            AppMode::Mcq => {
                if let Some(pill) = app.get_webview_window("pill") {
                    let _ = hide_instant(&pill);
                }
                if let Some(answer) = app.get_webview_window("answer") {
                    set_focusable_flag(&answer, false);
                    let _ = hide_instant(&answer);
                }
                if let Some(coding) = app.get_webview_window("coding") {
                    let _ = hide_instant(&coding);
                }
                if let Some(mcq) = app.get_webview_window("mcq") {
                    let per_win = per_window_stealth_config("mcq", stealth);
                    let _ = apply_window_stealth_state(&mcq, &per_win, false);
                    let _ = self.position_mode_overlay_top_right(
                        &mcq,
                        "mcq",
                        MCQ_WIDTH_LOGICAL,
                        MCQ_HEIGHT_LOGICAL,
                    );
                    show_no_activate(&mcq, true)?;
                }
            }
            AppMode::Coding => {
                if let Some(pill) = app.get_webview_window("pill") {
                    let _ = hide_instant(&pill);
                }
                if let Some(answer) = app.get_webview_window("answer") {
                    set_focusable_flag(&answer, false);
                    let _ = hide_instant(&answer);
                }
                if let Some(mcq) = app.get_webview_window("mcq") {
                    let _ = hide_instant(&mcq);
                }
                if let Some(coding) = app.get_webview_window("coding") {
                    let per_win = per_window_stealth_config("coding", stealth);
                    let _ = apply_window_stealth_state(&coding, &per_win, false);
                    let _ = self.position_mode_overlay_top_right(
                        &coding,
                        "coding",
                        CODING_WIDTH_LOGICAL,
                        CODING_HEIGHT_LOGICAL,
                    );
                    show_no_activate(&coding, true)?;
                }
            }
        }

        let snap = self.snapshot();
        let _ = app.emit("hud:visibility-changed", &snap);
        Ok(snap)
    }

    pub fn toggle_all_visibility(
        &self,
        app: &AppHandle,
        stealth: &StealthConfig,
        gap_px: u32,
    ) -> Result<HudVisibilitySnapshot, String> {
        let (
            app_mode,
            next_visible,
            has_origin,
            answer_open,
            settings_open,
            onboarding_open,
            updater_open,
            notepad_open,
        ) = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| "coordinator lock poisoned".to_string())?;
            let next = !guard.hud_visible;
            guard.hud_visible = next;
            if !next {
                guard.snipper_open = false;
                guard.focus_unlocked = false;
            } else {
                guard.focus_unlocked = guard.settings_open
                    || guard.onboarding_open
                    || guard.updater_open
                    || guard.notepad_open;
            }
            (
                guard.app_mode,
                next,
                guard.pill_origin.is_some(),
                guard.answer_open,
                guard.settings_open,
                guard.onboarding_open,
                guard.updater_open,
                guard.notepad_open,
            )
        };

        if !next_visible {
            set_focus_unlock_flag(false);
            PILL_BANNER_OPEN.store(false, Ordering::Release);
            if let Ok(mut guard) = self.state.lock() {
                guard.pill_popover_open = false;
                guard.pill_banner_open = false;
            }
            if let Some(pill) = app.get_webview_window("pill") {
                let _ = self.position_pill_top_center(&pill, PILL_HEIGHT_COLLAPSED, has_origin);
            }
            if let Some(answer) = app.get_webview_window("answer") {
                set_focusable_flag(&answer, false);
            }
            for label in ALL_OVERLAY_LABELS {
                if let Some(win) = app.get_webview_window(label) {
                    hide_instant(&win)?;
                }
            }
        } else {
            match app_mode {
                AppMode::Normal => {
                    if let Some(pill) = app.get_webview_window("pill") {
                        show_no_activate(&pill, true)?;
                    }
                    if answer_open {
                        let _ = self.open_answer_deck(app, gap_px);
                    }
                }
                AppMode::Mcq => {
                    if let Some(mcq) = app.get_webview_window("mcq") {
                        show_no_activate(&mcq, true)?;
                    }
                }
                AppMode::Coding => {
                    if let Some(coding) = app.get_webview_window("coding") {
                        show_no_activate(&coding, true)?;
                    }
                }
            }
            if settings_open && let Some(settings_win) = app.get_webview_window("settings") {
                set_focus_unlock_flag(true);
                show_focused_window(&settings_win, stealth)?;
            }
            if onboarding_open && let Some(onboarding) = app.get_webview_window("onboarding") {
                set_focus_unlock_flag(true);
                show_focused_window(&onboarding, stealth)?;
            }
            if updater_open && let Some(updater_win) = app.get_webview_window("updater") {
                set_focus_unlock_flag(true);
                show_focused_window(&updater_win, stealth)?;
            }
            if notepad_open && let Some(notepad_win) = app.get_webview_window("notepad") {
                set_focus_unlock_flag(true);
                show_focused_window(&notepad_win, stealth)?;
            }
        }

        let snap = self.snapshot();
        let _ = app.emit("hud:visibility-changed", &snap);
        Ok(snap)
    }

    /// Restores the HUD if it was hidden via Ctrl+Shift+V or Panic Wipe when the user relaunches the app.
    pub fn ensure_hud_visible_on_relaunch(
        &self,
        app: &AppHandle,
        stealth: &StealthConfig,
    ) -> Result<bool, String> {
        let snap = self.snapshot();
        let primary_label = match snap.app_mode {
            AppMode::Normal => "pill",
            AppMode::Mcq => "mcq",
            AppMode::Coding => "coding",
        };
        let primary_visible = self.is_window_actually_visible(app, primary_label);
        if !should_restore_hud_on_relaunch(snap.hud_visible, primary_visible) {
            return Ok(false);
        }
        if !snap.hud_visible {
            self.toggle_all_visibility(app, stealth, 14)?;
            return Ok(true);
        }
        if let Some(primary) = app.get_webview_window(primary_label) {
            if primary_label == "pill" {
                let _ = self.sync_pill_height(&primary);
            }
            show_no_activate(&primary, true)?;
        }
        self.emit_visibility(app);
        Ok(true)
    }

    pub fn panic_wipe(&self, app: &AppHandle) -> Result<HudVisibilitySnapshot, String> {
        {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| "coordinator lock poisoned".to_string())?;
            guard.hud_visible = false;
            guard.answer_open = false;
            guard.settings_open = false;
            guard.snipper_open = false;
            guard.onboarding_open = false;
            guard.updater_open = false;
            guard.notepad_open = false;
            guard.focus_unlocked = false;
            guard.pill_popover_open = false;
            guard.pill_banner_open = false;
        }
        set_focus_unlock_flag(false);
        PILL_BANNER_OPEN.store(false, Ordering::Release);
        if let Some(pill) = app.get_webview_window("pill") {
            let _ = self.sync_pill_height(&pill);
        }
        if let Some(answer) = app.get_webview_window("answer") {
            set_focusable_flag(&answer, false);
        }

        for label in ALL_OVERLAY_LABELS {
            if let Some(win) = app.get_webview_window(label)
                && let Err(err) = hide_instant(&win)
            {
                warn!(window = %label, error = %err, "panic hide warning");
            }
        }

        let snap = self.snapshot();
        let _ = app.emit("hud:panic-wipe", ());
        let _ = app.emit("hud:visibility-changed", &snap);
        Ok(snap)
    }

    fn sync_pill_height(&self, pill: &WebviewWindow) -> Result<(), String> {
        let (target_h, has_origin) = self
            .state
            .lock()
            .map(|g| {
                let h = if g.pill_popover_open {
                    PILL_HEIGHT_POPOVER
                } else if g.pill_banner_open {
                    PILL_HEIGHT_BANNER
                } else {
                    PILL_HEIGHT_COLLAPSED
                };
                (h, g.pill_origin.is_some())
            })
            .unwrap_or((PILL_HEIGHT_COLLAPSED, false));
        let (x, y) = self.position_pill_top_center(pill, target_h, has_origin)?;
        if let Ok(mut guard) = self.state.lock() {
            guard.pill_origin = Some((x, y));
        }
        Ok(())
    }

    pub fn set_pill_banner(&self, app: &AppHandle, open: bool) -> Result<(), String> {
        let pill = app
            .get_webview_window("pill")
            .ok_or_else(|| "pill window unavailable".to_string())?;
        PILL_BANNER_OPEN.store(open, Ordering::Release);
        if let Ok(mut guard) = self.state.lock() {
            guard.pill_banner_open = open;
        }
        self.sync_pill_height(&pill)
    }

    pub fn set_pill_popover(&self, app: &AppHandle, expanded: bool) -> Result<(), String> {
        let pill = app
            .get_webview_window("pill")
            .ok_or_else(|| "pill window unavailable".to_string())?;
        if let Ok(mut guard) = self.state.lock() {
            guard.pill_popover_open = expanded;
        }
        self.sync_pill_height(&pill)?;

        let _watch_gen = POPOVER_WATCH_GEN
            .fetch_add(1, Ordering::SeqCst)
            .saturating_add(1);
        #[cfg(target_os = "windows")]
        if expanded && let Ok(raw_hwnd) = pill.hwnd() {
            let pill_hwnd = raw_hwnd.0 as usize;
            let initial_fg = foreground_hwnd_raw();
            let app_handle = app.clone();
            tauri::async_runtime::spawn(async move {
                watch_popover_outside_interaction(app_handle, pill_hwnd, initial_fg, _watch_gen)
                    .await;
            });
        }
        Ok(())
    }

    pub fn open_answer_deck(&self, app: &AppHandle, gap_px: u32) -> Result<(), String> {
        let pill = app
            .get_webview_window("pill")
            .ok_or_else(|| "pill window unavailable".to_string())?;
        let answer = app
            .get_webview_window("answer")
            .ok_or_else(|| "answer window unavailable".to_string())?;

        let was_popover_open = self
            .state
            .lock()
            .map(|mut g| {
                let prev = g.pill_popover_open;
                g.pill_popover_open = false;
                prev
            })
            .unwrap_or(false);
        if was_popover_open {
            let _ = app.emit_to("pill", "hud:collapse-popovers", ());
            let _ = self.sync_pill_height(&pill);
        }

        if !self.is_window_actually_visible(app, "pill") {
            let _ = self.sync_pill_height(&pill);
            show_no_activate(&pill, true)?;
        }

        let scale = pill.scale_factor().unwrap_or(1.0);
        let answer_scale = answer.scale_factor().unwrap_or(scale);
        let stored_origin = self.state.lock().ok().and_then(|g| g.pill_origin);
        let mut pill_pos = match pill.outer_position() {
            Ok(pos) => pos,
            Err(_) => {
                if let Some((ox, oy)) = stored_origin {
                    tauri::PhysicalPosition::new(ox, oy)
                } else {
                    return Err("failed resolving pill window position".to_string());
                }
            }
        };
        let pill_w_physical = (f64::from(PILL_WIDTH_LOGICAL) * scale).round() as i32;
        let effective_gap = gap_px.max(12);
        let gap_physical = (f64::from(effective_gap) * scale).round() as i32;
        let banner_open = self
            .state
            .lock()
            .map(|g| g.pill_banner_open)
            .unwrap_or(false);
        let pill_logical_h = if banner_open {
            PILL_HEIGHT_BANNER
        } else {
            PILL_HEIGHT_COLLAPSED
        };
        let pill_h_physical = (f64::from(pill_logical_h) * scale).round() as i32;
        let default_w = (820.0 * scale).round() as i32;
        let default_h = (520.0 * scale).round() as i32;

        // Convert prior physical size to logical via answer's own DPI before applying Pill's monitor DPI.
        let (width_physical, answer_h_physical) = match answer.outer_size() {
            Ok(sz) => {
                let logical_w = f64::from(sz.width) / answer_scale.max(0.5);
                let logical_h = f64::from(sz.height) / answer_scale.max(0.5);
                if logical_w >= 620.0 && logical_h >= 340.0 {
                    (
                        (logical_w * scale).round() as i32,
                        (logical_h * scale).round() as i32,
                    )
                } else {
                    (default_w, default_h)
                }
            }
            _ => (default_w, default_h),
        };

        let monitor_bounds = pill
            .current_monitor()
            .ok()
            .flatten()
            .or_else(|| pill.primary_monitor().ok().flatten())
            .map(|mon| {
                let pos = mon.position();
                let size = mon.size();
                (pos.x, pos.y, size.width as i32, size.height as i32)
            });
        let placement = compute_answer_below_pill_rect(
            pill_pos.x,
            pill_pos.y,
            pill_w_physical,
            pill_h_physical,
            width_physical,
            answer_h_physical,
            gap_physical,
            (220.0 * scale).round() as i32,
            monitor_bounds,
        );

        if placement.adjusted_pill_y != pill_pos.y {
            pill_pos.y = placement.adjusted_pill_y;
            let _ = set_rect_no_activate(
                &pill,
                pill_pos.x,
                pill_pos.y,
                pill_w_physical,
                pill_h_physical,
            );
        }

        let focus_allowed = self.state.lock().map(|g| g.focus_unlocked).unwrap_or(false);
        set_focusable_flag(&answer, focus_allowed);
        set_rect_no_activate(&answer, placement.x, placement.y, placement.w, placement.h)?;
        show_no_activate(&answer, true)?;
        // Re-assert position/size after mapping so cross-monitor DPI or Linux WM placement never overrides below-toolbar anchoring.
        let _ = set_rect_no_activate(&answer, placement.x, placement.y, placement.w, placement.h);
        #[cfg(not(target_os = "windows"))]
        {
            let app_clone = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(35)).await;
                if let Some(answer_win) = app_clone.get_webview_window("answer")
                    && answer_win.is_visible().unwrap_or(false)
                {
                    let needs_realign = answer_win
                        .outer_position()
                        .map(|p| p.x != placement.x || p.y != placement.y)
                        .unwrap_or(true);
                    if needs_realign {
                        let answer_for_main = answer_win.clone();
                        let _ = answer_win.run_on_main_thread(move || {
                            let _ = set_rect_no_activate(
                                &answer_for_main,
                                placement.x,
                                placement.y,
                                placement.w,
                                placement.h,
                            );
                        });
                    }
                }
            });
        }

        if let Ok(mut guard) = self.state.lock() {
            guard.pill_origin = Some((pill_pos.x, pill_pos.y));
            guard.answer_open = true;
            guard.hud_visible = true;
        }
        self.emit_visibility(app);
        Ok(())
    }

    pub fn close_answer_deck(&self, app: &AppHandle) -> Result<(), String> {
        if let Some(answer) = app.get_webview_window("answer") {
            set_focusable_flag(&answer, false);
            hide_instant(&answer)?;
        }
        if let Ok(mut guard) = self.state.lock() {
            guard.answer_open = false;
            guard.focus_unlocked = guard.settings_open
                || guard.onboarding_open
                || guard.snipper_open
                || guard.updater_open
                || guard.notepad_open;
            set_focus_unlock_flag(guard.focus_unlocked);
        }
        self.emit_visibility(app);
        Ok(())
    }

    pub fn open_snipper(&self, app: &AppHandle, stealth: &StealthConfig) -> Result<(), String> {
        let snipper = app
            .get_webview_window("snipper")
            .ok_or_else(|| "snipper window unavailable".to_string())?;

        // Choose the monitor currently under the user's mouse cursor, falling back to pill/primary monitor.
        let cursor_mon = {
            #[cfg(target_os = "windows")]
            {
                cursor_position_raw().and_then(|(cx, cy)| {
                    snipper.available_monitors().ok().and_then(|mons| {
                        mons.into_iter().find(|m| {
                            let p = m.position();
                            let s = m.size();
                            cx >= p.x
                                && cx < p.x + s.width as i32
                                && cy >= p.y
                                && cy < p.y + s.height as i32
                        })
                    })
                })
            }
            #[cfg(not(target_os = "windows"))]
            {
                None
            }
        };

        let monitor = cursor_mon
            .or_else(|| {
                app.get_webview_window("pill")
                    .and_then(|p| p.current_monitor().ok().flatten())
            })
            .or_else(|| snipper.primary_monitor().ok().flatten());
        if let Some(m) = monitor {
            let pos = m.position();
            let size = m.size();
            set_rect_no_activate(
                &snipper,
                pos.x,
                pos.y,
                size.width as i32,
                size.height as i32,
            )?;
        }
        let _ = app.emit_to("snipper", "hud:snipper-opened", ());
        self.set_window_visible(app, "snipper", true, true, stealth)
    }

    pub fn close_snipper(&self, app: &AppHandle, stealth: &StealthConfig) -> Result<(), String> {
        self.set_window_visible(app, "snipper", false, false, stealth)
    }

    pub fn set_window_visible(
        &self,
        app: &AppHandle,
        label: &str,
        visible: bool,
        focus: bool,
        stealth: &StealthConfig,
    ) -> Result<(), String> {
        let win = app
            .get_webview_window(label)
            .ok_or_else(|| format!("window `{label}` not found"))?;
        if visible {
            if label == "onboarding" || label == "updater" {
                let _ = win.center();
            } else if label == "notepad" {
                let should_center = self
                    .state
                    .lock()
                    .map(|mut g| {
                        let first = !g.notepad_centered;
                        g.notepad_centered = true;
                        first
                    })
                    .unwrap_or(false);
                if should_center {
                    let _ = win.center();
                }
            } else if label == "settings" {
                let should_center = self
                    .state
                    .lock()
                    .map(|mut g| {
                        let first = !g.settings_centered;
                        g.settings_centered = true;
                        first
                    })
                    .unwrap_or(false);
                if should_center {
                    let _ = win.center();
                }
            }
            if focus {
                set_focus_unlock_flag(true);
                show_focused_window(&win, stealth)?;
            } else {
                set_focusable_flag(&win, false);
                show_no_activate(&win, true)?;
            }
        } else {
            if matches!(label, "snipper" | "answer") {
                set_focusable_flag(&win, false);
            }
            hide_instant(&win)?;
        }
        if let Ok(mut guard) = self.state.lock() {
            match label {
                "answer" => guard.answer_open = visible,
                "settings" => guard.settings_open = visible,
                "snipper" => guard.snipper_open = visible,
                "onboarding" => guard.onboarding_open = visible,
                "updater" => guard.updater_open = visible,
                "notepad" => guard.notepad_open = visible,
                _ => {}
            }
            if visible {
                guard.hud_visible = true;
            }
            guard.focus_unlocked = guard.settings_open
                || guard.onboarding_open
                || guard.snipper_open
                || guard.updater_open
                || guard.notepad_open
                || (visible && focus);
            set_focus_unlock_flag(guard.focus_unlocked);
        }
        self.emit_visibility(app);
        Ok(())
    }

    pub fn set_input_focus_unlock(
        &self,
        app: &AppHandle,
        label: &str,
        settings: &AppSettings,
        unlocked: bool,
    ) -> Result<StealthStatus, String> {
        set_focus_unlock_flag(unlocked);
        if let Ok(mut guard) = self.state.lock() {
            guard.focus_unlocked = unlocked;
        }
        let win = app
            .get_webview_window(label)
            .ok_or_else(|| format!("window `{label}` not found"))?;
        let per_win = per_window_stealth_config(label, &settings.stealth);
        let status = apply_window_stealth_state(&win, &per_win, unlocked)?;
        if unlocked {
            #[cfg(target_os = "windows")]
            let _ = focus_window_synced(&win);
            #[cfg(not(target_os = "windows"))]
            {
                let _ = win.set_focusable(true);
                let _ = win.set_focus();
            }
        }
        Ok(status)
    }

    pub fn begin_window_drag(&self, window: &WebviewWindow) -> Result<(), String> {
        #[cfg(target_os = "windows")]
        {
            begin_window_drag_windows(window)
        }
        #[cfg(not(target_os = "windows"))]
        {
            window.start_dragging().map_err(|e| e.to_string())
        }
    }

    fn position_pill_top_center(
        &self,
        pill: &WebviewWindow,
        logical_h: i32,
        preserve_origin: bool,
    ) -> Result<(i32, i32), String> {
        let monitor = pill
            .current_monitor()
            .map_err(|e| e.to_string())?
            .or_else(|| pill.primary_monitor().ok().flatten());

        let (mon_x, mon_y, mon_w, scale) = if let Some(m) = monitor {
            let pos = m.position();
            let size = m.size();
            (pos.x, pos.y, size.width as i32, m.scale_factor())
        } else {
            (0, 0, 1920, 1.0)
        };

        let physical_w = (f64::from(PILL_WIDTH_LOGICAL) * scale).round() as i32;
        let physical_h = (f64::from(logical_h) * scale).round() as i32;
        let top_offset = (f64::from(TOP_MARGIN_LOGICAL) * scale).round() as i32;

        // Preserve user horizontal drag once placed, keeping top anchor consistent.
        let current_x = pill
            .outer_position()
            .map(|p| p.x)
            .ok()
            .filter(|_| preserve_origin);

        let x = current_x.unwrap_or_else(|| mon_x + (mon_w - physical_w) / 2);
        let y = pill
            .outer_position()
            .map(|p| p.y)
            .ok()
            .filter(|_| preserve_origin)
            .unwrap_or(mon_y + top_offset);

        set_rect_no_activate(pill, x, y, physical_w, physical_h)?;
        Ok((x, y))
    }

    fn position_mode_overlay_top_right(
        &self,
        win: &WebviewWindow,
        label: &str,
        logical_w: i32,
        logical_h: i32,
    ) -> Result<(), String> {
        let already_positioned = self
            .state
            .lock()
            .map(|g| match label {
                "mcq" => g.mcq_positioned,
                "coding" => g.coding_positioned,
                _ => false,
            })
            .unwrap_or(false);
        if already_positioned {
            return Ok(());
        }

        let monitor = win
            .current_monitor()
            .ok()
            .flatten()
            .or_else(|| win.primary_monitor().ok().flatten());
        let (mon_x, mon_y, mon_w, scale) = if let Some(m) = monitor {
            let pos = m.position();
            let size = m.size();
            (pos.x, pos.y, size.width as i32, m.scale_factor())
        } else {
            (0, 0, 1920, 1.0)
        };

        let physical_w = (f64::from(logical_w) * scale).round() as i32;
        let physical_h = (f64::from(logical_h) * scale).round() as i32;
        let margin = (24.0 * scale).round() as i32;
        let x = mon_x + (mon_w - physical_w - margin).max(0);
        let y = mon_y + margin;

        set_rect_no_activate(win, x, y, physical_w, physical_h)?;
        if let Ok(mut guard) = self.state.lock() {
            match label {
                "mcq" => guard.mcq_positioned = true,
                "coding" => guard.coding_positioned = true,
                _ => {}
            }
        }
        Ok(())
    }
}

fn apply_window_stealth_state(
    window: &WebviewWindow,
    config: &StealthConfig,
    allow_focus: bool,
) -> Result<StealthStatus, String> {
    #[cfg(target_os = "windows")]
    {
        WindowsStealth.apply_with_focus_state(window, config, allow_focus)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = allow_focus;
        platform::apply_window_stealth(window, config)
    }
}

fn show_focused_window(window: &WebviewWindow, config: &StealthConfig) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        show_window_focused_synced(window, config)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = config;
        let _ = window.show();
        window.set_focus().map_err(|e| e.to_string())
    }
}

fn show_no_activate(window: &WebviewWindow, topmost: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        show_window_no_activate(window, topmost)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window.set_always_on_top(topmost);
        window.show().map_err(|e| e.to_string())
    }
}

fn hide_instant(window: &WebviewWindow) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        hide_window_instant(window)
    }
    #[cfg(not(target_os = "windows"))]
    {
        window.hide().map_err(|e| e.to_string())
    }
}

fn set_rect_no_activate(
    window: &WebviewWindow,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        set_window_rect_no_activate(window, x, y, w, h)
    }
    #[cfg(not(target_os = "windows"))]
    {
        use tauri::{PhysicalPosition, PhysicalSize};
        window
            .set_position(PhysicalPosition::new(x, y))
            .map_err(|e| e.to_string())?;
        window
            .set_size(PhysicalSize::new(w as u32, h as u32))
            .map_err(|e| e.to_string())
    }
}

fn set_focus_unlock_flag(unlocked: bool) {
    #[cfg(target_os = "windows")]
    {
        set_runtime_focus_unlock(unlocked);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = unlocked;
    }
}

fn set_focusable_flag(window: &WebviewWindow, focusable: bool) {
    #[cfg(target_os = "windows")]
    {
        let _ = set_window_focusable_style(window, focusable);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, focusable);
    }
}

#[cfg(target_os = "windows")]
async fn watch_popover_outside_interaction(
    app: AppHandle,
    pill_hwnd: usize,
    initial_fg: usize,
    generation: u64,
) {
    // Allow 240ms grace so opening click and SWP resize settle before polling outside clicks.
    tokio::time::sleep(Duration::from_millis(240)).await;
    let mut saw_mouse_down = any_mouse_button_down();
    loop {
        tokio::time::sleep(Duration::from_millis(60)).await;
        if POPOVER_WATCH_GEN.load(Ordering::Acquire) != generation {
            return;
        }
        if !is_window_visible_raw(pill_hwnd) {
            break;
        }
        let fg = foreground_hwnd_raw();
        let fg_switched = initial_fg != 0 && fg != 0 && fg != initial_fg && fg != pill_hwnd;
        let mouse_down = any_mouse_button_down();
        let clicked_outside = mouse_down && !saw_mouse_down && !cursor_inside_window_raw(pill_hwnd);
        saw_mouse_down = mouse_down;

        if fg_switched || clicked_outside {
            break;
        }
    }

    if POPOVER_WATCH_GEN.load(Ordering::Acquire) != generation {
        return;
    }
    let _ = app.emit_to("pill", "hud:collapse-popovers", ());
    if let Some(pill) = app.get_webview_window("pill") {
        let app_clone = app.clone();
        let _ = pill.run_on_main_thread(move || {
            if POPOVER_WATCH_GEN.load(Ordering::Acquire) != generation {
                return;
            }
            if let Some(pill_win) = app_clone.get_webview_window("pill") {
                let scale = pill_win.scale_factor().unwrap_or(1.0);
                let w = (f64::from(PILL_WIDTH_LOGICAL) * scale).round() as i32;
                let logical_h = if PILL_BANNER_OPEN.load(Ordering::Acquire) {
                    PILL_HEIGHT_BANNER
                } else {
                    PILL_HEIGHT_COLLAPSED
                };
                let h = (f64::from(logical_h) * scale).round() as i32;
                if let Ok(pos) = pill_win.outer_position() {
                    let _ = set_rect_no_activate(&pill_win, pos.x, pos.y, w, h);
                }
            }
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AnswerDeckPlacement {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    adjusted_pill_y: i32,
}

#[allow(clippy::too_many_arguments)]
fn compute_answer_below_pill_rect(
    pill_x: i32,
    pill_y: i32,
    pill_w: i32,
    pill_h: i32,
    desired_w: i32,
    desired_h: i32,
    gap: i32,
    min_answer_h: i32,
    monitor: Option<(i32, i32, i32, i32)>,
) -> AnswerDeckPlacement {
    let mut x = pill_x - (desired_w - pill_w) / 2;
    let mut adjusted_pill_y = pill_y;
    let mut y = adjusted_pill_y + pill_h + gap;
    let mut w = desired_w;
    let mut h = desired_h;

    if let Some((mon_x, mon_y, mon_w, mon_h)) = monitor {
        w = w.min(mon_w.max(240));
        let max_x = mon_x + (mon_w - w).max(0);
        x = x.clamp(mon_x, max_x);

        let mon_bottom = mon_y + mon_h;
        let min_h = min_answer_h.min((mon_h - pill_h - gap).max(140));
        if mon_bottom - y < min_h {
            adjusted_pill_y = (mon_bottom - min_h - gap - pill_h).max(mon_y);
            y = adjusted_pill_y + pill_h + gap;
        }
        let avail_h = (mon_bottom - y).max(min_h);
        h = h.min(avail_h);
    }

    AnswerDeckPlacement {
        x,
        y,
        w,
        h,
        adjusted_pill_y,
    }
}

fn should_restore_hud_on_relaunch(hud_visible: bool, pill_actually_visible: bool) -> bool {
    !hud_visible || !pill_actually_visible
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answer_deck_always_opens_below_toolbar_with_gap() {
        // Normal top-center placement
        let top = compute_answer_below_pill_rect(
            610,
            14,
            700,
            48,
            820,
            520,
            14,
            220,
            Some((0, 0, 1920, 1080)),
        );
        assert_eq!(top.y, 14 + 48 + 14);
        assert_eq!(top.adjusted_pill_y, 14);

        // Near bottom edge: never flips above pill; shrinks/lifts cleanly while staying below pill + gap
        let low = compute_answer_below_pill_rect(
            610,
            900,
            700,
            48,
            820,
            520,
            14,
            220,
            Some((0, 0, 1920, 1080)),
        );
        assert!(low.y >= low.adjusted_pill_y + 48 + 14);
        assert!(low.y + low.h <= 1080);
    }

    #[test]
    fn relaunch_restores_hud_when_hidden_or_pill_invisible() {
        assert!(should_restore_hud_on_relaunch(false, false));
        assert!(should_restore_hud_on_relaunch(true, false));
        assert!(!should_restore_hud_on_relaunch(true, true));
    }

    #[test]
    fn per_window_stealth_config_never_applies_click_through_to_settings_or_onboarding() {
        let cfg = StealthConfig {
            click_through: true,
            ..Default::default()
        };

        assert!(!per_window_stealth_config("settings", &cfg).click_through);
        assert!(!per_window_stealth_config("onboarding", &cfg).click_through);
        assert!(!per_window_stealth_config("snipper", &cfg).click_through);
        assert!(per_window_stealth_config("pill", &cfg).click_through);
        assert!(per_window_stealth_config("answer", &cfg).click_through);
        assert!(per_window_stealth_config("mcq", &cfg).click_through);
        assert!(per_window_stealth_config("coding", &cfg).click_through);
    }

    #[test]
    fn stealth_hw_changed_ignores_opacity_only_slider_changes() {
        let mut next = StealthConfig {
            opacity: 0.55,
            ..Default::default()
        };
        assert!(!stealth_hw_changed(&StealthConfig::default(), &next));

        next.click_through = true;
        assert!(stealth_hw_changed(&StealthConfig::default(), &next));
    }
}
