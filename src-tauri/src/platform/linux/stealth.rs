use crate::platform::traits::{StealthConfig, StealthOverlay, StealthStatus};
use tauri::WebviewWindow;

/// Linux desktop overlay handler (always-on-top + click-through; OS capture exclusion unavailable on X11/Wayland).
#[derive(Default)]
pub struct LinuxStealth;

impl StealthOverlay for LinuxStealth {
    fn capabilities(&self) -> StealthStatus {
        StealthStatus {
            capture_excluded: false,
            non_activating: false,
            layered_stripped: false,
            summary: "Linux HUD · Always-on-top overlay (OS screen-share hiding is Windows-only)"
                .to_string(),
        }
    }

    fn apply(
        &self,
        window: &WebviewWindow,
        config: &StealthConfig,
    ) -> Result<StealthStatus, String> {
        let _ = window.set_always_on_top(true);
        let _ = window.set_ignore_cursor_events(config.click_through);
        Ok(self.capabilities())
    }
}
