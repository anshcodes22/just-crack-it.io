use crate::platform::traits::{KeyTyper, TyperOptions};
use crate::platform::typer_steps::{TyperStep, build_typer_steps};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LinuxTyperBackend {
    Wtype,
    Xdotool,
}

#[derive(Clone, Default)]
pub struct LinuxKeyTyper {
    cancel_flag: Arc<AtomicBool>,
    paused_flag: Arc<AtomicBool>,
    active_flag: Arc<AtomicBool>,
    skip_countdown_flag: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
}

impl LinuxKeyTyper {
    pub fn is_active(&self) -> bool {
        self.active_flag.load(Ordering::Acquire)
    }

    pub fn is_paused(&self) -> bool {
        self.paused_flag.load(Ordering::Acquire)
    }

    pub fn is_aborted(&self) -> bool {
        self.cancel_flag.load(Ordering::Acquire)
    }

    pub fn current_generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    pub fn reset(&self) -> u64 {
        let next_gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.cancel_flag.store(false, Ordering::SeqCst);
        self.paused_flag.store(false, Ordering::SeqCst);
        self.skip_countdown_flag.store(false, Ordering::SeqCst);
        self.active_flag.store(true, Ordering::SeqCst);
        next_gen
    }

    pub fn finish_if_gen(&self, expected_gen: u64) {
        if self.generation.load(Ordering::Acquire) == expected_gen {
            self.active_flag.store(false, Ordering::SeqCst);
            self.paused_flag.store(false, Ordering::SeqCst);
            self.skip_countdown_flag.store(false, Ordering::SeqCst);
        }
    }

    pub fn pause(&self) {
        if self.active_flag.load(Ordering::Acquire) {
            self.paused_flag.store(true, Ordering::SeqCst);
        }
    }

    pub fn resume(&self) {
        self.paused_flag.store(false, Ordering::SeqCst);
    }

    pub fn skip_countdown(&self) {
        self.skip_countdown_flag.store(true, Ordering::SeqCst);
    }

    pub fn should_skip_countdown(&self) -> bool {
        self.skip_countdown_flag.load(Ordering::Acquire)
    }

    fn command_available(bin: &str) -> bool {
        Command::new("which")
            .arg(bin)
            .output()
            .is_ok_and(|o| o.status.success())
    }

    fn detect_backend() -> Result<LinuxTyperBackend, String> {
        let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
        if is_wayland && Self::command_available("wtype") {
            return Ok(LinuxTyperBackend::Wtype);
        }
        if Self::command_available("xdotool") {
            return Ok(LinuxTyperBackend::Xdotool);
        }
        if Self::command_available("wtype") {
            return Ok(LinuxTyperBackend::Wtype);
        }
        let msg = "Auto-Type on Linux requires `xdotool` (X11) or `wtype` (wlroots Wayland). Install via ./scripts/setup-linux.sh, or use Copy.";
        Err(msg.to_string())
    }

    fn send_step(backend: LinuxTyperBackend, step: &TyperStep) -> Result<(), String> {
        match (backend, step) {
            (LinuxTyperBackend::Xdotool, TyperStep::Char('\t')) => {
                Self::run_cmd("xdotool", &["key", "Tab"])
            }
            (LinuxTyperBackend::Xdotool, TyperStep::Char(ch)) => {
                let s = ch.to_string();
                Self::run_cmd(
                    "xdotool",
                    &["type", "--clearmodifiers", "--delay", "0", "--", &s],
                )
            }
            (LinuxTyperBackend::Xdotool, TyperStep::Newline { indent }) => {
                Self::run_cmd("xdotool", &["key", "Return"])?;
                if !indent.is_empty() {
                    Self::run_cmd(
                        "xdotool",
                        &["type", "--clearmodifiers", "--delay", "0", "--", indent],
                    )?;
                }
                Ok(())
            }
            (LinuxTyperBackend::Wtype, TyperStep::Char('\t')) => {
                Self::run_cmd("wtype", &["-k", "Tab"])
            }
            (LinuxTyperBackend::Wtype, TyperStep::Char(ch)) => {
                let s = ch.to_string();
                Self::run_cmd("wtype", &["--", &s])
            }
            (LinuxTyperBackend::Wtype, TyperStep::Newline { indent }) => {
                Self::run_cmd("wtype", &["-k", "Return"])?;
                if !indent.is_empty() {
                    Self::run_cmd("wtype", &["--", indent])?;
                }
                Ok(())
            }
        }
    }

