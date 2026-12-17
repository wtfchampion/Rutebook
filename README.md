# Rutebook — notes that live on your desktop (Rust + Tauri 2)

**Version 1.0.0** · Created by **Champ Studio** · Developer: **wtfchampion**
GitHub: https://github.com/wtfchampion · Telegram: https://t.me/Champ_Studio

## Build
```
cargo install tauri-cli --version "^2" --locked   # once
cargo tauri dev                                   # run
cargo tauri build                                 # release exe + installer
```
Needs: Rust, Visual Studio Build Tools (C++), WebView2 (included in Win 10/11).

## Features
- Notes as bullet / checklist / numbered lists, drag to reorder, paste a list to split it into items
- Images **between the lines**: click a line, then insert / paste (Ctrl+V) / drop an image and it lands right below it
- **Voice messages** inside a note: record with the microphone or pick an existing audio file (mp3, wav, ogg, m4a, aac, flac, webm)
- Pin any note to the desktop as a widget: color, opacity, keep-on-top, tick checklist items, play voice messages on the desktop
- **12 widget themes** (Classic, Midnight, Aurora, Sunset, Ocean, Forest, Sakura, Mocha, Neon Night, Terminal, Paper, Smoked Glass) — switch in Settings, all widgets update instantly
- Copy the whole note or any single item, search, star, duplicate, light/dark app theme, start with Windows, tray icon, single instance
- Right-to-left text (Persian / Arabic) is aligned automatically

## Data
Everything is stored in your Documents folder:

```
Documents\Rutebook\
  notes.json      all notes
  settings.json   widget theme
  images\         pictures used in notes
  voices\         voice messages used in notes
```
Notes from older versions (`%APPDATA%\com.notewidgets.app`) are copied over automatically on first launch.
