pub mod imaging;
#[cfg(target_os = "linux")]
pub mod linux;
pub mod macos;
pub mod traits;
pub mod typer_steps;
#[cfg(target_os = "windows")]
pub mod windows;

use tauri::WebviewWindow;
use traits::{StealthConfig, StealthOverlay, StealthStatus};

pub fn current_stealth_status() -> StealthStatus {
    #[cfg(target_os = "windows")]
    {
        windows::stealth::WindowsStealth.capabilities()
    }
    #[cfg(target_os = "linux")]
    {
        linux::stealth::LinuxStealth.capabilities()
    }
    #[cfg(target_os = "macos")]
    {
        macos::MacosStealth.capabilities()
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        StealthStatus::unsupported()
    }
}

pub fn apply_window_stealth(
    window: &WebviewWindow,
    config: &StealthConfig,
) -> Result<StealthStatus, String> {
    #[cfg(target_os = "windows")]
    {
        windows::stealth::WindowsStealth.apply(window, config)
    }
    #[cfg(target_os = "linux")]
    {
        linux::stealth::LinuxStealth.apply(window, config)
    }
    #[cfg(target_os = "macos")]
    {
        macos::MacosStealth.apply(window, config)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        let _ = (window, config);
        Ok(StealthStatus::unsupported())
    }
}
