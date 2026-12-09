use crate::platform::traits::{StealthConfig, StealthOverlay, StealthStatus};
use tauri::WebviewWindow;

/// Linux desktop overlay handler (always-on-top, skip taskbar/window-pickers, click-through).
#[derive(Default)]
pub struct LinuxStealth;

impl StealthOverlay for LinuxStealth {
    fn capabilities(&self) -> StealthStatus {
        StealthStatus {
            capture_excluded: false,
            non_activating: false,
            layered_stripped: false,
            summary: "Linux HUD · Hidden from taskbar & window pickers (full-monitor capture depends on display server)"
                .to_string(),
        }
    }

    fn apply(
        &self,
        window: &WebviewWindow,
        config: &StealthConfig,
    ) -> Result<StealthStatus, String> {
        let _ = window.set_always_on_top(true);
        let _ = window.set_skip_taskbar(true);
        let _ = window.set_ignore_cursor_events(config.click_through);
        Ok(self.capabilities())
    }
}
