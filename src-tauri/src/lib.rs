pub mod ai;
pub mod config;
pub mod logger;
pub mod pipeline;
pub mod platform;
pub mod skills;
pub mod stt;
pub mod updater;
pub mod window_coordinator;

use ai::providers::verify_provider_api_key;
use ai::router::{StreamDelta, ai_routes_readiness_error};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use config::chats::{ChatSession, ChatStore, StoredAnswerEntry, load_chats, now_ms, save_chats};
use config::secrets;
use config::settings::{
    AppMode, AppSettings, LlmProviderId, WhisperModelId, load_settings, save_settings,
};
use logger::LogEntry;
use pipeline::{CaptureSummary, PipelineRuntime, PromptRunInput, read_dropped_text_file};
use platform::traits::{CaptureRect, KeyTyper, StealthStatus, TyperOptions};
use serde::Serialize;
use skills::loader::{
    coding_only_system_prompt, mcq_only_system_prompt, sanitize_mcq_output, save_custom_skill,
    strip_outer_code_fence,
};
use skills::profile::{CandidateProfile, load_profile, save_profile};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use stt::vad::SILERO_VAD_MODEL_URL;
use stt::whisper::{
    DownloadControl, ModelDownloadProgress, WhisperModelSpec, download_file_atomic,
};
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tracing::{error, info, warn};
use tracing_subscriber::prelude::*;
use updater::{UpdateDownloadProgress, UpdateInfo};
use window_coordinator::{HudVisibilitySnapshot, WindowCoordinator, stealth_hw_changed};

#[cfg(target_os = "linux")]
use platform::linux::typer::LinuxKeyTyper;
#[cfg(target_os = "windows")]
use platform::windows::typer::WindowsKeyTyper;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StagedSnapshotPayload {
    pub id: String,
    pub source: String,
    pub width: u32,
    pub height: u32,
    pub data_url: String,
    pub ocr_preview: String,
}

#[derive(Debug, Clone)]
pub struct PendingSnapshot {
    pub payload: StagedSnapshotPayload,
    pub base_prompt: String,
    pub ocr_elapsed_ms: Option<u64>,
    pub image_jpeg: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ModeOutputPayload {
    pub text: String,
    pub loading: bool,
    pub error: Option<String>,
}

pub struct AppState {
    pub settings: Mutex<AppSettings>,
    pub profile: Mutex<CandidateProfile>,
    pub chats: Mutex<ChatStore>,
    pub notepad_text: Mutex<String>,
    pub mcq_output: Mutex<ModeOutputPayload>,
    pub coding_output: Mutex<ModeOutputPayload>,
    pub staged_snapshot: Mutex<Option<PendingSnapshot>>,
    pub github_stats_cache: Mutex<Option<(std::time::Instant, GitHubRepoStats)>>,
    pub available_update: Mutex<Option<UpdateInfo>>,
    pub coordinator: WindowCoordinator,
    pub pipeline: Arc<PipelineRuntime>,
    pub download_control: DownloadControl,
    pub active_download: AtomicBool,
    pub active_update_install: AtomicBool,
    pub panic_generation: AtomicU64,
    #[cfg(target_os = "windows")]
    pub typer: WindowsKeyTyper,
    #[cfg(target_os = "linux")]
    pub typer: LinuxKeyTyper,
}

struct ActiveFlagGuard<'a>(&'a AtomicBool);

impl Drop for ActiveFlagGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitHubRepoStats {
    pub stars: u64,
    pub downloads: u64,
    pub forks: u64,
    pub repo_url: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppBootstrapPayload {
    pub os: &'static str,
    pub settings: AppSettings,
    pub stealth: StealthStatus,
    pub visibility: HudVisibilitySnapshot,
    pub api_keys_configured: HashMap<String, bool>,
    pub chats: Vec<ChatSession>,
    pub active_chat_id: String,
}

fn key_presence_map() -> HashMap<String, bool> {
    let mut map = HashMap::new();
    for provider in [
        "gemini",
        "groq",
        "openrouter",
        "openai",
        "anthropic",
        "custom",
        "deepgram",
        "azure_speech",
        "azure_region",
    ] {
        map.insert(
            provider.to_string(),
            secrets::load_api_key(provider).is_some(),
        );
    }
    map
}

fn build_bootstrap_payload(state: &AppState) -> AppBootstrapPayload {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    let mut stealth = platform::current_stealth_status();
    stealth.non_activating = settings.stealth.non_activating;
    #[cfg(target_os = "windows")]
    {
        stealth.capture_excluded = settings.stealth.exclude_from_capture;
    }
    #[cfg(not(target_os = "windows"))]
    {
        stealth.capture_excluded = false;
    }
    stealth.layered_stripped = settings.stealth.opaque_mode || !settings.stealth.click_through;
    let (chats, active_chat_id) = state
        .chats
        .lock()
        .map(|c| (c.sessions.clone(), c.active_session_id.clone()))
        .unwrap_or_else(|_| {
            let def = ChatStore::default();
            (def.sessions, def.active_session_id)
        });
    AppBootstrapPayload {
        os: std::env::consts::OS,
        settings,
        stealth,
        visibility: state.coordinator.snapshot(),
        api_keys_configured: key_presence_map(),
        chats,
        active_chat_id,
    }
}

#[tauri::command]
fn get_app_state(_app: AppHandle, state: State<AppState>) -> AppBootstrapPayload {
    build_bootstrap_payload(&state)
}

const GITHUB_STATS_TTL: std::time::Duration = std::time::Duration::from_secs(300);
const GITHUB_REPO_API: &str = "https://api.github.com/repos/anshcodes22/just-crack-it.io";
const GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/anshcodes22/just-crack-it.io/releases?per_page=100";

#[tauri::command]
async fn get_github_repo_stats(state: State<'_, AppState>) -> Result<GitHubRepoStats, String> {
    if let Ok(cache) = state.github_stats_cache.lock()
        && let Some((fetched_at, ref cached)) = *cache
        && fetched_at.elapsed() < GITHUB_STATS_TTL
    {
        return Ok(cached.clone());
    }

    let client = state.pipeline.http_client.clone();
    let repo_req = client
        .get(GITHUB_REPO_API)
        .header("User-Agent", "CrackIt-App")
        .header("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(6))
        .send();
    let releases_req = client
        .get(GITHUB_RELEASES_API)
        .header("User-Agent", "CrackIt-App")
        .header("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(6))
        .send();

    let (repo_res, releases_res) = tokio::join!(repo_req, releases_req);
    let repo_resp = repo_res.map_err(|e| format!("GitHub repo request failed: {e}"))?;
    if !repo_resp.status().is_success() {
        return Err(format!("GitHub repo HTTP {}", repo_resp.status()));
    }
    let repo_json: serde_json::Value = repo_resp
        .json()
        .await
        .map_err(|e| format!("GitHub repo JSON error: {e}"))?;

    let stars = repo_json["stargazers_count"].as_u64().unwrap_or(0);
    let forks = repo_json["forks_count"].as_u64().unwrap_or(0);

    let mut downloads = 0u64;
    if let Ok(rel_resp) = releases_res
        && rel_resp.status().is_success()
        && let Ok(rel_json) = rel_resp.json::<serde_json::Value>().await
        && let Some(arr) = rel_json.as_array()
    {
        for rel in arr {
            if let Some(assets) = rel["assets"].as_array() {
                for asset in assets {
                    downloads =
                        downloads.saturating_add(asset["download_count"].as_u64().unwrap_or(0));
                }
            }
        }
    }

    let stats = GitHubRepoStats {
        stars,
        downloads,
        forks,
        repo_url: "https://github.com/anshcodes22/just-crack-it.io".to_string(),
    };
    if let Ok(mut cache) = state.github_stats_cache.lock() {
        *cache = Some((std::time::Instant::now(), stats.clone()));
    }
    Ok(stats)
}

fn present_update_prompt(app: &AppHandle, state: &AppState, info: &UpdateInfo) {
    if let Ok(mut guard) = state.available_update.lock() {
        *guard = Some(info.clone());
    }
    let stealth = state
        .settings
        .lock()
        .map(|s| s.stealth.clone())
        .unwrap_or_default();
    let _ = state
        .coordinator
        .set_window_visible(app, "updater", true, true, &stealth);
    let _ = app.emit("hud:update-available", info);
}

#[tauri::command]
async fn check_for_app_update(
    app: AppHandle,
    state: State<'_, AppState>,
    open_if_available: Option<bool>,
) -> Result<UpdateInfo, String> {
    let info = updater::check_latest_release(
        &state.pipeline.http_client,
        std::time::Duration::from_secs(8),
    )
    .await?;
    if info.update_available {
        if let Ok(mut guard) = state.available_update.lock() {
            *guard = Some(info.clone());
        }
        if open_if_available.unwrap_or(false) {
            present_update_prompt(&app, &state, &info);
        }
    }
    Ok(info)
}

#[tauri::command]
fn get_pending_update(state: State<AppState>) -> Option<UpdateInfo> {
    state.available_update.lock().ok().and_then(|g| g.clone())
}

#[tauri::command]
fn dismiss_update_prompt(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let stealth = state
        .settings
        .lock()
        .map(|s| s.stealth.clone())
        .unwrap_or_default();
    state
        .coordinator
        .set_window_visible(&app, "updater", false, false, &stealth)
}

#[tauri::command]
async fn install_app_update(
    app: AppHandle,
    state: State<'_, AppState>,
    on_progress: Channel<UpdateDownloadProgress>,
) -> Result<String, String> {
    if state
        .active_update_install
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("An update installation is already in progress.".to_string());
    }
    let _guard = ActiveFlagGuard(&state.active_update_install);

    let info = match state.available_update.lock().ok().and_then(|g| g.clone()) {
        Some(cached) if cached.update_available && cached.download_url.is_some() => cached,
        _ => {
            let fresh = updater::check_latest_release(
                &state.pipeline.http_client,
                std::time::Duration::from_secs(10),
            )
            .await?;
            if let Ok(mut guard) = state.available_update.lock() {
                *guard = Some(fresh.clone());
            }
            fresh
        }
    };

    if !info.update_available {
        return Err(format!(
            "Already running the latest version (v{}).",
            info.current_version
        ));
    }

    let downloaded_path =
        updater::download_and_verify_update(&state.pipeline.http_client, &info, |prog| {
            let _ = on_progress.send(prog);
        })
        .await?;

    let _ = on_progress.send(UpdateDownloadProgress {
        downloaded_bytes: info.asset_size_bytes.unwrap_or(0),
        total_bytes: info.asset_size_bytes,
        percent: 100,
        stage: "installing",
        message: "Launching installer...".to_string(),
    });

    #[cfg(target_os = "windows")]
    {
        updater::launch_installer(&downloaded_path)?;
        let _ = state.pipeline.stop_listening();
        let app_exit = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            app_exit.exit(0);
        });
        Ok("Installer launched. CrackIt will close to complete the update.".to_string())
    }