    fn run_cmd(bin: &str, args: &[&str]) -> Result<(), String> {
        let out = Command::new(bin)
            .args(args)
            .output()
            .map_err(|e| format!("{bin} failed: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("{bin} rejected keystroke: {}", err.trim()));
        }
        Ok(())
    }

    pub fn type_armed_with_gen<F>(
        &self,
        text: &str,
        options: &TyperOptions,
        expected_gen: u64,
        mut on_progress: F,
    ) -> Result<(), String>
    where
        F: FnMut(&'static str, usize, usize),
    {
        let backend = match Self::detect_backend() {
            Ok(b) => b,
            Err(err) => {
                self.finish_if_gen(expected_gen);
                return Err(err);
            }
        };

        let steps = build_typer_steps(text);
        let total = steps.len();
        if total == 0 {
            self.finish_if_gen(expected_gen);
            return Err("Code snippet is empty — nothing to auto-type.".to_string());
        }

        let wpm = options.wpm.clamp(30, 220) as u64;
        let base_delay_ms = (60_000 / (wpm * 5)).max(8);

        on_progress("typing", 0, total);
        for (idx, step) in steps.iter().enumerate() {
            if self.current_generation() != expected_gen || self.is_aborted() {
                self.finish_if_gen(expected_gen);
                if self.current_generation() == expected_gen {
                    on_progress("cancelled", idx, total);
                }
                return Err("Auto-typing stopped".to_string());
            }

            if self.paused_flag.load(Ordering::Acquire) {
                on_progress("paused", idx, total);
                while self.paused_flag.load(Ordering::Acquire) {
                    if self.current_generation() != expected_gen || self.is_aborted() {
                        self.finish_if_gen(expected_gen);
                        if self.current_generation() == expected_gen {
                            on_progress("cancelled", idx, total);
                        }
                        return Err("Auto-typing stopped".to_string());
                    }
                    thread::sleep(Duration::from_millis(40));
                }
                on_progress("typing", idx, total);
            }

            if let Err(err) = Self::send_step(backend, step) {
                self.finish_if_gen(expected_gen);
                if self.current_generation() == expected_gen {
                    on_progress("cancelled", idx, total);
                }
                return Err(err);
            }
            on_progress("typing", idx + 1, total);

            match step {
                TyperStep::Newline { .. } => {
                    thread::sleep(Duration::from_millis(base_delay_ms * 2));
                }
                TyperStep::Char(ch) => {
                    let jitter = ((idx as u64 * 17 + u64::from(*ch as u32)) % 25) as i64 - 10;
                    let delay = (base_delay_ms as i64 + jitter).max(6) as u64;
                    thread::sleep(Duration::from_millis(delay));
                }
            }
        }

        self.finish_if_gen(expected_gen);
        on_progress("done", total, total);
        Ok(())
    }
}

impl KeyTyper for LinuxKeyTyper {
    fn type_text(&self, text: &str, options: &TyperOptions) -> Result<(), String> {
        let expected_gen = self.reset();
        self.type_armed_with_gen(text, options, expected_gen, |_, _, _| {})
    }

    fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        self.paused_flag.store(false, Ordering::SeqCst);
        self.skip_countdown_flag.store(false, Ordering::SeqCst);
        self.active_flag.store(false, Ordering::SeqCst);
    }
}
