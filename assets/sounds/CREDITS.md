# Sound credits

Every sound in this folder is cut from **real recordings** of a manual typewriter, a
**Hermes Precisa 305**. Nothing is synthesised. The recordings were made by **Joseph SARDIN** and
published on **BigSoundBank** (https://bigsoundbank.com) under **CC0 1.0 (public-domain equivalent)**.
Attribution isn't required, but we give it anyway. Thank you, Joseph.

Licence: https://creativecommons.org/publicdomain/zero/1.0/ (see also https://bigsoundbank.com/licenses.html)

| File | Source recording | Cut (source time) | Processing |
|---|---|---|---|
| `key1.ogg` | "Typewriter, Key" #2842, https://bigsoundbank.com/typewriter-key-s2842.html | 0.160 s + 0.18 s | trim, 3 ms fade-in, 60 ms fade-out, peak-normalise −3 dBFS |
| `key2.ogg` … `key8.ogg` | "Typewriter #7" #2840, https://bigsoundbank.com/typewriter-7-s2840.html | isolated strikes at 0.128, 1.467, 5.887, 8.479, 8.944, 12.855, 13.657 s (0.16 s each) | trim, 3 ms fade-in, 50 ms fade-out, peak-normalise −3 dBFS |
| `space.ogg` | "Typewriter, space" #2843, https://bigsoundbank.com/typewriter-space-s2843.html | 0.082 s + 0.31 s | trim, fade, peak-normalise −4 dBFS |
| `backspace.ogg` | "Typewriter #8" #2841, https://bigsoundbank.com/typewriter-8-s2841.html | 1.293 s + 0.15 s | pitch −250 cents, low-pass 2.8 kHz (a duller key), peak −6 dBFS |
| `bell.ogg` | "Typewriter, Bell #1" #2844, https://bigsoundbank.com/typewriter-bell-s2844.html | 0.062 s + 1.6 s | trim, 0.9 s fade-out, peak −7 dBFS |
| `return.ogg` | "Typewriter #5" #2838, https://bigsoundbank.com/typewriter-5-s2838.html | 27.235 s + 0.77 s (return lever: line-space clicks, carriage slide, stop thunk) | trim, 120 ms fade-out, peak −3 dBFS |
| `linefeed.ogg` | "Typewriter #5" #2838 (same return as above) | 27.235 s + 0.16 s (line-space ratchet clicks only) | trim, 50 ms fade-out, peak −8 dBFS |
| `lock.ogg` | "Typewriter #5" #2838 (same return as above) | 27.795 s + 0.15 s (carriage-stop thunk) | pitch −150 cents, low-pass 3.5 kHz, peak −8 dBFS |

Common processing for every file: downmix to mono, resample 48 kHz → 44.1 kHz, 40 Hz high-pass,
encode as Ogg Vorbis (`sox … -C 5`). Done with ffmpeg + SoX.

Other recordings consulted but not used: BigSoundBank #1065, #2835–#2837, #2839, #2845 (all CC0,
same author).
