pub use crate::platform::imaging::{
    encode_frame_jpeg, fit_within, frame_fingerprint, full_screen_rect, resolve_physical_rect,
    resolve_physical_rect_with_origin,
};
use crate::platform::traits::{
    CaptureRect, CapturedFrame, ScreenGrabber, swap_rb_channels_in_place,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, GetMonitorInfoW,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN,
};

#[derive(Default)]
pub struct WindowsScreenGrabber {
    pub scale_factor: f64,
    pub origin_override: Option<(i32, i32)>,
}

impl WindowsScreenGrabber {
    pub fn with_scale(scale_factor: f64) -> Self {
        Self {
            scale_factor,
            origin_override: None,
        }
    }

    pub fn with_scale_and_origin(scale_factor: f64, origin_override: Option<(i32, i32)>) -> Self {
        Self {
            scale_factor,
            origin_override,
        }
    }

    pub fn virtual_desktop_bounds() -> CaptureRect {
        unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let w = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1) as u32;
            let h = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1) as u32;
            CaptureRect {
                x,
                y,
                width: w,
                height: h,
            }
        }
    }

    /// Physical bounds of the monitor under the mouse pointer (the nearest one when the pointer
    /// is off every monitor). None when the pointer position is not available.
    pub fn cursor_monitor_bounds() -> Option<CaptureRect> {
        unsafe {
            let mut cursor = POINT::default();
            GetCursorPos(&mut cursor).ok()?;
            let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
            if monitor.is_invalid() {
                return None;
            }
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                return None;
            }
            let r = info.rcMonitor;
            Some(CaptureRect {
                x: r.left,
                y: r.top,
                width: r.right.saturating_sub(r.left).max(1) as u32,
                height: r.bottom.saturating_sub(r.top).max(1) as u32,
            })
        }
    }
}

impl ScreenGrabber for WindowsScreenGrabber {
    fn capture_screen(&self, rect: Option<CaptureRect>) -> Result<CapturedFrame, String> {
        let desktop = Self::virtual_desktop_bounds();
        let target = if rect.is_some() {
            resolve_physical_rect_with_origin(
                rect,
                desktop,
                self.origin_override,
                self.scale_factor,
            )
        } else {
            full_screen_rect(Self::cursor_monitor_bounds(), desktop)
        };
        let width = target.width as i32;
        let height = target.height as i32;

        unsafe {
            let screen_dc = GetDC(None);
            if screen_dc.is_invalid() {
                return Err("GetDC(NULL) failed".to_string());
            }
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            if mem_dc.is_invalid() {
                let _ = ReleaseDC(None, screen_dc);
                return Err("CreateCompatibleDC failed".to_string());
            }
            let bitmap = CreateCompatibleBitmap(screen_dc, width, height);
            if bitmap.is_invalid() {
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(None, screen_dc);
                return Err("CreateCompatibleBitmap failed".to_string());
            }

            let old_obj = SelectObject(mem_dc, bitmap.into());
            let blt_res = BitBlt(
                mem_dc,
                0,
                0,
                width,
                height,
                Some(screen_dc),
                target.x,
                target.y,
                SRCCOPY,
            );

            let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];
            let mut bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height, // Top-down scanlines
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let scanlines = GetDIBits(
                mem_dc,
                bitmap,
                0,
                target.height,
                Some(pixels.as_mut_ptr().cast()),
                &mut bi,
                DIB_RGB_COLORS,
            );

            let _ = SelectObject(mem_dc, old_obj);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);

            if blt_res.is_err() || scanlines == 0 {
                return Err("BitBlt/GetDIBits screen capture failed".to_string());
            }

            // Convert Win32 BGRA pixels to standard RGBA order with opaque alpha.
            swap_rb_channels_in_place(&mut pixels);
            for px in pixels.as_chunks_mut::<4>().0 {
                px[3] = 255;
            }

