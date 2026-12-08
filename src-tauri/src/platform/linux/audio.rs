use crate::platform::traits::{AudioCapture, AudioChunk, AudioSourceKind};
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use tokio::sync::mpsc::UnboundedSender;
use tracing::{info, warn};

const TARGET_SAMPLE_RATE: u32 = 16_000;
const CHUNK_SAMPLES: usize = 512;

/// Converts raw little-endian signed 16-bit PCM bytes into normalized mono `f32` samples.
pub fn s16le_bytes_to_f32(raw: &[u8]) -> Vec<f32> {
    raw.as_chunks::<2>()
        .0
        .iter()
        .map(|&[lo, hi]| {
            let sample = i16::from_le_bytes([lo, hi]);
            (f32::from(sample) / 32768.0).clamp(-1.0, 1.0)
        })
        .collect()
}

struct RunningWorkers {
    stop: Arc<AtomicBool>,
    children: Arc<Mutex<Vec<Child>>>,
    handles: Vec<JoinHandle<()>>,
}

/// Linux PulseAudio / PipeWire-Pulse dual-channel capture (`parec` mic + default sink `.monitor` loopback).
pub struct LinuxAudioCapture {
    tx: UnboundedSender<AudioChunk>,
    err_tx: Option<UnboundedSender<(AudioSourceKind, String)>>,
    workers: Mutex<Option<RunningWorkers>>,
}

impl LinuxAudioCapture {
    pub fn with_error_channel(
        tx: UnboundedSender<AudioChunk>,
        err_tx: UnboundedSender<(AudioSourceKind, String)>,
    ) -> Self {
        Self {
            tx,
            err_tx: Some(err_tx),
            workers: Mutex::new(None),
        }
    }

    fn resolve_loopback_device() -> String {
        if let Ok(out) = Command::new("pactl").args(["get-default-sink"]).output()
            && out.status.success()
        {
            let sink = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !sink.is_empty() {
                return format!("{sink}.monitor");
            }
        }
        "@DEFAULT_MONITOR@".to_string()
    }

    fn spawn_stream(
        source: AudioSourceKind,
        tx: UnboundedSender<AudioChunk>,
        err_tx: Option<UnboundedSender<(AudioSourceKind, String)>>,
        stop: Arc<AtomicBool>,
        children: Arc<Mutex<Vec<Child>>>,
    ) -> JoinHandle<()> {
        thread::spawn(move || {
            let mut cmd = Command::new("parec");
            if source == AudioSourceKind::Loopback {
                cmd.arg("-d").arg(Self::resolve_loopback_device());
            }
            cmd.args([
                "--format=s16le",
                "--rate=16000",
                "--channels=1",
                "--latency-msec=40",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(err) => {
                    let msg = format!(
                        "Failed starting `parec` ({err}). Install `pulseaudio-utils` or `pipewire-pulse`."
                    );
                    warn!(?source, error = %msg, "linux audio capture failed to start");
                    if let Some(etx) = &err_tx {
                        let _ = etx.send((source, msg));
                    }
                    return;
                }
            };

            let Some(mut stdout) = child.stdout.take() else {
                let _ = child.kill();
                return;
            };
            let stderr_pipe = child.stderr.take();

            if let Ok(mut list) = children.lock() {
                list.push(child);
            }

            info!(?source, "linux parec audio stream active");
            let mut buf = vec![0u8; CHUNK_SAMPLES * 2];
            while !stop.load(Ordering::Acquire) {
                match stdout.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let even = n - (n % 2);
                        if even == 0 {
                            continue;
                        }
                        let samples = s16le_bytes_to_f32(&buf[..even]);
                        if tx
                            .send(AudioChunk {
                                source,
                                sample_rate: TARGET_SAMPLE_RATE,
                                samples,
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                    Err(err) => {
                        if !stop.load(Ordering::Acquire) {
                            warn!(?source, error = %err, "linux audio read error");
                            if let Some(etx) = &err_tx {
                                let msg = format!("Audio stream read failed: {err}");
                                let _ = etx.send((source, msg));
                            }
                        }
                        break;
                    }
                }
            }

            if !stop.load(Ordering::Acquire)
                && let Some(mut err_pipe) = stderr_pipe
            {
                let mut err_text = String::new();
                let _ = err_pipe.read_to_string(&mut err_text);
                let trimmed = err_text.trim();
                if !trimmed.is_empty()
                    && let Some(etx) = &err_tx
                {
                    let _ = etx.send((source, format!("parec exited: {trimmed}")));
                }
            }
        })
    }
}

impl AudioCapture for LinuxAudioCapture {
    fn start(&self, enable_mic: bool, enable_loopback: bool) -> Result<(), String> {
        self.stop()?;
        if !enable_mic && !enable_loopback {
            return Ok(());
        }

        let stop = Arc::new(AtomicBool::new(false));
        let children = Arc::new(Mutex::new(Vec::new()));
        let mut handles = Vec::new();

        if enable_mic {
            handles.push(Self::spawn_stream(
                AudioSourceKind::Microphone,
                self.tx.clone(),
                self.err_tx.clone(),
                Arc::clone(&stop),
                Arc::clone(&children),
            ));
        }
        if enable_loopback {
            handles.push(Self::spawn_stream(
                AudioSourceKind::Loopback,
                self.tx.clone(),
                self.err_tx.clone(),
                Arc::clone(&stop),
                Arc::clone(&children),
            ));
        }

        if let Ok(mut guard) = self.workers.lock() {
            *guard = Some(RunningWorkers {
                stop,
                children,
                handles,
            });
        }
        Ok(())
    }

    fn stop(&self) -> Result<(), String> {
        let taken = self
            .workers
            .lock()
            .map_err(|_| "linux audio worker lock poisoned".to_string())?
            .take();

        if let Some(workers) = taken {
            workers.stop.store(true, Ordering::Release);
            if let Ok(mut children) = workers.children.lock() {
                for child in children.iter_mut() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
            for handle in workers.handles {
                let _ = handle.join();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s16le_bytes_to_f32_normalizes_bounds() {
        let raw = [0x00, 0x00, 0xFF, 0x7F, 0x00, 0x80];
        let out = s16le_bytes_to_f32(&raw);
        assert_eq!(out.len(), 3);
        assert!(out[0].abs() < 1e-6);
        assert!((out[1] - (32767.0 / 32768.0)).abs() < 1e-5);
        assert!((out[2] + 1.0).abs() < 1e-6);
    }
}