    #[cfg(target_os = "linux")]
    {
        let path_for_install = downloaded_path.clone();
        let installed_and_relaunched =
            tokio::task::spawn_blocking(move || updater::install_linux_deb(&path_for_install))
                .await
                .map_err(|e| format!("Update installer task failed: {e}"))??;
        if installed_and_relaunched {
            let _ = state.pipeline.stop_listening();
            let app_exit = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                app_exit.exit(0);
            });
            Ok("Update installed. Restarting...".to_string())
        } else {
            Ok(format!(
                "Update downloaded to {} and opened in your package installer.",
                downloaded_path.display()
            ))
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Ok(format!(
            "Update downloaded to {}. Open the package to finish updating.",
            downloaded_path.display()
        ))
    }
}

#[tauri::command]
fn reset_settings_to_defaults(
    app: AppHandle,
    state: State<AppState>,
) -> Result<AppBootstrapPayload, String> {
    let next = AppSettings {
        onboarding_completed: true,
        ..Default::default()
    };
    save_settings(&app, &next)?;
    {
        let mut guard = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        *guard = next.clone();
    }
    let _ = state
        .coordinator
        .apply_stealth_to_all(&app, &next.stealth)?;
    let _ = state
        .coordinator
        .apply_mode(&app, next.app_mode, &next.stealth, next.window_gap_px);
    sync_global_shortcuts(&app, &next.shortcuts);
    let _ = app.emit("hud:settings-updated", &next);
    info!("all settings restored to defaults");
    Ok(build_bootstrap_payload(&state))
}

#[tauri::command]
fn restart_onboarding(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let next = {
        let mut guard = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        guard.onboarding_completed = false;
        guard.clone()
    };
    save_settings(&app, &next)?;
    let _ = app.emit("hud:settings-updated", &next);
    let _ = state
        .coordinator
        .set_window_visible(&app, "settings", false, false, &next.stealth);
    if let Some(onboarding) = app.get_webview_window("onboarding") {
        let _ = onboarding.center();
    }
    state
        .coordinator
        .set_window_visible(&app, "onboarding", true, true, &next.stealth)?;
    let _ = app.emit_to("onboarding", "hud:onboarding-reset", ());
    info!("onboarding wizard restarted from preferences");
    Ok(())
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<AppState>,
    next: AppSettings,
) -> Result<StealthStatus, String> {
    let next = config::settings::normalize_loaded_settings(next);
    save_settings(&app, &next)?;
    let (prev_mode, prev_stealth, prev_shortcuts, prev_gap) = {
        let mut guard = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        let old_mode = guard.app_mode;
        let old = guard.stealth.clone();
        let old_shortcuts = guard.shortcuts.clone();
        let old_gap = guard.window_gap_px;
        *guard = next.clone();
        (old_mode, old, old_shortcuts, old_gap)
    };
    if prev_shortcuts != next.shortcuts {
        sync_global_shortcuts(&app, &next.shortcuts);
    }
    if prev_mode != next.app_mode {
        let _ = state
            .coordinator
            .apply_mode(&app, next.app_mode, &next.stealth, next.window_gap_px);
    }
    let stealth = if stealth_hw_changed(&prev_stealth, &next.stealth) {
        state
            .coordinator
            .apply_stealth_to_all(&app, &next.stealth)?
    } else {
        let mut status = platform::current_stealth_status();
        status.non_activating = next.stealth.non_activating;
        #[cfg(target_os = "windows")]
        {
            status.capture_excluded = next.stealth.exclude_from_capture;
        }
        #[cfg(not(target_os = "windows"))]
        {
            status.capture_excluded = false;
        }
        status.layered_stripped = !next.stealth.click_through;
        status
    };
    if next.window_gap_px != prev_gap && state.coordinator.snapshot().answer_open {
        let _ = state.coordinator.open_answer_deck(&app, next.window_gap_px);
    }
    let _ = app.emit("hud:settings-updated", &next);
    Ok(stealth)
}

#[tauri::command]
fn set_provider_api_key(
    app: AppHandle,
    provider: String,
    api_key: String,
) -> Result<HashMap<String, bool>, String> {
    secrets::store_api_key(&provider, &api_key)?;
    let status = key_presence_map();
    let _ = app.emit("hud:keys-updated", &status);
    Ok(status)
}

#[tauri::command]
fn toggle_hud_visibility(
    app: AppHandle,
    state: State<AppState>,
) -> Result<HudVisibilitySnapshot, String> {
    let (stealth, gap_px) = state
        .settings
        .lock()
        .map(|s| (s.stealth.clone(), s.window_gap_px))
        .unwrap_or_else(|_| (Default::default(), 14));
    state
        .coordinator
        .toggle_all_visibility(&app, &stealth, gap_px)
}

fn execute_panic_wipe(app: &AppHandle, state: &AppState) -> Result<HudVisibilitySnapshot, String> {
    state.panic_generation.fetch_add(1, Ordering::SeqCst);
    let _ = state.pipeline.stop_listening();
    state.pipeline.clear_history();
    if let Ok(mut chats) = state.chats.lock() {
        chats.reset_all_sessions();
        let _ = save_chats(app, &chats);
        let _ = app.emit("hud:chats-updated", &*chats);
    }
    if let Ok(mut notepad) = state.notepad_text.lock() {
        notepad.clear();
        let _ = app.emit("hud:notepad-updated", "");
    }
    if let Ok(mut mcq) = state.mcq_output.lock() {
        *mcq = ModeOutputPayload::default();
        let _ = app.emit_to("mcq", "hud:mcq-output", mcq.clone());
    }
    if let Ok(mut coding) = state.coding_output.lock() {
        *coding = ModeOutputPayload::default();
        let _ = app.emit_to("coding", "hud:coding-output", coding.clone());
    }
    if let Ok(mut staged) = state.staged_snapshot.lock() {
        *staged = None;
        let _ = app.emit("hud:snapshot-staged", Option::<StagedSnapshotPayload>::None);
    }
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    state.typer.cancel();
    state.coordinator.panic_wipe(app)
}

#[tauri::command]
fn panic_wipe_hud(app: AppHandle, state: State<AppState>) -> Result<HudVisibilitySnapshot, String> {
    execute_panic_wipe(&app, &state)
}

#[tauri::command]
fn toggle_click_through(app: AppHandle, state: State<AppState>) -> Result<StealthStatus, String> {
    let updated = {
        let mut guard = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        guard.stealth.click_through = !guard.stealth.click_through;
        guard.clone()
    };
    save_settings(&app, &updated)?;
    let status = state
        .coordinator
        .apply_stealth_to_all(&app, &updated.stealth)?;
    let _ = app.emit("hud:settings-updated", &updated);
    Ok(status)
}

#[tauri::command]
fn set_pill_popover(app: AppHandle, state: State<AppState>, expanded: bool) -> Result<(), String> {
    state.coordinator.set_pill_popover(&app, expanded)
}

#[tauri::command]
fn set_pill_banner(app: AppHandle, state: State<AppState>, open: bool) -> Result<(), String> {
    state.coordinator.set_pill_banner(&app, open)
}

#[tauri::command]
fn open_answer_deck(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let gap = state.settings.lock().map(|s| s.window_gap_px).unwrap_or(14);
    state.coordinator.open_answer_deck(&app, gap)
}

#[tauri::command]
fn close_answer_deck(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    state.coordinator.close_answer_deck(&app)
}

fn toggle_answer_deck_surface(app: &AppHandle, state: &AppState) -> Result<bool, String> {
    let snap = state.coordinator.snapshot();
    let actually_visible = state.coordinator.is_window_actually_visible(app, "answer");
    let currently_open = snap.hud_visible && snap.answer_open && actually_visible;
    if currently_open {
        state.coordinator.close_answer_deck(app)?;
        Ok(false)
    } else {
        let gap = state.settings.lock().map(|s| s.window_gap_px).unwrap_or(14);
        state.coordinator.open_answer_deck(app, gap)?;
        Ok(true)
    }
}

