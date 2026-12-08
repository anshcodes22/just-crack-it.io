<div align="center">

# CrackIt

**The invisible, 100% local-first AI desktop copilot by AnshCodes.**

Built in **Tauri v2, Rust, and Svelte 5** for **Windows 10/11 (x64)** and **Linux Ubuntu (x64)**. Lightweight, hidden from screen-share tools on Windows, hears both mic and speaker audio offline via Whisper, reads your screen in milliseconds, moves clean code into a dedicated Code Sidebar, and types solutions smoothly into your editor.

<p>
  <a href="https://github.com/anshcodes22/just-crack-it.io/stargazers"><img src="https://img.shields.io/github/stars/anshcodes22/just-crack-it.io?style=for-the-badge&color=141517&labelColor=000000" alt="GitHub Stars" /></a>
  <a href="https://github.com/anshcodes22/just-crack-it.io/releases/latest"><img src="https://img.shields.io/github/v/release/anshcodes22/just-crack-it.io?style=for-the-badge&label=Latest&color=141517&labelColor=000000" alt="Latest release" /></a>
  <a href="https://github.com/anshcodes22/just-crack-it.io/releases"><img src="https://img.shields.io/github/downloads/anshcodes22/just-crack-it.io/total?style=for-the-badge&color=141517&labelColor=000000" alt="Total Downloads" /></a>
  <img src="https://img.shields.io/badge/License-MIT-141517?style=for-the-badge&labelColor=000000" alt="MIT License" />
  <img src="https://img.shields.io/badge/Platforms-Windows%20%7C%20Ubuntu-141517?style=for-the-badge&labelColor=000000" alt="Platforms Windows and Ubuntu" />
</p>

<a href="#download"><b>Download</b></a> &nbsp;|&nbsp;
<a href="#core-highlights"><b>Features</b></a> &nbsp;|&nbsp;
<a href="#keyboard-shortcuts"><b>Shortcuts</b></a> &nbsp;|&nbsp;
<a href="#build-from-source-windows--linux-ubuntu"><b>Build From Source</b></a> &nbsp;|&nbsp;
<a href="https://github.com/anshcodes22"><b>@AnshCodes</b></a>

</div>

---

## Core Highlights

- **Invisible on Screen Share & Focus-Safe:** Hides from Zoom, Teams, Meet, Discord, and OBS on Windows (`WDA_EXCLUDEFROMCAPTURE` + `WS_EX_NOACTIVATE`). Toolbar and answer buttons avoid stealing keyboard focus.
- **Offline Dual Audio Input:** Captures both your microphone and computer speaker audio together on Windows and Ubuntu (`parec`). Built-in Whisper voice models (`Base`, `Small`, `Large v3 Turbo`) run locally on CPU with Pause/Resume/Cancel download controls.
- **Full Screen Snap & Multi-Monitor Region Snip:** Snap your whole monitor (`Ctrl+Shift+S`) or drag a box over a specific area (`Ctrl+Shift+A`). Local OCR extracts problem text rapidly before falling back to vision for diagrams.
- **Clean Code Sidebar & Auto-Type:** Moves code blocks out of prose into a right-hand Code Sidebar stripped of comments for quick copy or humanized Auto-Type (`Play`, `Pause`, `End`/`Esc`).
- **Saved Multi-Chat History (`< >` / `Ctrl+Shift+<` / `Ctrl+Shift+>`):** Switch between saved chats anytime without losing context, create `+ New Chat`, or delete chats individually.
- **Custom Keyboard Shortcuts & Chatbox Positioning:** Rebind any global shortcut live under **Settings -> Stealth & Keys -> Global Shortcuts**, and adjust the toolbar-to-chatbox gap.

---

## Download

| Platform | Direct Latest Installer | Notes |
| :--- | :--- | :--- |
| **Windows 10 / 11 (x64)** | [`CrackIt-setup.exe`](https://github.com/anshcodes22/just-crack-it.io/releases/latest/download/CrackIt-setup.exe) | NSIS `.exe` installer with silent WebView2 check and CrackIt Setup onboarding. |
| **Linux Ubuntu (x64)** | [`CrackIt-amd64.deb`](https://github.com/anshcodes22/just-crack-it.io/releases/latest/download/CrackIt-amd64.deb) | Install with `sudo apt install ./CrackIt-amd64.deb` and launch **CrackIt**. |

---

## Keyboard Shortcuts (Customizable in Settings)

| Action | Default Shortcut | Description |
| :--- | :--- | :--- |
| **Snap Screen** | `Ctrl + Shift + S` | Capture the whole monitor under your cursor and stream solution into active chat |
| **Snip Area** | `Ctrl + Shift + A` | Drag across any region on screen to solve |
| **Toggle Voice** | `Alt + R` | Start / stop dual mic + speaker transcription |
| **Open / Focus Chat** | `Ctrl + Shift + C` | Open the Answer & Code Sidebar window below the toolbar and focus follow-up input |
| **Switch Chat Tabs** | `Ctrl + Shift + <` / `>` | Switch between previous and next saved chat tabs |
| **Click-Through Mode** | `Alt + A` | Let mouse clicks pass through the floating Toolbar & Answer Box |
| **Show / Hide Overlay** | `Ctrl + Shift + V` | Instantly hide or restore all CrackIt windows |
| **Preferences** | `Ctrl + ,` | Open / close Preferences (`AI Models`, `Audio & Whisper`, `Skills`, `Stealth & Keys`, `Logs`, `About`) |
| **Panic Clear** | `Ctrl + Alt + Q` | Hide overlay, stop audio/typing, and wipe active session state |
| **Stop Action** | `Esc` | Abort Auto-Type immediately or cancel an active region snip |

---

## Build From Source (Windows & Linux Ubuntu)

### Setup 1: Windows 10 / 11 x64

**Prerequisites:**
- **Node.js 22+** and **npm**
- **Rust (`stable-x86_64-pc-windows-msvc`)** via [rustup.rs](https://rustup.rs)
- **Visual Studio 2022 Build Tools** (`Desktop development with C++`, Windows 10/11 SDK, CMake, Ninja)
- **LLVM (`libclang`)** for `whisper-rs-sys` bindgen (`LIBCLANG_PATH` pointing to `libclang.dll`)

```powershell
.\scripts\setup-windows.ps1          # Verify tools, install deps, run tests
.\scripts\setup-windows.ps1 -Run     # Launch desktop dev mode
.\scripts\setup-windows.ps1 -Build   # Build NSIS .exe installer
```

### Setup 2: Linux Ubuntu (22.04 / 24.04+)

```bash
chmod +x scripts/setup-linux.sh
./scripts/setup-linux.sh          # Install system + npm deps and run checks/tests
./scripts/setup-linux.sh --dev    # Setup & launch live desktop dev mode
./scripts/setup-linux.sh --build  # Setup & build .deb installer
```

> **Linux platform notes:** Dual mic + speaker loopback (`parec`), screen capture (`gnome-screenshot`/`grim`/`scrot`), local OCR (`tesseract-ocr`), Whisper (`whisper.cpp`), API keys (`~/.config/dev.crackit.app/secrets.json` `0600`), and auto-type (`xdotool`/`wtype`, with automatic clipboard fallback) are supported.

---

## License & Author

Released under the [MIT License](LICENSE).  
Built and maintained by **[@AnshCodes](https://github.com/anshcodes22)** · **[just-crack-it.io](https://github.com/anshcodes22/just-crack-it.io)**
