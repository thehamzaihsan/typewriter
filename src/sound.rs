//! Real recorded typewriter sounds, embedded and played via rodio. OWNER: agent "sound".
//!
//! All samples are cut from CC0 recordings of a Hermes Precisa 305 by Joseph Sardin
//! (BigSoundBank); see `assets/sounds/CREDITS.md`. They are embedded with `include_bytes!`,
//! decoded once at startup into in-memory buffers, and mixed through a single output sink.

use std::io::Cursor;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use rodio::buffer::SamplesBuffer;
use rodio::{Decoder, MixerDeviceSink, Source};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sfx { Key, Space, Backspace, Bell, Return, LineFeed, Lock }

const KEYS: [&[u8]; 8] = [
    include_bytes!("../assets/sounds/key1.ogg"),
    include_bytes!("../assets/sounds/key2.ogg"),
    include_bytes!("../assets/sounds/key3.ogg"),
    include_bytes!("../assets/sounds/key4.ogg"),
    include_bytes!("../assets/sounds/key5.ogg"),
    include_bytes!("../assets/sounds/key6.ogg"),
    include_bytes!("../assets/sounds/key7.ogg"),
    include_bytes!("../assets/sounds/key8.ogg"),
];
const SPACE: &[u8] = include_bytes!("../assets/sounds/space.ogg");
const BACKSPACE: &[u8] = include_bytes!("../assets/sounds/backspace.ogg");
const BELL: &[u8] = include_bytes!("../assets/sounds/bell.ogg");
const RETURN: &[u8] = include_bytes!("../assets/sounds/return.ogg");
const LINE_FEED: &[u8] = include_bytes!("../assets/sounds/linefeed.ogg");
const LOCK: &[u8] = include_bytes!("../assets/sounds/lock.ogg");

struct Bank {
    keys: Vec<SamplesBuffer>,
    space: Option<SamplesBuffer>,
    backspace: Option<SamplesBuffer>,
    bell: Option<SamplesBuffer>,
    ret: Option<SamplesBuffer>,
    line_feed: Option<SamplesBuffer>,
    lock: Option<SamplesBuffer>,
}

pub struct Sound {
    /// `None` when no audio device could be opened: every `play` is then a no-op.
    out: Option<(MixerDeviceSink, Bank)>,
    rng: AtomicU64,
    last_key: AtomicUsize,
}

/// Decode an embedded file fully into memory. `SamplesBuffer` clones share the data (Arc).
fn decode(bytes: &'static [u8]) -> Option<SamplesBuffer> {
    let dec = Decoder::new(Cursor::new(bytes)).ok()?;
    let (channels, rate) = (dec.channels(), dec.sample_rate());
    let data: Vec<_> = dec.collect();
    (!data.is_empty()).then(|| SamplesBuffer::new(channels, rate, data))
}

impl Sound {
    /// Never panics: if no audio device, becomes silent.
    pub fn new() -> Self {
        let out = std::panic::catch_unwind(|| {
            let mut sink = rodio::DeviceSinkBuilder::open_default_sink().ok()?;
            sink.log_on_drop(false);
            let bank = Bank {
                keys: KEYS.iter().filter_map(|b| decode(b)).collect(),
                space: decode(SPACE),
                backspace: decode(BACKSPACE),
                bell: decode(BELL),
                ret: decode(RETURN),
                line_feed: decode(LINE_FEED),
                lock: decode(LOCK),
            };
            Some((sink, bank))
        })
        .ok()
        .flatten();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15)
            | 1;
        Self { out, rng: AtomicU64::new(seed), last_key: AtomicUsize::new(usize::MAX) }
    }

    /// xorshift64* → uniform f32 in [0, 1).
    fn rand(&self) -> f32 {
        let mut x = self.rng.load(Ordering::Relaxed);
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng.store(x, Ordering::Relaxed);
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 24) as f32
    }

    /// Fire-and-forget; overlapping sounds mix. `volume` 0..=1.
    pub fn play(&self, sfx: Sfx, volume: f32) {
        let Some((sink, bank)) = &self.out else { return };
        if !(volume > 0.0) {
            return;
        }
        let volume = volume.min(1.0);
        // Small random gain (±10%) and playback-rate (±3%) jitter so repeats don't sound looped.
        let gain = volume * (0.9 + 0.2 * self.rand());
        let (buf, speed) = match sfx {
            Sfx::Key => {
                let n = bank.keys.len();
                if n == 0 {
                    return;
                }
                let last = self.last_key.load(Ordering::Relaxed);
                let mut i = ((self.rand() * n as f32) as usize).min(n - 1);
                if n > 1 && i == last {
                    i = (i + 1 + ((self.rand() * (n - 1) as f32) as usize).min(n - 2)) % n;
                }
                self.last_key.store(i, Ordering::Relaxed);
                (Some(&bank.keys[i]), 0.97 + 0.06 * self.rand())
            }
            Sfx::Space => (bank.space.as_ref(), 0.98 + 0.04 * self.rand()),
            Sfx::Backspace => (bank.backspace.as_ref(), 0.97 + 0.06 * self.rand()),
            Sfx::Bell => (bank.bell.as_ref(), 1.0),
            Sfx::Return => (bank.ret.as_ref(), 0.98 + 0.04 * self.rand()),
            Sfx::LineFeed => (bank.line_feed.as_ref(), 0.98 + 0.04 * self.rand()),
            Sfx::Lock => (bank.lock.as_ref(), 0.97 + 0.06 * self.rand()),
        };
        let Some(buf) = buf else { return };
        sink.mixer().add(buf.clone().speed(speed).amplify(gain));
    }
}

impl Default for Sound {
    fn default() -> Self { Self::new() }
}
