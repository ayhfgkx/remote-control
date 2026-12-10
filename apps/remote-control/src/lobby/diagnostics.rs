//! Bounded white-screen diagnostics; never records UI text or framebuffer contents.
use std::sync::{atomic::{AtomicU32, AtomicU8, Ordering}, mpsc};
use std::time::Duration;

static STAGE: AtomicU8 = AtomicU8::new(0);
static FRAMES: AtomicU32 = AtomicU32::new(0);
static EVENTS: AtomicU32 = AtomicU32::new(0);
static BG_FRAMES: AtomicU32 = AtomicU32::new(0);

fn name(stage: u8) -> &'static str {
    match stage {
        0 => "backend startup", 1 => "event loop creation", 2 => "window creation",
        3 => "window styling", 4 => "D3D11 device creation", 5 => "swap chain creation",
        6 => "shader compilation", 7 => "GPU pipeline creation", 8 => "egui/platform initialization",
        9 => "app/font initialization", 10 => "resize", 11 => "egui layout",
        12 => "tessellation", 13 => "texture upload and draw", 14 => "Present",
        15 => "idle after paint", 16 => "show window", 17 => "event loop running",
        18 => "background draw", 19 => "background Present",
        _ => "unknown",
    }
}

pub fn stage(stage: u8) {
    STAGE.store(stage, Ordering::Relaxed);
    if stage < 10 || (stage <= 17 && FRAMES.load(Ordering::Relaxed) <= 3) {
        crate::log!("lobby-diag: stage={}: {}", stage, name(stage));
    }
}

pub fn frame() -> u32 { FRAMES.fetch_add(1, Ordering::Relaxed) + 1 }
pub fn event() { EVENTS.fetch_add(1, Ordering::Relaxed); }
pub fn paint_attempts() -> u32 { FRAMES.load(Ordering::Relaxed) }
pub fn bg_frame() -> u32 { BG_FRAMES.fetch_add(1, Ordering::Relaxed) + 1 }
pub fn bg_idle() { STAGE.store(15, Ordering::Relaxed); }

// Dropping the sender stops the observer, including on initialization failure.
pub struct Observer { _stop: mpsc::Sender<()> }

pub fn start() -> Observer {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION};
    crate::log!("lobby-diag: white-screen diagnostic build 20261210-1; SM_REMOTESESSION={} (does not detect all remote tools)", unsafe { GetSystemMetrics(SM_REMOTESESSION) });
    let (tx, rx) = mpsc::channel();
    if let Err(e) = std::thread::Builder::new().name("lobby-diagnostics".into()).spawn(move || {
        for tick in 1..=12 {
            match rx.recv_timeout(Duration::from_secs(5)) {
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    let s = STAGE.load(Ordering::Relaxed);
                    crate::log!("lobby-diag: heartbeat t={}s stage={}: {} paint_attempts={} background_attempts={} window_events={} (unchanged idle counts can be normal)", tick * 5, s, name(s), FRAMES.load(Ordering::Relaxed), BG_FRAMES.load(Ordering::Relaxed), EVENTS.load(Ordering::Relaxed));
                }
                _ => return,
            }
        }
        crate::log!("lobby-diag: periodic observation finished after 60s");
    }) {
        crate::log!("lobby-diag: observer could not start: {e}");
    }
    Observer { _stop: tx }
}
