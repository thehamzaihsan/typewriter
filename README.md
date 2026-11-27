# Typewriter

![icon](assets/icons/hicolor/128x128/apps/dev.typewriter.Typewriter.png)

A native Linux typewriter for distraction-free writing, built in Rust with
[GPUI](https://www.gpui.rs/). A sheet of paper feeds out of a realistic typewriter
head at the bottom of the window. You type at a fixed printing point while the
carriage and paper move under it.

## Features

- Fixed printing point with a moving carriage. The paper slides left as you type
  and feeds up on carriage return.
- Real recorded typewriter sounds for keystrokes, carriage return and the margin bell.
- Bundled typewriter fonts.
- Toolbar toggled with Alt, with a File menu (new, open, save, reveal) and Settings.
- Backspace modes: **Off**, **Move back** (like a real machine) or **Erase**.
- Mute toggle.
- Margin bell near the end of the line.
- Live typing speed: a large WPM figure in the top-left corner (Settings → Typing speed to hide it).
- Export as it looks on screen (File → Export, or Ctrl+E for PDF): PDF, PNG or SVG with the chosen font, paper colour and grain, uneven ink and overstrikes, split into letter-size pages. Files go to `~/Documents/typewriter/exports/`. PDF/PNG use `rsvg-convert` (librsvg).
- Documents are saved as Markdown (`.md`) in `~/Documents/typewriter`. Autosave is optional (Settings → Autosave, off by default); with it off, closing the window, quitting, starting a new sheet or opening another file with unsaved changes asks **Save / Don't Save / Cancel**.

## Keyboard shortcuts

| Key | Action |
|---|---|
| Alt | Show or hide the toolbar |
| Ctrl+N | New document |
| Ctrl+S | Save |
| Ctrl+E | Export as PDF |
| Ctrl+M | Mute / unmute |
| Ctrl+O | Open the File menu |
| Ctrl+Q | Quit |
| Enter | Carriage return |
| Up / Down | Turn the platen (feed the paper) |
| Tab | Tab |
| Esc | Close menus |

## Building

You need a recent Rust toolchain (edition 2024) and the system libraries GPUI uses.
On Arch / CachyOS:

```sh
sudo pacman -S --needed rust base-devel vulkan-icd-loader libxkbcommon wayland alsa-lib
# plus the Vulkan driver for your GPU, e.g. one of:
sudo pacman -S vulkan-radeon      # AMD
sudo pacman -S vulkan-intel       # Intel
sudo pacman -S nvidia-utils       # NVIDIA
```

Run from the source tree:

```sh
./run.sh
```

Install for the current user (binary in `~/.local/bin`, plus icon and desktop entry):

```sh
./install.sh
./install.sh --uninstall   # remove it again (your documents are kept)
```

## Credits

- Fonts and their licences: [assets/fonts/README.md](assets/fonts/README.md)
- Sound recordings and their licences: [assets/sounds/CREDITS.md](assets/sounds/CREDITS.md)