#[tauri::command]
fn toggle_answer_deck(app: AppHandle, state: State<AppState>) -> Result<bool, String> {
    toggle_answer_deck_surface(&app, &state)
}

fn focus_chat_input_surface(app: &AppHandle, state: &AppState) -> Result<(), String> {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    let snap = state.coordinator.snapshot();
    let actually_visible = state.coordinator.is_window_actually_visible(app, "answer");
    if !(snap.hud_visible && snap.answer_open && actually_visible) {
        state
            .coordinator
            .open_answer_deck(app, settings.window_gap_px)?;
    }
    state
        .coordinator
        .set_input_focus_unlock(app, "answer", &settings, true)?;
    let _ = app.emit_to("answer", "hud:focus-followup", ());
    Ok(())
}

#[tauri::command]
fn focus_chat_input(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    focus_chat_input_surface(&app, &state)
}

#[tauri::command]
fn open_snipper(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    state.coordinator.open_snipper(&app, &settings.stealth)
}

#[tauri::command]
fn close_snipper(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let stealth = state
        .settings
        .lock()
        .map(|s| s.stealth.clone())
        .unwrap_or_default();
    state.coordinator.close_snipper(&app, &stealth)
}

static SETTINGS_HOTKEY_REGISTERED: AtomicBool = AtomicBool::new(false);
static CHAT_PREV_HOTKEY_REGISTERED: AtomicBool = AtomicBool::new(false);
static CHAT_NEXT_HOTKEY_REGISTERED: AtomicBool = AtomicBool::new(false);
static REGISTERED_SHORTCUTS: std::sync::OnceLock<Mutex<HashMap<String, bool>>> =
    std::sync::OnceLock::new();

fn registered_shortcuts_map() -> &'static Mutex<HashMap<String, bool>> {
    REGISTERED_SHORTCUTS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn toggle_settings_surface(
    app: &AppHandle,
    state: &AppState,
    open: Option<bool>,
) -> Result<(), String> {
    let tracked_open = state.coordinator.snapshot().settings_open;
    let actually_visible = state
        .coordinator
        .is_window_actually_visible(app, "settings");
    let is_focused = app
        .get_webview_window("settings")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false);
    // Only close on toggle when Settings is genuinely open, OS-visible, and focused.
    let currently_active = tracked_open && actually_visible && is_focused;
    let next_open = open.unwrap_or(!currently_active);
    let stealth = state
        .settings
        .lock()
        .map(|s| s.stealth.clone())
        .unwrap_or_default();
    state
        .coordinator
        .set_window_visible(app, "settings", next_open, next_open, &stealth)
}

#[tauri::command]
fn toggle_settings_window(
    app: AppHandle,
    state: State<AppState>,
    open: Option<bool>,
) -> Result<(), String> {
    toggle_settings_surface(&app, &state, open)
}

fn toggle_notepad_surface(
    app: &AppHandle,
    state: &AppState,
    open: Option<bool>,
) -> Result<bool, String> {
    let snap = state.coordinator.snapshot();
    let actually_visible = state.coordinator.is_window_actually_visible(app, "notepad");
    let currently_open = snap.hud_visible && snap.notepad_open && actually_visible;
    let next_open = open.unwrap_or(!currently_open);
    let stealth = state
        .settings
        .lock()
        .map(|s| s.stealth.clone())
        .unwrap_or_default();
    state
        .coordinator
        .set_window_visible(app, "notepad", next_open, next_open, &stealth)?;
    Ok(next_open)
}

#[tauri::command]
fn toggle_notepad_window(
    app: AppHandle,
    state: State<AppState>,
    open: Option<bool>,
) -> Result<bool, String> {
    toggle_notepad_surface(&app, &state, open)
}

fn apply_app_mode_surface(
    app: &AppHandle,
    state: &AppState,
    mode: AppMode,
) -> Result<HudVisibilitySnapshot, String> {
    let updated = {
        let mut guard = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        guard.app_mode = mode;
        guard.clone()
    };
    save_settings(app, &updated)?;
    let snap = state
        .coordinator
        .apply_mode(app, mode, &updated.stealth, updated.window_gap_px)?;
    let _ = app.emit("hud:settings-updated", &updated);
    info!(?mode, "switched application mode");
    Ok(snap)
}

fn toggle_app_mode_surface(
    app: &AppHandle,
    state: &AppState,
    target: AppMode,
) -> Result<HudVisibilitySnapshot, String> {
    let current = state
        .settings
        .lock()
        .map(|s| s.app_mode)
        .unwrap_or(AppMode::Normal);
    let next = if current == target {
        AppMode::Normal
    } else {
        target
    };
    apply_app_mode_surface(app, state, next)
}

#[tauri::command]
fn set_app_mode(
    app: AppHandle,
    state: State<AppState>,
    mode: AppMode,
) -> Result<HudVisibilitySnapshot, String> {
    apply_app_mode_surface(&app, &state, mode)
}

#[tauri::command]
fn get_mode_output(state: State<AppState>, mode: AppMode) -> ModeOutputPayload {
    match mode {
        AppMode::Mcq => state
            .mcq_output
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default(),
        AppMode::Coding => state
            .coding_output
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default(),
        AppMode::Normal => ModeOutputPayload::default(),
    }
}

fn store_and_emit_mode_output(
    app: &AppHandle,
    state: &AppState,
    mode: AppMode,
    payload: ModeOutputPayload,
) {
    match mode {
        AppMode::Mcq => {
            if let Ok(mut guard) = state.mcq_output.lock() {
                *guard = payload.clone();
            }
            let _ = app.emit_to("mcq", "hud:mcq-output", &payload);
        }
        AppMode::Coding => {
            if let Ok(mut guard) = state.coding_output.lock() {
                *guard = payload.clone();
            }
            let _ = app.emit_to("coding", "hud:coding-output", &payload);
        }
        AppMode::Normal => {}
    }
}

fn has_vision_capable_route(routes: &[config::settings::ProviderRoute]) -> bool {
    routes.iter().any(|r| {
        if !r.enabled {
            return false;
        }
        let key_name = match r.provider {
            LlmProviderId::Gemini => "gemini",
            LlmProviderId::Openai => "openai",
            LlmProviderId::Anthropic => "anthropic",
            LlmProviderId::Openrouter => "openrouter",
            _ => return false,
        };
        secrets::load_api_key(key_name).is_some()
    })
}

async fn capture_and_solve_for_mode(
    app: &AppHandle,
    mode: AppMode,
    request_id: String,
    rect: Option<CaptureRect>,
) -> Result<CaptureSummary, String> {
    let state = app.state::<AppState>();
    let settings = state
        .settings
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?
        .clone();

    if let Some(err) = ai_routes_readiness_error(&settings.routes) {
        store_and_emit_mode_output(
            app,
            &state,
            mode,
            ModeOutputPayload {
                text: String::new(),
                loading: false,
                error: Some(err.clone()),
            },
        );
        return Err(err);
    }

    let panic_gen = state.panic_generation.load(Ordering::Acquire);
    let target_label = match mode {
        AppMode::Mcq => "mcq",
        AppMode::Coding => "coding",
        AppMode::Normal => "pill",
    };

    // Ensure the mode overlay is visible without stealing focus.
    if let Some(win) = app.get_webview_window(target_label)
        && !state.coordinator.is_window_actually_visible(app, target_label)
    {
        let _ = state
            .coordinator
            .apply_mode(app, mode, &settings.stealth, settings.window_gap_px);
        let _ = win;
    }

    store_and_emit_mode_output(
        app,
        &state,
        mode,
        ModeOutputPayload {
            text: String::new(),
            loading: true,
            error: None,
        },
    );

    let (scale, origin_override) = if rect.is_some() {
        app.get_webview_window("snipper")
            .map(|w| {
                let s = w.scale_factor().unwrap_or(1.0);
                let pos = w.outer_position().ok().map(|p| (p.x, p.y));
                (s, pos)
            })
            .unwrap_or((1.0, None))
    } else {
        let s = app
            .get_webview_window(target_label)
            .and_then(|w| w.scale_factor().ok())
            .or_else(|| {
                app.get_webview_window("pill")
                    .and_then(|w| w.scale_factor().ok())
            })
            .unwrap_or(1.0);
        (s, None)
    };

    // Prefer direct JPEG vision on vision-capable providers so math, diagrams, and nested generics are accurate.
    let mut settings_for_cap = settings.clone();
    if has_vision_capable_route(&settings.routes) {
        settings_for_cap.ocr_prefer_text_fast_path = false;
    }

    let pipeline = Arc::clone(&state.pipeline);
    let capture_res = tokio::task::spawn_blocking(move || {
        pipeline.capture_screen_for_solve(scale, rect, origin_override, &settings_for_cap, false)
    })
    .await
    .map_err(|e| format!("capture worker panicked: {e}"))
    .and_then(|r| r);

    if state.panic_generation.load(Ordering::Acquire) != panic_gen {
        return Err("Cancelled by panic wipe".to_string());
    }

    let (summary, base_prompt, jpeg) = match capture_res {
        Ok(val) => val,
        Err(err) => {
            error!(?mode, error = %err, "mode screen capture failed");
            store_and_emit_mode_output(
                app,
                &state,
                mode,
                ModeOutputPayload {
                    text: String::new(),
                    loading: false,
                    error: Some(err.clone()),
                },
            );
            return Err(err);
        }
    };

    let (system_prompt, user_prompt) = match mode {
        AppMode::Mcq => (
            mcq_only_system_prompt(),
            format!("Identify the single correct option(s) only.\n\n{base_prompt}"),
        ),
        AppMode::Coding => (
            coding_only_system_prompt(&settings.coding_language),
            format!("Write only the clean optimal solution code.\n\n{base_prompt}"),
        ),
        AppMode::Normal => unreachable!(),
    };

    let mut raw_acc = String::new();
    let app_for_stream = app.clone();
    let stream_res = state
        .pipeline
        .run_mode_prompt_with_stream(
            &settings,
            &request_id,
            system_prompt,
            user_prompt,
            jpeg,
            |delta| {
                if app_for_stream
                    .state::<AppState>()
                    .panic_generation
                    .load(Ordering::Acquire)
                    != panic_gen
                {
                    return;
                }
                if delta.kind == "chunk"
                    && let Some(chunk) = &delta.text
                {
                    raw_acc.push_str(chunk);
                    if mode == AppMode::Coding {
                        let cleaned = strip_outer_code_fence(&raw_acc);
                        let st = app_for_stream.state::<AppState>();
                        store_and_emit_mode_output(
                            &app_for_stream,
                            &st,
                            mode,
                            ModeOutputPayload {
                                text: cleaned,
                                loading: true,
                                error: None,
                            },
                        );
                    }
                }
            },
        )
        .await;

    if state.panic_generation.load(Ordering::Acquire) != panic_gen {
        return Err("Cancelled by panic wipe".to_string());
    }

    match stream_res {
        Ok(full) => {
            let final_text = match mode {
                AppMode::Mcq => sanitize_mcq_output(&full),
                AppMode::Coding => strip_outer_code_fence(&full),
                AppMode::Normal => full,
            };
            store_and_emit_mode_output(
                app,
                &state,
                mode,
                ModeOutputPayload {
                    text: final_text,
                    loading: false,
                    error: None,
                },
            );
            Ok(summary)
        }
        Err(err) => {
            error!(?mode, error = %err, "mode AI solve failed");
            store_and_emit_mode_output(
                app,
                &state,
                mode,
                ModeOutputPayload {
                    text: String::new(),
                    loading: false,
                    error: Some(err.clone()),
                },
            );
            Err(err)
        }
    }
}

