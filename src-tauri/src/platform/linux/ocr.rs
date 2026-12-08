use crate::platform::traits::{CapturedFrame, OcrEngine, OcrOutput};
use image::RgbaImage;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

static NEXT_OCR_ID: AtomicU64 = AtomicU64::new(1);

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Local Linux OCR fast-path backed by `tesseract` CLI (falls back cleanly to JPEG vision if unavailable).
#[derive(Default)]
pub struct LinuxOcrEngine;

impl OcrEngine for LinuxOcrEngine {
    fn extract_text(&self, frame: &CapturedFrame) -> Result<OcrOutput, String> {
        let started = Instant::now();
        if frame.width == 0 || frame.height == 0 || frame.rgba.is_empty() {
            return Err("empty image frame passed to OCR".to_string());
        }

        let img = RgbaImage::from_raw(frame.width, frame.height, frame.rgba.clone())
            .ok_or_else(|| "invalid RGBA frame buffer dimensions for OCR".to_string())?;

        let seq = NEXT_OCR_ID.fetch_add(1, Ordering::Relaxed);
        let tmp_path = std::env::temp_dir().join(format!(
            "opencluely-ocr-{}-{seq}.png",
            std::process::id()
        ));
        let _guard = TempFileGuard(tmp_path.clone());
        img.save(&tmp_path)
            .map_err(|e| format!("failed writing temporary OCR image: {e}"))?;

        let output = Command::new("tesseract")
            .arg(&tmp_path)
            .arg("stdout")
            .args(["-l", "eng", "--psm", "6"])
            .output()
            .map_err(|e| format!("tesseract unavailable: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("tesseract failed: {}", err.trim()));
        }

        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let line_count = text.lines().filter(|l| !l.trim().is_empty()).count();
        Ok(OcrOutput {
            text,
            elapsed_ms: started.elapsed().as_millis() as u64,
            line_count,
        })
    }
}
