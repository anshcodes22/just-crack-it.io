use crate::platform::imaging::resolve_physical_rect_with_origin;
use crate::platform::traits::{CaptureRect, CapturedFrame, ScreenGrabber};
use image::imageops;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_CAPTURE_ID: AtomicU64 = AtomicU64::new(1);

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Linux screen capture supporting Wayland (`grim`, `gnome-screenshot`, `spectacle`) and X11 (`gnome-screenshot`, `scrot`, `import`).
#[derive(Default)]
pub struct LinuxScreenGrabber {
    pub scale_factor: f64,
    pub origin_override: Option<(i32, i32)>,
}

impl LinuxScreenGrabber {
    pub fn with_scale_and_origin(scale_factor: f64, origin_override: Option<(i32, i32)>) -> Self {
        Self {
            scale_factor,
            origin_override,
        }
    }

    fn capture_desktop_png(path: &Path) -> Result<(), String> {
        let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
        let path_str = path.to_string_lossy().into_owned();

        let candidates: Vec<(&str, Vec<String>)> = if is_wayland {
            vec![
                ("grim", vec![path_str.clone()]),
                ("gnome-screenshot", vec!["-f".into(), path_str.clone()]),
                (
                    "spectacle",
                    vec!["-b".into(), "-n".into(), "-o".into(), path_str.clone()],
                ),
                ("scrot", vec![path_str.clone()]),
                (
                    "import",
                    vec!["-window".into(), "root".into(), path_str.clone()],
                ),
            ]
        } else {
            vec![
                ("gnome-screenshot", vec!["-f".into(), path_str.clone()]),
                ("scrot", vec![path_str.clone()]),
                (
                    "import",
                    vec!["-window".into(), "root".into(), path_str.clone()],
                ),
                (
                    "spectacle",
                    vec!["-b".into(), "-n".into(), "-o".into(), path_str.clone()],
                ),
                ("grim", vec![path_str.clone()]),
            ]
        };

        let mut last_err: Option<String> = None;
        for (bin, args) in candidates {
            match Command::new(bin).args(&args).output() {
                Ok(out) if out.status.success() && path.is_file() => return Ok(()),
                Ok(out) => {
                    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    last_err = Some(if stderr.is_empty() {
                        format!("{bin} exited with status {}", out.status)
                    } else {
                        format!("{bin}: {stderr}")
                    });
                }
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
                Err(err) => last_err = Some(format!("{bin}: {err}")),
            }
        }

        Err(last_err.unwrap_or_else(|| {
            "No Linux screenshot utility found. Install `gnome-screenshot` (X11/GNOME), `grim` (wlroots Wayland), or `scrot` via ./scripts/setup-linux.sh."
                .to_string()
        }))
    }
}

impl ScreenGrabber for LinuxScreenGrabber {
    fn capture_screen(&self, rect: Option<CaptureRect>) -> Result<CapturedFrame, String> {
        let seq = NEXT_CAPTURE_ID.fetch_add(1, Ordering::Relaxed);
        let tmp_path = std::env::temp_dir().join(format!(
            "opencluely-cap-{}-{seq}.png",
            std::process::id()
        ));
        let _guard = TempFileGuard(tmp_path.clone());

        Self::capture_desktop_png(&tmp_path)?;

        let rgba = image::open(&tmp_path)
            .map_err(|e| format!("Failed decoding Linux screenshot: {e}"))?
            .to_rgba8();

        let full_w = rgba.width().max(1);
        let full_h = rgba.height().max(1);
        let desktop = CaptureRect {
            x: 0,
            y: 0,
            width: full_w,
            height: full_h,
        };

        let cropped = if rect.is_some() {
            let target = resolve_physical_rect_with_origin(
                rect,
                desktop,
                self.origin_override,
                self.scale_factor,
            );
            imageops::crop_imm(
                &rgba,
                target.x.max(0) as u32,
                target.y.max(0) as u32,
                target.width,
                target.height,
            )
            .to_image()
        } else {
            rgba
        };

        let width = cropped.width().max(1);
        let height = cropped.height().max(1);
        Ok(CapturedFrame {
            width,
            height,
            scale_factor: self.scale_factor,
            rgba: cropped.into_raw(),
        })
    }
}
