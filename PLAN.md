# Typewriter — build plan / module contract

Native Linux typewriter app in Rust + GPUI 0.2.2. A sheet of paper feeds up out of a realistic
typewriter head (platen, knobs, paper bail, return lever, ribbon, type guide; **no keys**) at the
bottom of the window. The printing point is fixed at the centre; the carriage + paper move left
as you type, and up on carriage return.

| Module | Owner | Responsibility |
|---|---|---|
| `src/app.rs`, `src/main.rs` | main | state, key handling, animation, paper + ink rendering, composition, autosave |
| `src/doc.rs`, `src/storage.rs`, `src/settings.rs` | data | page model, .md files in ~/Documents/typewriter, settings persistence |
| `src/sound.rs`, `assets/sounds/` | sound | real recorded typewriter samples (permissive licence, credited) |
| `src/fonts.rs`, `assets/fonts/` | fonts | several bundled typewriter fonts (OFL/Apache) |
| `src/machine.rs` | machine | realistic typewriter head drawn with GPUI divs/gradients/shadows |
| `src/toolbar.rs` | toolbar | Alt-toggled toolbar: File (New/Open list/Save/Reveal), Settings, mute toggle |
| `assets/icon*`, `packaging/`, `run.sh`, `install.sh` | packaging | app icon (SVG + PNGs), .desktop, scripts |

Rules: only edit files you own. Public signatures in the stubs are the contract — keep them
(adding private helpers or extra pub items is fine). `cargo check` must pass for your files.