#[tauri::command]
fn get_notepad_text(state: State<AppState>) -> String {
    state
        .notepad_text
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default()
}

#[tauri::command]
fn set_notepad_text(app: AppHandle, state: State<AppState>, text: String) -> Result<(), String> {
    {
        let mut guard = state
            .notepad_text
            .lock()
            .map_err(|_| "notepad lock poisoned".to_string())?;
        *guard = text.clone();
    }
    let _ = app.emit("hud:notepad-updated", &text);
    Ok(())
}

#[tauri::command]
fn get_staged_snapshot(state: State<AppState>) -> Option<StagedSnapshotPayload> {
    state
        .staged_snapshot
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|p| p.payload.clone()))
}

#[tauri::command]
fn clear_staged_snapshot(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    if let Ok(mut guard) = state.staged_snapshot.lock() {
        *guard = None;
    }
    let _ = app.emit_to(
        "answer",
        "hud:snapshot-staged",
        Option::<StagedSnapshotPayload>::None,
    );
    Ok(())
}

#[tauri::command]
fn is_settings_shortcut_registered() -> bool {
    SETTINGS_HOTKEY_REGISTERED.load(Ordering::Acquire)
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct ChatSwitchShortcutsStatus {
    prev: bool,
    next: bool,
}

#[tauri::command]
fn get_chat_switch_shortcuts_registered() -> ChatSwitchShortcutsStatus {
    ChatSwitchShortcutsStatus {
        prev: CHAT_PREV_HOTKEY_REGISTERED.load(Ordering::Acquire),
        next: CHAT_NEXT_HOTKEY_REGISTERED.load(Ordering::Acquire),
    }
}

#[tauri::command]
fn get_registered_shortcuts_status() -> HashMap<String, bool> {
    registered_shortcuts_map()
        .lock()
        .map(|m| m.clone())
        .unwrap_or_default()
}

#[tauri::command]
fn set_input_focus_unlock(
    app: AppHandle,
    state: State<AppState>,
    window_label: String,
    unlocked: bool,
) -> Result<StealthStatus, String> {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    state
        .coordinator
        .set_input_focus_unlock(&app, &window_label, &settings, unlocked)
}

#[tauri::command]
fn begin_window_drag(window: WebviewWindow, state: State<AppState>) -> Result<(), String> {
    state.coordinator.begin_window_drag(&window)
}

#[tauri::command]
fn complete_onboarding(
    app: AppHandle,
    state: State<AppState>,
    next: AppSettings,
) -> Result<(), String> {
    let mut final_settings = next;
    final_settings.onboarding_completed = true;
    save_settings(&app, &final_settings)?;
    if let Ok(mut guard) = state.settings.lock() {
        *guard = final_settings.clone();
    }
    state.coordinator.set_window_visible(
        &app,
        "onboarding",
        false,
        false,
        &final_settings.stealth,
    )?;
    let _ = state
        .coordinator
        .apply_stealth_to_all(&app, &final_settings.stealth);
    let _ = app.emit("hud:settings-updated", &final_settings);
    Ok(())
}

#[tauri::command]
fn start_listening(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?
        .clone();
    state
        .pipeline
        .start_listening(app.clone(), settings.clone())?;
    if let Err(err) = state
        .coordinator
        .open_answer_deck(&app, settings.window_gap_px)
    {
        warn!(error = %err, "failed opening answer deck on voice capture start");
    }
    let _ = app.emit("hud:listening-changed", true);
    info!("live audio listening started");
    Ok(())
}

#[tauri::command]
fn stop_listening(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    state.pipeline.stop_listening()?;
    let _ = app.emit("hud:listening-changed", false);
    info!("live audio listening stopped");
    Ok(())
}

fn sync_active_chat_history(state: &AppState, store: &ChatStore) {
    state.pipeline.set_history(store.active_history_messages());
}

fn step_chat_session_and_emit(app: &AppHandle, state: &AppState, delta: isize) {
    let snapshot = if let Ok(mut guard) = state.chats.lock() {
        if !guard.step_session(delta) {
            return;
        }
        let _ = save_chats(app, &guard);
        sync_active_chat_history(state, &guard);
        Some(guard.clone())
    } else {
        None
    };
    if let Some(snap) = snapshot {
        let gap = state.settings.lock().map(|s| s.window_gap_px).unwrap_or(14);
        let _ = state.coordinator.open_answer_deck(app, gap);
        let _ = app.emit("hud:chats-updated", &snap);
    }
}

fn create_chat_session_and_open(app: &AppHandle, state: &AppState) -> Result<ChatStore, String> {
    let snapshot = {
        let mut guard = state
            .chats
            .lock()
            .map_err(|_| "chats lock poisoned".to_string())?;
        guard.create_session();
        save_chats(app, &guard)?;
        sync_active_chat_history(state, &guard);
        guard.clone()
    };
    let gap = state.settings.lock().map(|s| s.window_gap_px).unwrap_or(14);
    let _ = state.coordinator.open_answer_deck(app, gap);
    let _ = app.emit("hud:chats-updated", &snapshot);
    info!(session_id = %snapshot.active_session_id, "created new chat session");
    Ok(snapshot)
}

#[tauri::command]
fn create_chat_session(
    app: AppHandle,
    state: State<AppState>,
    prompt: Option<String>,
) -> Result<ChatStore, String> {
    let snapshot = {
        let mut guard = state
            .chats
            .lock()
            .map_err(|_| "chats lock poisoned".to_string())?;
        let new_id = guard.create_session().id.clone();
        if let Some(p) = prompt {
            guard.set_session_prompt(&new_id, p)?;
        }
        save_chats(&app, &guard)?;
        sync_active_chat_history(&state, &guard);
        guard.clone()
    };
    let _ = app.emit("hud:chats-updated", &snapshot);
    info!(session_id = %snapshot.active_session_id, "created new chat session");
    Ok(snapshot)
}

#[tauri::command]
fn set_chat_prompt(
    app: AppHandle,
    state: State<AppState>,
    session_id: String,
    prompt: String,
) -> Result<ChatStore, String> {
    let snapshot = {
        let mut guard = state
            .chats
            .lock()
            .map_err(|_| "chats lock poisoned".to_string())?;
        guard.set_session_prompt(&session_id, prompt)?;
        save_chats(&app, &guard)?;
        guard.clone()
    };
    let _ = app.emit("hud:chats-updated", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn select_chat_session(
    app: AppHandle,
    state: State<AppState>,
    session_id: String,
) -> Result<ChatStore, String> {
    let snapshot = {
        let mut guard = state
            .chats
            .lock()
            .map_err(|_| "chats lock poisoned".to_string())?;
        guard.select_session(&session_id)?;
        save_chats(&app, &guard)?;
        sync_active_chat_history(&state, &guard);
        guard.clone()
    };
    let _ = app.emit("hud:chats-updated", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn delete_chat_session(
    app: AppHandle,
    state: State<AppState>,
    session_id: String,
) -> Result<ChatStore, String> {
    let snapshot = {
        let mut guard = state
            .chats
            .lock()
            .map_err(|_| "chats lock poisoned".to_string())?;
        guard.delete_session(&session_id)?;
        save_chats(&app, &guard)?;
        sync_active_chat_history(&state, &guard);
        guard.clone()
    };
    let _ = app.emit("hud:chats-updated", &snapshot);
    info!(deleted = %session_id, active = %snapshot.active_session_id, "deleted chat session");
    Ok(snapshot)
}

#[tauri::command]
fn clear_session_history(app: AppHandle, state: State<AppState>) {
    // Starts a fresh active chat while keeping previous stored chats accessible via < >.
    if let Ok(mut guard) = state.chats.lock() {
        guard.create_session();
        let _ = save_chats(&app, &guard);
        sync_active_chat_history(&state, &guard);
        let _ = app.emit("hud:chats-updated", &*guard);
    } else {
        state.pipeline.clear_history();
        let _ = app.emit("hud:history-cleared", ());
    }
    info!("started new chat session");
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionDeltaEvent<'a> {
    session_id: &'a str,
    #[serde(flatten)]
    delta: &'a StreamDelta,
}

fn emit_loading_answer_card(
    app: &AppHandle,
    state: &AppState,
    settings: &AppSettings,
    session_id: &str,
    request_id: &str,
    source: &str,
    preview_prompt: &str,
) {
    let effective_skill = if let Ok(mut chats) = state.chats.lock() {
        let skill = if chats.prompt_for(session_id).is_empty() {
            "general".to_string()
        } else {
            "custom".to_string()
        };
        chats.upsert_entry_init(
            session_id,
            StoredAnswerEntry {
                id: request_id.to_string(),
                prompt: preview_prompt.to_string(),
                source: source.to_string(),
                skill_id: skill.clone(),
                provider: None,
                model: None,
                latency_ms: None,
                ocr_elapsed_ms: None,
                content: String::new(),
                streaming: true,
                error: None,
                created_at: now_ms(),
            },
        );
        let _ = app.emit("hud:chats-updated", &*chats);
        skill
    } else {
        "general".to_string()
    };
    let _ = state
        .coordinator
        .open_answer_deck(app, settings.window_gap_px);
    let payload = serde_json::json!({
        "sessionId": session_id,
        "requestId": request_id,
        "prompt": preview_prompt,
        "source": source,
        "skillId": effective_skill,
    });
    let _ = app.emit_to("answer", "hud:answer-init", payload);
}

fn emit_answer_error_delta(
    app: &AppHandle,
    state: &AppState,
    session_id: &str,
    request_id: &str,
    err: &str,
) {
    if let Ok(mut chats) = state.chats.lock() {
        chats.finalize_entry(
            session_id,
            request_id,
            None,
            None,
            None,
            None,
            Some(err.to_string()),
        );
        let _ = save_chats(app, &chats);
        let _ = app.emit("hud:chats-updated", &*chats);
    }
    let delta = StreamDelta {
        request_id: request_id.to_string(),
        kind: "error",
        provider: None,
        model: None,
        text: None,
        error: Some(err.to_string()),
        latency_ms: None,
    };
    let _ = app.emit_to(
        "answer",
        "hud:answer-delta",
        SessionDeltaEvent {
            session_id,
            delta: &delta,
        },
    );
}

struct StreamDispatchRequest {
    session_id: String,
    request_id: String,
    preview_prompt: String,
    prompt: String,
    source: String,
    ocr_elapsed_ms: Option<u64>,
    image_jpeg: Option<Vec<u8>>,
}

async fn dispatch_answer_prompt(
    app: &AppHandle,
    state: &State<'_, AppState>,
    req: StreamDispatchRequest,
) -> Result<(), String> {
    let start_panic_gen = state.panic_generation.load(Ordering::Acquire);
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    let profile = state
        .profile
        .lock()
        .map_err(|_| "profile lock poisoned".to_string())?
        .clone();

    let (history_for_session, session_prompt) = if let Ok(mut chats) = state.chats.lock() {
        let hist = chats.history_messages_for(&req.session_id);
        let sess_prompt = chats.prompt_for(&req.session_id);
        let effective_skill = if sess_prompt.is_empty() {
            "general".to_string()
        } else {
            "custom".to_string()
        };
        chats.upsert_entry_init(
            &req.session_id,
            StoredAnswerEntry {
                id: req.request_id.clone(),
                prompt: req.preview_prompt.clone(),
                source: req.source.clone(),
                skill_id: effective_skill,
                provider: None,
                model: None,
                latency_ms: None,
                ocr_elapsed_ms: req.ocr_elapsed_ms,
                content: String::new(),
                streaming: true,
                error: None,
                created_at: now_ms(),
            },
        );
        let _ = app.emit("hud:chats-updated", &*chats);
        (hist, sess_prompt)
    } else {
        (state.pipeline.snapshot_history(), String::new())
    };

    if state.panic_generation.load(Ordering::Acquire) != start_panic_gen {
        return Err("Cancelled by panic wipe".to_string());
    }
    state
        .coordinator
        .open_answer_deck(app, settings.window_gap_px)?;

    let effective_skill_id = if session_prompt.is_empty() {
        "general"
    } else {
        "custom"
    };
    let mut init_payload = serde_json::json!({
        "sessionId": req.session_id,
        "requestId": req.request_id,
        "prompt": req.preview_prompt,
        "source": req.source,
        "skillId": effective_skill_id,
    });
    if let Some(ms) = req.ocr_elapsed_ms {
        init_payload["ocrElapsedMs"] = serde_json::json!(ms);
    }
    let _ = app.emit_to("answer", "hud:answer-init", init_payload);

    let target_session_id = req.session_id.clone();
    let request_id_copy = req.request_id.clone();
    let mut last_provider: Option<String> = None;
    let mut last_model: Option<String> = None;
    let mut last_latency: Option<u64> = None;
    let mut last_error: Option<String> = None;

    let stream_res = state
        .pipeline
        .run_prompt_with_stream(
            app,
            &settings,
            &profile,
            PromptRunInput {
                request_id: req.request_id,
                prompt: req.prompt,
                image_jpeg: req.image_jpeg,
                history_override: Some(history_for_session),
                session_prompt: Some(session_prompt),
            },
            |delta| {
                if app
                    .state::<AppState>()
                    .panic_generation
                    .load(Ordering::Acquire)
                    != start_panic_gen
                {
                    return;
                }
                if delta.provider.is_some() {
                    last_provider = delta.provider.clone();
                }
                if delta.model.is_some() {
                    last_model = delta.model.clone();
                }
                if delta.latency_ms.is_some() {
                    last_latency = delta.latency_ms;
                }
                if let Some(err) = &delta.error {
                    last_error = Some(err.clone());
                }
                let _ = app.emit_to(
                    "answer",
                    "hud:answer-delta",
                    SessionDeltaEvent {
                        session_id: &target_session_id,
                        delta: &delta,
                    },
                );
            },
        )
        .await;

    if state.panic_generation.load(Ordering::Acquire) != start_panic_gen {
        return Err("Cancelled by panic wipe".to_string());
    }

    let (final_content, final_error) = match &stream_res {
        Ok(answer) => (Some(answer.clone()), None),
        Err(err) => (None, last_error.or_else(|| Some(err.clone()))),
    };

    if let Ok(mut chats) = state.chats.lock() {
        chats.finalize_entry(
            &target_session_id,
            &request_id_copy,
            last_provider,
            last_model,
            last_latency,
            final_content,
            final_error,
        );
        let _ = save_chats(app, &chats);
        sync_active_chat_history(state, &chats);
        let _ = app.emit("hud:chats-updated", &*chats);
    }

    stream_res.map(|_| ())
}

#[tauri::command]
async fn capture_and_solve(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    rect: Option<CaptureRect>,
    custom_prompt: Option<String>,
    skip_if_unchanged: bool,
) -> Result<CaptureSummary, String> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?
        .clone();
    if settings.app_mode != AppMode::Normal {
        return capture_and_solve_for_mode(&app, settings.app_mode, request_id, rect).await;
    }
    let has_custom_prompt = custom_prompt
        .as_deref()
        .map(str::trim)
        .is_some_and(|p| !p.is_empty());
    let stage_only = !skip_if_unchanged && !has_custom_prompt;

    if !stage_only && let Some(err) = ai_routes_readiness_error(&settings.routes) {
        return Err(err);
    }
    let (scale, origin_override) = if rect.is_some() {
        app.get_webview_window("snipper")
            .map(|w| {
                let s = w.scale_factor().unwrap_or(1.0);
                let pos = w.outer_position().ok().map(|p| (p.x, p.y));
                (s, pos)
            })
            .unwrap_or_else(|| {
                let s = app
                    .get_webview_window("pill")
                    .and_then(|w| w.scale_factor().ok())
                    .unwrap_or(1.0);
                (s, None)
            })
    } else {
        let s = app
            .get_webview_window("pill")
            .and_then(|w| w.scale_factor().ok())
            .unwrap_or(1.0);
        (s, None)
    };

    let panic_gen = state.panic_generation.load(Ordering::Acquire);
    let source_kind = if rect.is_some() { "snip" } else { "screen" };

    if stage_only {
        let pipeline = Arc::clone(&state.pipeline);
        let settings_for_cap = settings.clone();
        let staged = tokio::task::spawn_blocking(move || {
            pipeline.capture_screen_for_staging(scale, rect, origin_override, &settings_for_cap)
        })
        .await
        .map_err(|e| format!("capture worker panicked: {e}"))
        .and_then(|r| r)?;

        if state.panic_generation.load(Ordering::Acquire) != panic_gen {
            return Err("Cancelled by panic wipe".to_string());
        }

        let snapshot_id = format!("snap-{}", now_ms());
        let payload = StagedSnapshotPayload {
            id: snapshot_id,
            source: source_kind.to_string(),
            width: staged.width,
            height: staged.height,
            data_url: format!(
                "data:image/jpeg;base64,{}",
                BASE64.encode(&staged.preview_jpeg)
            ),
            ocr_preview: staged.summary.ocr_preview.clone(),
        };
        if let Ok(mut guard) = state.staged_snapshot.lock() {
            *guard = Some(PendingSnapshot {
                payload: payload.clone(),
                base_prompt: staged.base_prompt,
                ocr_elapsed_ms: staged.summary.ocr_elapsed_ms,
                image_jpeg: staged.image_jpeg,
            });
        }
        let _ = focus_chat_input_surface(&app, &state);
        let _ = app.emit_to("answer", "hud:snapshot-staged", Some(&payload));
        return Ok(staged.summary);
    }

    let target_session_id = state
        .chats
        .lock()
        .map(|c| c.active_session_id.clone())
        .unwrap_or_default();

    if !skip_if_unchanged {
        let initial_preview = if rect.is_some() {
            "Capturing selected region and analyzing..."
        } else {
            "Capturing screen and analyzing..."
        };
        emit_loading_answer_card(
            &app,
            &state,
            &settings,
            &target_session_id,
            &request_id,
            source_kind,
            initial_preview,
        );
    }

    let pipeline = Arc::clone(&state.pipeline);
    let settings_for_cap = settings.clone();
    let capture_res = tokio::task::spawn_blocking(move || {
        pipeline.capture_screen_for_solve(
            scale,
            rect,
            origin_override,
            &settings_for_cap,
            skip_if_unchanged,
        )
    })
    .await
    .map_err(|e| format!("capture worker panicked: {e}"))
    .and_then(|r| r);

    if state.panic_generation.load(Ordering::Acquire) != panic_gen {
        return Err("Cancelled by panic wipe".to_string());
    }

    let (summary, base_prompt, jpeg) = match capture_res {
        Ok(val) => val,
        Err(err) => {
            error!(source = source_kind, error = %err, "screen capture/OCR failed");
            if !skip_if_unchanged {
                emit_answer_error_delta(&app, &state, &target_session_id, &request_id, &err);
            }
            return Err(err);
        }
    };

    if summary.skipped_unchanged {
        return Ok(summary);
    }

    let final_prompt = match custom_prompt.filter(|p| !p.trim().is_empty()) {
        Some(custom) => format!("{custom}\n\n{base_prompt}"),
        None => base_prompt,
    };

    if let Err(err) = dispatch_answer_prompt(
        &app,
        &state,
        StreamDispatchRequest {
            session_id: target_session_id,
            request_id: request_id.clone(),
            preview_prompt: summary.ocr_preview.clone(),
            prompt: final_prompt,
            source: source_kind.to_string(),
            ocr_elapsed_ms: summary.ocr_elapsed_ms,
            image_jpeg: jpeg,
        },
    )
    .await
    {
        error!(source = source_kind, error = %err, "AI solve dispatch failed");
        return Err(err);
    }

    Ok(summary)
}

#[tauri::command]
async fn ask_ai_prompt(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    prompt: String,
    source: Option<String>,
    staged_snapshot_id: Option<String>,
) -> Result<(), String> {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    if let Some(err) = ai_routes_readiness_error(&settings.routes) {
        return Err(err);
    }

    let pending = if let Some(target_id) = staged_snapshot_id {
        let taken = state.staged_snapshot.lock().ok().and_then(|mut guard| {
            if guard.as_ref().is_some_and(|p| p.payload.id == target_id) {
                guard.take()
            } else {
                None
            }
        });
        let _ = app.emit_to(
            "answer",
            "hud:snapshot-staged",
            Option::<StagedSnapshotPayload>::None,
        );
        taken
    } else {
        None
    };

    let target_session_id = state
        .chats
        .lock()
        .map(|c| c.active_session_id.clone())
        .unwrap_or_default();

    if let Some(snap) = pending {
        let user_prompt = prompt.trim();
        let preview_prompt = if user_prompt.is_empty() {
            if !snap.payload.ocr_preview.trim().is_empty() {
                snap.payload.ocr_preview.clone()
            } else if snap.payload.source == "snip" {
                "Analyze snipped region".to_string()
            } else {
                "Analyze captured screen".to_string()
            }
        } else {
            user_prompt.to_string()
        };
        let final_prompt = if user_prompt.is_empty() {
            snap.base_prompt
        } else {
            format!("{user_prompt}\n\n{}", snap.base_prompt)
        };
        return dispatch_answer_prompt(
            &app,
            &state,
            StreamDispatchRequest {
                session_id: target_session_id,
                request_id,
                preview_prompt,
                prompt: final_prompt,
                source: snap.payload.source,
                ocr_elapsed_ms: snap.ocr_elapsed_ms,
                image_jpeg: snap.image_jpeg,
            },
        )
        .await;
    }

    dispatch_answer_prompt(
        &app,
        &state,
        StreamDispatchRequest {
            session_id: target_session_id,
            request_id,
            preview_prompt: prompt.clone(),
            prompt,
            source: source.unwrap_or_else(|| "chat".to_string()),
            ocr_elapsed_ms: None,
            image_jpeg: None,
        },
    )
    .await
}

#[tauri::command]
async fn solve_dropped_file(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    path: String,
) -> Result<(), String> {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    if let Some(err) = ai_routes_readiness_error(&settings.routes) {
        return Err(err);
    }
    let panic_gen = state.panic_generation.load(Ordering::Acquire);
    let target_session_id = state
        .chats
        .lock()
        .map(|c| c.active_session_id.clone())
        .unwrap_or_default();
    emit_loading_answer_card(
        &app,
        &state,
        &settings,
        &target_session_id,
        &request_id,
        "screen",
        "Reading dropped file...",
    );
    let pipeline = Arc::clone(&state.pipeline);
    let drop_path = PathBuf::from(path);
    let prepared = tokio::task::spawn_blocking(move || {
        pipeline.prepare_dropped_file_for_solve(&drop_path, &settings)
    })
    .await
    .map_err(|e| format!("drop worker panicked: {e}"))
    .and_then(|r| r);

    if state.panic_generation.load(Ordering::Acquire) != panic_gen {
        return Err("Cancelled by panic wipe".to_string());
    }

    let prepared = match prepared {
        Ok(p) => p,
        Err(err) => {
            error!(error = %err, "dropped file solve failed");
            emit_answer_error_delta(&app, &state, &target_session_id, &request_id, &err);
            return Err(err);
        }
    };

    dispatch_answer_prompt(
        &app,
        &state,
        StreamDispatchRequest {
            session_id: target_session_id,
            request_id,
            preview_prompt: prepared.preview,
            prompt: prepared.prompt,
            source: "screen".to_string(),
            ocr_elapsed_ms: prepared.ocr_elapsed_ms,
            image_jpeg: prepared.image_jpeg,
        },
    )
    .await
}

#[tauri::command]
fn read_dropped_text(path: String) -> Result<String, String> {
    read_dropped_text_file(&PathBuf::from(path))
}

#[tauri::command]
fn list_whisper_models(state: State<AppState>) -> Vec<WhisperModelSpec> {
    state.pipeline.whisper.list_models()
}

#[tauri::command]
async fn download_whisper_model(
    app: AppHandle,
    state: State<'_, AppState>,
    model_id: WhisperModelId,
    on_progress: Channel<ModelDownloadProgress>,
) -> Result<String, String> {
    if state
        .active_download
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("Another Whisper model download is already in progress.".to_string());
    }
    let _download_guard = ActiveFlagGuard(&state.active_download);

    let vad_dest = state.pipeline.models_dir.join("ggml-silero-v5.1.2.bin");
    if !vad_dest.is_file() {
        let _ = download_file_atomic(
            &state.pipeline.download_client,
            SILERO_VAD_MODEL_URL,
            &vad_dest,
            |_, _| {},
        )
        .await;
    }

    info!(?model_id, "starting whisper model download");
    let path = state
        .pipeline
        .whisper
        .download_model(
            &state.pipeline.download_client,
            model_id,
            &state.download_control,
            |prog| {
                let _ = on_progress.send(prog);
            },
        )
        .await?;
    info!(?model_id, path = %path.display(), "whisper model download complete");
    let _ = app.emit(
        "hud:whisper-models-updated",
        state.pipeline.whisper.list_models(),
    );
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
fn pause_whisper_download(state: State<AppState>) {
    state.download_control.pause();
    info!("whisper model download paused");
}

#[tauri::command]
fn resume_whisper_download(state: State<AppState>) {
    state.download_control.resume();
    info!("whisper model download resumed");
}

#[tauri::command]
fn cancel_whisper_download(state: State<AppState>) {
    state.download_control.cancel();
    info!("whisper model download cancelled");
}

#[tauri::command]
async fn verify_provider_key(
    state: State<'_, AppState>,
    provider: LlmProviderId,
    api_key: Option<String>,
    base_url: Option<String>,
) -> Result<String, String> {
    let provider_str = match provider {
        LlmProviderId::Gemini => "gemini",
        LlmProviderId::Groq => "groq",
        LlmProviderId::Openrouter => "openrouter",
        LlmProviderId::Openai => "openai",
        LlmProviderId::Anthropic => "anthropic",
        LlmProviderId::Ollama => "ollama",
        LlmProviderId::Custom => "custom",
    };
    let effective_key = api_key
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| secrets::load_api_key(provider_str))
        .unwrap_or_default();

    verify_provider_api_key(
        &state.pipeline.http_client,
        provider,
        base_url.as_deref(),
        &effective_key,
    )
    .await
}

#[tauri::command]
fn get_app_logs() -> Vec<LogEntry> {
    logger::list_entries()
}

#[tauri::command]
fn clear_app_logs() {
    logger::clear_entries();
}

#[tauri::command]
fn log_frontend_event(level: String, source: String, message: String) {
    logger::record(&level, &source, &message);
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return Err("Only http/https URLs are permitted".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/c", "start", "", trimmed])
            .spawn()
            .map_err(|e| format!("failed opening browser: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| format!("failed opening browser: {e}"))?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| format!("failed opening browser: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
fn get_candidate_profile(state: State<AppState>) -> CandidateProfile {
    state.profile.lock().map(|p| p.clone()).unwrap_or_default()
}

#[tauri::command]
fn save_candidate_profile(
    app: AppHandle,
    state: State<AppState>,
    profile: CandidateProfile,
) -> Result<(), String> {
    save_profile(&app, &profile)?;
    if let Ok(mut guard) = state.profile.lock() {
        *guard = profile;
    }
    Ok(())
}

#[tauri::command]
fn save_skill_prompt(app: AppHandle, skill_id: String, markdown: String) -> Result<String, String> {
    let path = save_custom_skill(&app, &skill_id, &markdown)?;
    Ok(path.to_string_lossy().into_owned())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TyperStateEvent {
    state: &'static str,
    typed_chars: usize,
    total_chars: usize,
    remaining_secs: Option<u8>,
}

#[tauri::command]
async fn auto_type_text(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
) -> Result<(), String> {
    let (wpm, trim_indent, delay_secs) = state
        .settings
        .lock()
        .map(|s| (s.typer_wpm, s.typer_trim_indent, s.typer_delay_secs.min(15)))
        .unwrap_or((88, true, 5));

    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        use platform::typer_steps::build_typer_steps;

        let total_chars = build_typer_steps(&text).len();
        if total_chars == 0 {
            return Err("Code snippet is empty — nothing to auto-type.".to_string());
        }
        if state.typer.is_active() {
            return Err("Auto-typer is already active.".to_string());
        }

        let typer = state.typer.clone();
        let app_handle = app.clone();
        let text_for_fallback = text.clone();
        let expected_gen = typer.reset();

        if delay_secs > 0 {
            let mut aborted = false;
            for rem in (1..=delay_secs).rev() {
                let _ = app.emit(
                    "hud:typer-state",
                    TyperStateEvent {
                        state: "countdown",
                        typed_chars: 0,
                        total_chars,
                        remaining_secs: Some(rem),
                    },
                );
                for _ in 0..20 {
                    if typer.current_generation() != expected_gen || typer.is_aborted() {
                        aborted = true;
                        break;
                    }
                    if typer.should_skip_countdown() {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                }
                if aborted || typer.should_skip_countdown() {
                    break;
                }
            }
            if aborted || typer.current_generation() != expected_gen || typer.is_aborted() {
                typer.finish_if_gen(expected_gen);
                if typer.current_generation() == expected_gen {
                    let _ = app.emit(
                        "hud:typer-state",
                        TyperStateEvent {
                            state: "cancelled",
                            typed_chars: 0,
                            total_chars,
                            remaining_secs: None,
                        },
                    );
                }
                return Err("Auto-typing stopped".to_string());
            }
        }

        let res = tokio::task::spawn_blocking(move || {
            let mut last_state = "";
            let mut last_emit_chars = 0usize;
            typer.type_armed_with_gen(
                &text,
                &TyperOptions {
                    wpm,
                    trim_auto_indent: trim_indent,
                },
                expected_gen,
                |state_str, typed_chars, total_chars| {
                    // Emit on every state transition and periodically during typing to keep UI snappy.
                    if state_str != last_state
                        || typed_chars == total_chars
                        || typed_chars.saturating_sub(last_emit_chars) >= 8
                    {
                        last_state = state_str;
                        last_emit_chars = typed_chars;
                        let _ = app_handle.emit(
                            "hud:typer-state",
                            TyperStateEvent {
                                state: state_str,
                                typed_chars,
                                total_chars,
                                remaining_secs: None,
                            },
                        );
                    }
                },
            )
        })
        .await
        .map_err(|e| format!("typer task error: {e}"))?;

        if let Err(err) = res {
            return handle_typer_result(&app, err, &text_for_fallback);
        }
        Ok(())
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (app, text, wpm, trim_indent, delay_secs);
        Err("Auto-typer is supported on Windows and Linux.".to_string())
    }
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn handle_typer_result(app: &AppHandle, err: String, fallback_text: &str) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    if err.contains("Administrator")
        || err.contains("requires `xdotool`")
        || err.contains("rejected keystroke")
    {
        let _ = app.clipboard().write_text(fallback_text);
        #[cfg(target_os = "windows")]
        return Err(
            "Target window is running as Administrator (Windows UIPI blocks typing from standard apps). Snippet copied to clipboard — press Ctrl+V to paste, or run CrackIt as Administrator."
                .to_string(),
        );
        #[cfg(target_os = "linux")]
        return Err(format!(
            "{err} Snippet copied to clipboard — press Ctrl+V to paste."
        ));
    }
    Err(err)
}

#[tauri::command]
async fn start_tap_type(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
) -> Result<(), String> {
    let trim_indent = state
        .settings
        .lock()
        .map(|s| s.typer_trim_indent)
        .unwrap_or(true);

    #[cfg(target_os = "windows")]
    {
        use platform::windows::typer::build_typer_steps;
        if build_typer_steps(&text).is_empty() {
            return Err("Code snippet is empty — nothing to tap-type.".to_string());
        }
        if state.typer.is_active() {
            state.typer.cancel();
        }
        let typer = state.typer.clone();
        let app_handle = app.clone();
        let text_for_fallback = text.clone();
        let res = tokio::task::spawn_blocking(move || {
            typer.run_tap_session(&text, trim_indent, |state_str, typed_chars, total_chars| {
                let _ = app_handle.emit(
                    "hud:typer-state",
                    TyperStateEvent {
                        state: state_str,
                        typed_chars,
                        total_chars,
                        remaining_secs: None,
                    },
                );
            })
        })
        .await
        .map_err(|e| format!("tap-typer task error: {e}"))?;

        if let Err(err) = res {
            return handle_typer_result(&app, err, &text_for_fallback);
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, text, trim_indent);
        Err("Tap-to-Type implemented for Windows only".to_string())
    }
}

#[tauri::command]
fn pause_auto_type(app: AppHandle, state: State<AppState>) {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        state.typer.pause();
        if state.typer.is_active() {
            let _ = app.emit(
                "hud:typer-state",
                TyperStateEvent {
                    state: "paused",
                    typed_chars: 0,
                    total_chars: 0,
                    remaining_secs: None,
                },
            );
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let _ = (app, state);
}

#[tauri::command]
fn resume_auto_type(app: AppHandle, state: State<AppState>) {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        let was_paused = state.typer.is_paused();
        state.typer.skip_countdown();
        state.typer.resume();
        if was_paused && state.typer.is_active() {
            let _ = app.emit(
                "hud:typer-state",
                TyperStateEvent {
                    state: "typing",
                    typed_chars: 0,
                    total_chars: 0,
                    remaining_secs: None,
                },
            );
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let _ = (app, state);
}

#[tauri::command]
fn cancel_auto_type(app: AppHandle, state: State<AppState>) {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        state.typer.cancel();
        let _ = app.emit(
            "hud:typer-state",
            TyperStateEvent {
                state: "cancelled",
                typed_chars: 0,
                total_chars: 0,
                remaining_secs: None,
            },
        );
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let _ = (app, state);
}

#[tauri::command]
fn quit_app(app: AppHandle, state: State<AppState>) {
    let _ = state.pipeline.stop_listening();
    app.exit(0);
}

fn sync_global_shortcuts(app: &AppHandle, shortcuts: &std::collections::BTreeMap<String, String>) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    SETTINGS_HOTKEY_REGISTERED.store(false, Ordering::Release);
    CHAT_PREV_HOTKEY_REGISTERED.store(false, Ordering::Release);
    CHAT_NEXT_HOTKEY_REGISTERED.store(false, Ordering::Release);

    let mut status_map: HashMap<String, bool> = HashMap::new();
    let canonical = config::settings::default_shortcuts();
    for action in canonical.keys() {
        let accelerator = shortcuts
            .get(action)
            .map(String::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| canonical[action].as_str());
        let action_name = action.clone();
        if let Err(err) = gs.on_shortcut(accelerator, move |app_handle, _shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let state = app_handle.state::<AppState>();
            match action_name.as_str() {
                "visibility" => {
                    let (stealth, gap_px) = state
                        .settings
                        .lock()
                        .map(|s| (s.stealth.clone(), s.window_gap_px))
                        .unwrap_or_else(|_| (Default::default(), 14));
                    let _ = state
                        .coordinator
                        .toggle_all_visibility(app_handle, &stealth, gap_px);
                }
                "panic" => {
                    let _ = execute_panic_wipe(app_handle, &state);
                }
                "click_through" => {
                    if let Ok(mut settings) = state.settings.lock() {
                        settings.stealth.click_through = !settings.stealth.click_through;
                        let clone = settings.clone();
                        drop(settings);
                        let _ = save_settings(app_handle, &clone);
                        let _ = state
                            .coordinator
                            .apply_stealth_to_all(app_handle, &clone.stealth);
                        let _ = app_handle.emit("hud:settings-updated", &clone);
                    }
                }
                "snap" => {
                    let mode = state
                        .settings
                        .lock()
                        .map(|s| s.app_mode)
                        .unwrap_or(AppMode::Normal);
                    if mode == AppMode::Normal {
                        let _ = app_handle.emit("hud:shortcut-snap", ());
                    } else {
                        let handle = app_handle.clone();
                        let req_id = format!("mode-snap-{}", now_ms());
                        tauri::async_runtime::spawn(async move {
                            let _ = capture_and_solve_for_mode(&handle, mode, req_id, None).await;
                        });
                    }
                }
                "snip" => {
                    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
                    let _ = state
                        .coordinator
                        .open_snipper(app_handle, &settings.stealth);
                    let _ = app_handle.emit("hud:shortcut-snip", ());
                }
                "mic_toggle" => {
                    let _ = app_handle.emit("hud:shortcut-mic", ());
                }
                "chat_focus" => {
                    let _ = toggle_answer_deck_surface(app_handle, &state);
                }
                "chat_input" => {
                    let _ = focus_chat_input_surface(app_handle, &state);
                }
                "chat_new" => {
                    let _ = create_chat_session_and_open(app_handle, &state);
                }
                "chat_prev" => {
                    step_chat_session_and_emit(app_handle, &state, -1);
                }
                "chat_next" => {
                    step_chat_session_and_emit(app_handle, &state, 1);
                }
                "notepad" => {
                    let _ = toggle_notepad_surface(app_handle, &state, None);
                }
                "mode_mcq" => {
                    let _ = toggle_app_mode_surface(app_handle, &state, AppMode::Mcq);
                }
                "mode_coding" => {
                    let _ = toggle_app_mode_surface(app_handle, &state, AppMode::Coding);
                }
                "settings" => {
                    let _ = toggle_settings_surface(app_handle, &state, None);
                }
                _ => {}
            }
        }) {
            warn!(shortcut = %accelerator, action = %action, error = %err, "failed registering global shortcut");
            status_map.insert(action.clone(), false);
            match action.as_str() {
                "settings" => SETTINGS_HOTKEY_REGISTERED.store(false, Ordering::Release),
                "chat_prev" => CHAT_PREV_HOTKEY_REGISTERED.store(false, Ordering::Release),
                "chat_next" => CHAT_NEXT_HOTKEY_REGISTERED.store(false, Ordering::Release),
                _ => {}
            }
        } else {
            status_map.insert(action.clone(), true);
            match action.as_str() {
                "settings" => SETTINGS_HOTKEY_REGISTERED.store(true, Ordering::Release),
                "chat_prev" => CHAT_PREV_HOTKEY_REGISTERED.store(true, Ordering::Release),
                "chat_next" => CHAT_NEXT_HOTKEY_REGISTERED.store(true, Ordering::Release),
                _ => {}
            }
        }
    }
    if let Ok(mut guard) = registered_shortcuts_map().lock() {
        *guard = status_map.clone();
    }
    let _ = app.emit("hud:shortcuts-status", &status_map);
}

pub fn run() {
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "crackit=info".into());
    tracing_subscriber::registry()
        .with(env_filter)
        .with(tracing_subscriber::fmt::layer())
        .with(logger::CaptureLogLayer)
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(state) = app.try_state::<AppState>() {
                let stealth = state
                    .settings
                    .lock()
                    .map(|s| s.stealth.clone())
                    .unwrap_or_default();
                let restored = state
                    .coordinator
                    .ensure_hud_visible_on_relaunch(app, &stealth)
                    .unwrap_or(false);
                if restored {
                    info!("second instance suppressed; restored hidden HUD cleanly");
                    return;
                }
            }
            info!("second instance suppressed cleanly without stealing focus");
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let loaded = load_settings(app.handle());
            let profile = load_profile(app.handle());
            let chats = load_chats(app.handle());
            let local_data = app
                .path()
                .app_local_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("CrackIt"));
            logger::init_log_file(local_data.join("logs").join("crackit.log"));
            let models_dir = local_data.join("models");

            let coordinator = WindowCoordinator::default();
            if let Err(err) = coordinator.initialize_hud(app.handle(), &loaded) {
                warn!(error = %err, "HUD initialization warning");
            }

            let pipeline = Arc::new(PipelineRuntime::new(models_dir));
            pipeline.set_history(chats.active_history_messages());
            let initial_shortcuts = loaded.shortcuts.clone();
            app.manage(AppState {
                settings: Mutex::new(loaded),
                profile: Mutex::new(profile),
                chats: Mutex::new(chats),
                notepad_text: Mutex::new(String::new()),
                mcq_output: Mutex::new(ModeOutputPayload::default()),
                coding_output: Mutex::new(ModeOutputPayload::default()),
                staged_snapshot: Mutex::new(None),
                github_stats_cache: Mutex::new(None),
                available_update: Mutex::new(None),
                coordinator,
                pipeline,
                download_control: DownloadControl::default(),
                active_download: AtomicBool::new(false),
                active_update_install: AtomicBool::new(false),
                panic_generation: AtomicU64::new(0),
                #[cfg(target_os = "windows")]
                typer: WindowsKeyTyper::default(),
                #[cfg(target_os = "linux")]
                typer: LinuxKeyTyper::default(),
            });
            sync_global_shortcuts(app.handle(), &initial_shortcuts);
            let startup_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(220)).await;
                let st = startup_handle.state::<AppState>();
                let current = st.settings.lock().map(|s| s.clone()).unwrap_or_default();
                st.coordinator
                    .ensure_startup_surfaces(&startup_handle, &current);
            });
            let update_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                let st = update_handle.state::<AppState>();
                match updater::check_latest_release(
                    &st.pipeline.http_client,
                    std::time::Duration::from_secs(6),
                )
                .await
                {
                    Ok(info) if info.update_available => {
                        info!(
                            current = %info.current_version,
                            latest = %info.latest_version,
                            "new CrackIt update available on GitHub"
                        );
                        present_update_prompt(&update_handle, &st, &info);
                    }
                    Ok(_) => {}
                    Err(err) => {
                        warn!(error = %err, "startup GitHub update check skipped");
                    }
                }
            });
            info!("CrackIt HUD & Native Core active");
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let label = window.label();
                if matches!(
                    label,
                    "settings"
                        | "answer"
                        | "snipper"
                        | "onboarding"
                        | "updater"
                        | "notepad"
                        | "mcq"
                        | "coding"
                ) {
                    api.prevent_close();
                    let app = window.app_handle();
                    let state = app.state::<AppState>();
                    let stealth = state
                        .settings
                        .lock()
                        .map(|s| s.stealth.clone())
                        .unwrap_or_default();
                    let _ = state
                        .coordinator
                        .set_window_visible(app, label, false, false, &stealth);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_state,
            get_github_repo_stats,
            check_for_app_update,
            get_pending_update,
            dismiss_update_prompt,
            install_app_update,
            update_settings,
            reset_settings_to_defaults,
            restart_onboarding,
            set_provider_api_key,
            toggle_hud_visibility,
            panic_wipe_hud,
            toggle_click_through,
            set_pill_popover,
            set_pill_banner,
            open_answer_deck,
            close_answer_deck,
            toggle_answer_deck,
            focus_chat_input,
            open_snipper,
            close_snipper,
            toggle_settings_window,
            toggle_notepad_window,
            set_app_mode,
            get_mode_output,
            get_notepad_text,
            set_notepad_text,
            get_staged_snapshot,
            clear_staged_snapshot,
            is_settings_shortcut_registered,
            get_chat_switch_shortcuts_registered,
            get_registered_shortcuts_status,
            set_input_focus_unlock,
            begin_window_drag,
            complete_onboarding,
            start_listening,
            stop_listening,
            create_chat_session,
            select_chat_session,
            set_chat_prompt,
            delete_chat_session,
            clear_session_history,
            capture_and_solve,
            ask_ai_prompt,
            solve_dropped_file,
            read_dropped_text,
            list_whisper_models,
            download_whisper_model,
            pause_whisper_download,
            resume_whisper_download,
            cancel_whisper_download,
            verify_provider_key,
            get_app_logs,
            clear_app_logs,
            log_frontend_event,
            open_external_url,
            get_candidate_profile,
            save_candidate_profile,
            save_skill_prompt,
            auto_type_text,
            start_tap_type,
            pause_auto_type,
            resume_auto_type,
            cancel_auto_type,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running CrackIt");
}