            Ok(CapturedFrame {
                width: target.width,
                height: target.height,
                scale_factor: self.scale_factor,
                rgba: pixels,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_physical_rect_scales_hidpi_and_clamps_to_desktop() {
        let desktop = CaptureRect {
            x: 0,
            y: 0,
            width: 3840,
            height: 2160,
        };
        let logical = CaptureRect {
            x: 100,
            y: 200,
            width: 800,
            height: 600,
        };
        let scaled = resolve_physical_rect(Some(logical), desktop, 1.5);
        assert_eq!(
            scaled,
            CaptureRect {
                x: 150,
                y: 300,
                width: 1200,
                height: 900,
            }
        );

        let overflowing = CaptureRect {
            x: 3600,
            y: 2000,
            width: 900,
            height: 900,
        };
        let clamped = resolve_physical_rect(Some(overflowing), desktop, 1.0);
        assert_eq!(clamped.x, 3600);
        assert_eq!(clamped.width, 240);
        assert_eq!(clamped.height, 160);
    }

    #[test]
    fn resolve_physical_rect_with_monitor_origin_maps_secondary_display() {
        let desktop = CaptureRect {
            x: -1920,
            y: 0,
            width: 3840,
            height: 1080,
        };
        let logical = CaptureRect {
            x: 100,
            y: 50,
            width: 400,
            height: 300,
        };
        let mapped = resolve_physical_rect_with_origin(Some(logical), desktop, Some((0, 0)), 1.0);
        assert_eq!(
            mapped,
            CaptureRect {
                x: 100,
                y: 50,
                width: 400,
                height: 300,
            }
        );

        // Overhanging left/top selection trims cropped pixels rather than shifting the rectangle right/down.
        let clipped = resolve_physical_rect_with_origin(
            Some(CaptureRect {
                x: -150,
                y: -20,
                width: 250,
                height: 120,
            }),
            CaptureRect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            Some((0, 0)),
            1.0,
        );
        assert_eq!(
            clipped,
            CaptureRect {
                x: 0,
                y: 0,
                width: 100,
                height: 100,
            }
        );
    }

    fn rect(x: i32, y: i32, width: u32, height: u32) -> CaptureRect {
        CaptureRect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn full_screen_capture_takes_one_monitor_not_the_whole_desktop() {
        // Two 1920x1080 monitors, the second one left of the primary.
        let desktop = rect(-1920, 0, 3840, 1080);
        let left_monitor = rect(-1920, 0, 1920, 1080);
        assert_eq!(full_screen_rect(Some(left_monitor), desktop), left_monitor);
        // No pointer position: fall back to the whole desktop, as before.
        assert_eq!(full_screen_rect(None, desktop), desktop);
        // A monitor rect that is partly outside the desktop is clipped to it.
        assert_eq!(
            full_screen_rect(Some(rect(1000, -100, 1920, 1280)), rect(0, 0, 1920, 1080)),
            rect(1000, 0, 920, 1080)
        );
        // A monitor rect outside the desktop is not used.
        assert_eq!(
            full_screen_rect(Some(rect(5000, 0, 1920, 1080)), desktop),
            desktop
        );
    }

    #[test]
    fn size_cap_limits_both_sides_and_keeps_the_aspect_ratio() {
        assert_eq!(fit_within(3840, 1080, 1600), (1600, 450));
        // Portrait monitor: before, nothing was scaled because only the width was checked.
        assert_eq!(fit_within(1080, 1920, 1600), (900, 1600));
        // Two monitors on top of each other.
        assert_eq!(fit_within(1920, 2160, 1600), (1422, 1600));
        assert_eq!(fit_within(800, 600, 1600), (800, 600));
        assert_eq!(fit_within(20_000, 1, 1600), (1600, 1));
    }

    #[test]
    fn encoded_jpeg_fits_inside_the_size_cap() {
        use image::GenericImageView;
        let encoded_size = |width: u32, height: u32| {
            let frame = CapturedFrame {
                width,
                height,
                scale_factor: 1.0,
                rgba: vec![128; (width * height * 4) as usize],
            };
            let jpeg = encode_frame_jpeg(&frame, 120, 84).expect("encode");
            image::load_from_memory(&jpeg).expect("decode").dimensions()
        };
        assert_eq!(encoded_size(60, 240), (30, 120));
        assert_eq!(encoded_size(240, 60), (120, 30));
        assert_eq!(encoded_size(50, 40), (50, 40));
    }

    #[test]
    fn frame_fingerprint_changes_when_pixel_buffer_changes() {
        let a = vec![12u8; 4096];
        let mut b = a.clone();
        b[1024] = 99;
        assert_ne!(frame_fingerprint(&a), frame_fingerprint(&b));
    }
}
