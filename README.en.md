<p align="center"><a href="README.md" lang="ru">Русский</a> · <strong>English</strong></p>

<p align="center"><a href="https://raw.githubusercontent.com/Falmz/Opal/main/docs/images/opal.mp4"><img src="docs/images/banner.webp" width="100%" alt="The Opal taskbar over three wallpapers, with music, a notification and volume in the centre"></a></p>

<h1 align="center">Opal</h1>

<p align="center">A floating taskbar for Windows 11 that shows battery levels for your wireless devices.</p>

<p align="center">
  <strong><a href="https://github.com/Falmz/Opal/releases/latest/download/Opal.exe">Download Opal.exe for Windows 11 x64</a></strong> ·
  <a href="https://github.com/Falmz/Opal/releases/latest">Latest release and ZIP</a> ·
  <a href="CHANGELOG.md">Release notes</a>
  <br><a href="https://raw.githubusercontent.com/Falmz/Opal/main/docs/images/opal.mp4">Download the Opal demo</a> (MP4, 10 MB, 30 seconds, silent)
</p>

Opal is a fork of [Smooth](https://github.com/fursonek/smooth). It puts [BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor/tree/ed292953dd4254bf6f9b9908586c2084516f6d41) readings next to your open apps. Everything runs from one EXE. Match the bar, menus and icons to your wallpaper or choose your own colours.

> **Opal** is the new name for Smooth + BatteryHub. In Smooth 0.7.2, use **Settings → About → Look for a new one → See what is new → Update now**. The update keeps the existing filename. For a fresh install, download only `Opal.exe`.

[Getting started](#getting-started) · [BatteryHub](#batteryhub) · [Screen tools](#screen-tools) · [Image editor](#image-editor) · [Opal Typing](#opal-typing) · [Colours and icons](#colours-and-icons) · [Monitors](#monitors) · [Updates](#updates) · [Shortcuts](#shortcuts) · [Build](#build)

## Getting started

1. Save `Opal.exe` in a folder you can write to. If Opal or Smooth is already running, right-click the bar and choose **Quit**. Starting another copy with the same profile opens the running copy’s settings.
2. To try Opal alongside the Windows taskbar, open PowerShell in the folder containing the EXE and run `.\Opal.exe --try`. Windows keeps its usual keyboard shortcuts in this mode. Opal stays inside each monitor’s work area, clear of the Windows taskbar. This also applies when you turn off taskbar replacement in settings.
3. To replace the taskbar, quit the trial and double-click `Opal.exe`. You can run it as a standard user.

**Interface language.** Right-click the bar and open **Settings → General → Language**. If the interface is in Russian, choose **Настройки → Основные → Язык → English**. Opal supports English, Polish and Russian. **Automatic** follows your Windows preferences. Changes apply immediately, including in BatteryHub.

> The EXE is unsigned, so Windows may show a warning the first time you run it. A [Windows guide in Russian](docs/BatteryHub.ru.md) also covers setup, updates and customisation.

![Dark theme with quick settings, the home panel and Start above the bar](docs/images/dark.jpg)

## BatteryHub

<p align="center"><img src="docs/images/batteryhub.png" width="420" alt="Sample BatteryHub readings for a mouse, controller, earbuds and keyboard"></p>

The bar shows up to two readings, or one on a narrow screen. Low batteries take priority. Click the BatteryHub island to see all devices. If you have just connected a device, wake it and click **Refresh**.

- Show or hide the island under **Settings → Bar → Islands → BatteryHub**. Drag it to change its position.
- While you work, Opal checks local devices on a background thread about once a minute. Automatic checks pause when you are idle, when Opal steps aside for a game or when the shell is hidden. Turning off the island stops future checks.
- Support depends on the device and connection type. Check the [list of supported devices](https://github.com/ferloom/Wireless-Device-Battery-Monitor/blob/ed292953dd4254bf6f9b9908586c2084516f6d41/DEVICES.md).

The EXE includes the battery readers. You don’t need to install BatteryHub separately. Its standalone taskbar, history, add-ons and hardware controls are outside this integration.

To check your devices without starting another bar, run this PowerShell command to save a preview.

```powershell
.\Opal.exe --render batteryhub-live batteries.png
```

<a name="screen-tools"></a>

## Screen tools

Open **Quick Settings → Screenshot**. Choose **Region** or **Full screen** to copy a picture. Press Esc to cancel area selection.

- Turn on **Recognise text** in **Screenshot** before taking a **Region** or **Full screen** screenshot. Opal puts both the image and text on the clipboard. The receiving app chooses the paste format. If no text is found, the image is still copied. The switch is off by default and Opal remembers your choice.
- **Text from screen** copies text from a selection and keeps line breaks. Opal enlarges small print, adjusts contrast and compares results across languages. Recognition runs locally. For mixed Russian and English text, check that Windows OCR is installed for both languages.
  To read a file, run `.\Opal.exe --ocr "screenshot.png" en`. The command writes UTF-8 text to standard output and leaves the clipboard untouched. The optional last argument sets the preferred language (`ru`, `en`, `pl`). It defaults to the interface language.
- **QR code** copies the contents of a selected code. Links stay closed. **Colour picker** copies the colour of a pixel.
- **Screen recording**. Select an area and choose 20, 30, 60 or 120 FPS. Show the cursor and highlight clicks independently. Each recording starts muted unless you select computer audio or computer audio with the microphone.
  - Turn on **Highlight mouse clicks** to see separate rings even when two clicks fall between frames. Clicks on the recording toolbar and outside the selected area stay hidden. If Windows cannot deliver mouse events, Opal checks button states periodically and may miss short clicks.
  - Choose Economy, Standard, High or a manual bitrate from 1 to 100 Mbps. Auto uses hardware H.264 encoding when available. The floating controls show the active GPU or CPU encoder. Actual frame rate depends on the area size, system load and hardware.
  - **Pause** suspends video and sound. **Resume** continues in the same file. If you lose sight of the controls, choose **Screen recording** again to bring them to the monitor under the pointer. Stop to save the MP4 under **Videos → Opal**.
  - If recording stops unexpectedly, Opal tells you whether it saved the recorded part. If Opal cannot finish writing the MP4, the file may not play.
  - Choose **Trim** to set the start and end. Enter a time or use **−1** and **+1** to move one frame at a time. You can also select a slider and press <kbd>←</kbd> or <kbd>→</kbd>. The previews show the first and last frames of the selection. To keep only the last frame, drag the start slider all the way to the right.
  - **Save a copy** writes another MP4 next to the original. While saving, choose **Cancel** or press <kbd>Esc</kbd> to return to the same selection. You can also retry after an error. To reopen the editor later, run `Opal.exe --trim "path to file.mp4"`.
  - To check encoding and trimming, run `.\Opal.exe --video-check ".\Opal-video-test"` with a new folder name. Opal creates four test clips and two trimmed copies, then checks frame counts, video duration and audio tracks. The clip `test-20.mp4` demonstrates two clicks between frames. Video and audio are generated locally without capturing your desktop or microphone.

<p align="center"><img src="docs/images/screen-tools-en.png" width="390" alt="Six tools in the Screenshot menu"></p>

## Image editor

Click the screenshot in the pill or choose **Edit image** from a picture’s menu in clipboard history. The editor opens in its own Opal window without launching Paint. With clipboard history off, click the **Copied. Edit image** notification. Opal opens the screenshot directly from memory without creating a temporary file.

<p align="center"><img src="docs/images/editor-en.png" width="840" alt="Selecting a line of recognised text in the Opal image editor"></p>

Choose a tool in the left sidebar. You can adjust colour and line thickness below the image. Double-click the title to maximise the window or restore its previous size.

Use the pen or highlighter to mark details, add an arrow, rectangle, ellipse or text, or crop and rotate the picture. **Pixelate** turns a selected area into blocks. Crop out passwords and other secrets before sharing. Pixelation may leave sensitive text readable.

### Replace text in an image

Choose **Select text** (`9`). Double-click a word, or select a fragment and click **Edit text** (`F2`). Type directly on the screenshot. The whole fragment is selected at first. To change a single letter, click to place the caret or drag to select the letter. You can also use the arrow keys. Use `Shift+Enter` for a line break in a multi-line selection.

<p align="center"><img src="docs/images/replacement-en.png" width="840" alt="Monday replaced with Friday in the Opal editor, with font and colour shown on the left"></p>

Opal compares letter shapes at their original scale, checks sizes against nearby words and accounts for edge smoothing. It samples the colour and reconstructs the background from nearby pixels. Adjust the font family, size, weight and italics on the left. **Match original** restores the automatic settings.

Opal matches against Segoe UI, Arial, Calibri, Tahoma, Consolas, Times New Roman and Verdana. Screenshots do not identify the original font. Other fonts, mixed styles within a line and patterned backgrounds can be approximate.

Longer replacements may shift nearby words. If space runs out, shorten the text, reduce the size or select more words. Click **Apply** (`Enter`) or **Cancel** (`Esc`). After applying, `Ctrl+Z` restores the original pixels. Save a separate copy with `Ctrl+S`.

### Annotate a screenshot

Select **Pen** and set smoothing below the image. **Eraser** (`E`) removes annotations with an 8, 16, 32 or 64 pixel brush. Select **Move** (`V`) and drag a stroke, arrow, shape outline or text label. Press `Esc` to cancel a drag or `Ctrl+Z` to undo an edit. Pixelation and edits to recognised text stay part of the image.

You can move and erase objects while the image is open. Saving a PNG merges the annotations into the exported image.

### Copy text from a screenshot

Choose **Select text** in the sidebar or press `9`. When blue lines appear under recognised words, click a word or drag across part of a word or several lines. Choose **Copy text** or press `Ctrl+C`. To copy the whole picture instead, click **Copy image**.

Recognition runs locally on the current image, including files opened from disk. It works even if recognition during capture is off. The highlights stay out of the exported PNG. Character positions within a word are approximate. Check the selection preview at the bottom of the window.

| In the editor | Action |
|---|---|
| `Ctrl+O` | Open an image from disk |
| `Ctrl+S` | Save a PNG copy, then update that copy. Opal prompts you again if the file changed on disk |
| `Ctrl+Shift+S` | Choose a different output file. The original is protected from overwriting |
| `Ctrl+C` | Copy the selected text in **Select text** mode or the image in other modes |
| `Ctrl+A` / `Esc` | Select all recognised text or clear the selection |
| `Ctrl+Z` / `Ctrl+Y` | Undo or redo an edit |

To run the editor on its own, use `.\Opal.exe --edit` in PowerShell. You can pass a file path directly, for example `.\Opal.exe --edit "D:\Photos\My screenshot.png"`.

## Opal Typing

Choose **Settings → Opal Typing → Download pack**. Opal downloads the Russian and English language data from GitHub (about 47 MiB), verifies SHA-256 and loads it without a restart. The data file `Opal-Typing.pack` lives alongside your settings. No separate program is required. Screenshot OCR also works without this pack.

If Typing was enabled before the update, it resumes after installation. Your personal dictionary and exclusions are preserved. On a fresh installation, typing in other apps stays off until you enable it.

Open **Settings → Opal Typing → Try it**, enter `руддщ` and press Enter to see “Hello”. Try “Thank you ” with a space at the end. The keyboard highlights likely next characters. Practice works with the module off and clears when you leave the page.

<p align="center"><img src="docs/images/typing-en.png" width="760" alt="Opal Typing practice field and keyboard highlighting likely next letters"></p>

Turn on **Enable in apps** to use Opal Typing in compatible Windows editors. Use one autocorrect tool at a time.

- Russian suggestions use up to four preceding words, the endings of the last two words and common word combinations. Opal can offer a whole word after just two or three letters. Try “Can we book a fl” or “Нужно установить обн”. When several endings fit, Opal can offer the part they share. The [dictionaries and word statistics](crates/core/src/typing/WORDS.md) are built into the EXE.
- Under **Corrections**, toggle **Russian commas** and **Russian grammar** independently. Type “Мы подошли к окном” and press Space to get “к окну”. Opal uses an [offline OpenCorpora dictionary](crates/core/src/typing/WORDS.md) to inflect words. Check the result in ambiguous sentences.
- **Space** checks spelling, spacing and keyboard layout. Install both Russian and English keyboards in Windows for automatic layout switching.
- After two or three letters, Opal weighs possible words using the start of the sentence and nearby words. If several words fit, it may wait for another letter.
- **Tab** accepts a suggestion beside the caret. You can choose Right Arrow or Right Alt instead. **Esc** hides the suggestion. Enable **Confirm corrections** to review each change first.
- **Double Shift** undoes or redoes the last correction while the caret remains in place. In **Controls**, you can enable undo with Backspace and switch layouts by tapping Ctrl.
- In **Suggestions**, adjust opacity and choose from four effects. Colours follow Opal’s theme, including Wallpaper Engine colours. Eco mode disables animations.

Processing stays on your PC. Opal looks at a short passage before the caret. The dictionaries and common phrases cover a limited vocabulary. Opal skips recognised password fields and games, and skips changes when it cannot verify the editor or cursor. Enter checks a line break in standard Windows multiline edit fields. Opal never presses Enter to send a message.

The module and learning are off by default. When learning is on, undoing the same correction twice adds the original word to your dictionary. Personal words and excluded application names are stored in local settings. Manage them under **Dictionary**. [Word list sources and CC BY-SA 4.0 licence](crates/core/src/typing/WORDS.md).

## Colours and icons

**Interface colours.** Turn on **Settings → Colours → Wallpaper Engine colours**. The bar, menus and widgets, including BatteryHub, share a palette based on the wallpaper preview on your main display.

**Custom palette.** Under **Colours**, pick any of the 18 elements. Adjust the colour and opacity with the sliders or enter a hex value and press <kbd>Enter</kbd>. For example, `#FFA860` gives you orange and `#FFA86080` makes it about half opaque. A dot marks your overrides. They stay in place when you change wallpapers. **Reset colour** restores automatic selection for one element. **Reset all** restores it for the entire palette.

<p align="center"><img src="docs/images/colors-en.png" width="760" alt="The Colours page with 18 palette entries, a hex field and RGBA sliders"></p>

**App icons.** Open **Settings → Bar → Apps → Icon style** to preview each option.

| Original | Opal | Wallpaper | Accent colour |
|:---:|:---:|:---:|:---:|
| ![Original app colours](docs/images/icons-original.png) | ![Monochrome icons](docs/images/icons-opal.png) | ![Warm wallpaper tint](docs/images/icons-wallpaper.png) | ![Teal accent](docs/images/icons-accent.png) |
| Default app colours | Match the light or dark theme | A separate tint for each display | The accent you chose in Colours |

For live wallpapers, choose **Wallpaper** and turn on **Use Wallpaper Engine**. This switch works independently of the interface palette. Opal uses the project’s local preview, so the tint changes when you switch wallpapers and stays steady during animation. If the preview is unavailable, Opal uses the Windows wallpaper. Windows shortcuts keep their original icons.

**Quick settings.** Click the pencil at the bottom of the panel or right-click a tile. Use + and × to add or remove buttons, the arrows to reorder them and **Restore defaults** to bring back the original eight. In **Screenshot**, click + on a tool to add it to Quick settings or the check mark to remove it.

**Always on top.** Right-click a running app and choose **Pin above other windows**. If the app has several windows, choose one from the list. You can also use the pin in each window preview. Enable **Settings → Bar → Islands → Always on top** for a dedicated button. Click to pin or unpin the active window, or right-click to choose a window. Opal releases only its own pins on exit.

**Let clicks pass through.** Pin a window, then right-click its app icon in Opal and select **Let clicks pass through**. The window stays visible on top while the app underneath receives mouse clicks. Choose **Restore window input** to undo this. If the app has several windows or its icon is hidden, right-click the Opal bar and open **Always on top**. Each pinned window has its own switch. Unpinning a window or quitting Opal also restores input.

**Liquid Glass.** Turn on **Settings → Appearance → Glass → Liquid Glass** for beveled edges and reflections on panels, menus, buttons, input fields and switches. App icons refract light at the edges while their centres stay sharp. The reflection follows the pointer across the bar and menus. You can keep your light or dark theme, background and custom colours. Turning off Windows animations disables the moving reflection.

For a lens effect, choose **Wallpaper** as the background and adjust **Refraction**. With **Live** blur on Windows 11, the slider controls **Edge lighting** without distorting windows. Both modes share one setting from 0 to 100%. This effect is unavailable with **Solid** backgrounds or when Windows transparency is off.

**Transparency.** Open **Settings → Bar → Transparency** to find both sliders. For a transparent background with visible icons and indicators, set **Panel transparency** to 100% and **Icon transparency** to 0%. The second slider controls app icons and pinned tray icons. Open menus stay visible. Above 50% panel transparency, labels and system symbols gradually gain an outline to keep them readable against the wallpaper. Start and open-window indicators remain visible even at 100% icon transparency.

<a name="monitors"></a>

## A different bar on each monitor

Starting in 0.7.13, open **Settings → Bar** to customise each monitor. For example, keep the bar at the bottom of your main display, move it to the top of the second display and choose **Open apps → Only its own** there.

1. Choose **Shared** to set defaults for displays without separate settings. **On every screen** applies to those displays. The bar stays enabled on the primary display.
2. Choose a display card and click **Customise separately**. You can also start by changing any setting below the cards. That display gets its own size, position, panel and icon transparency, widgets and pinned shortcuts.
3. To disable the bar on a secondary display, turn off **Show the bar on this display**. To reset the selected display, click **Use shared settings**.

## Updates

Go to **Settings → About** and click **Look for a new one** or **Look again**. If an update is available, choose **See what is new → Update now**.

By default, Opal checks [stable releases of Falmz/Opal](https://github.com/Falmz/Opal/releases) shortly after launch and every six hours. It verifies the file size, SHA-256 and version before replacing the EXE. Opal restarts when the PC is idle. If the new version fails to start, Opal restores the previous one.

- To receive notifications and install updates yourself, turn off **Install automatically**.
- To disable background checks, turn off **Look for new versions**.

**If the update fails**, including when version 0.6.0 can’t reach GitHub, compare the version in **About** with the [latest release](https://github.com/Falmz/Opal/releases/latest). If a newer version is available, [download the EXE](https://github.com/Falmz/Opal/releases/latest/download/Opal.exe). Right-click the bar, choose **Quit**, replace the old EXE with the new one using the same filename, then start it.

## What it does

Opal replaces the Windows 11 taskbar, Start menu, window switcher and quick settings. It is a native Rust application that uses the Windows compositor. It runs without a browser engine, a background service or an account.

**The bar.** Drag apps and islands to reorder them. Add weather, CPU and memory usage, disks, network activity, GitHub contributions, screen time or wallpaper. Icons grow under the pointer. Apps that need attention turn amber. Place the bar at the top or bottom and let it hide automatically. Move the pointer to the edge of the screen to bring it back.

Under **Settings → Bar** you can change how the bar behaves.

- Under **Open apps**, choose which windows to show [on each display](#monitors).
- Turn on **Floating panels** to open menus above or below the bar without shifting its icons.
- Open **Tray icons** or choose **Pin icons** in quick settings. Pinned icons appear as a group while their apps are running. Drag the group to move it. When space runs out, click the count to see the rest.

**The centre pill** shows music, a timer, the next event, notifications, volume changes and camera or microphone activity. Copy a sign-in code right from a notification. Click the pill to open the home panel with a player, focus mode, to-do list, calendar and recent files. Try adding an event by typing `Dentist at 3 pm tomorrow`.

Hover over a player on the bar to control music from its window preview. The controls appear when Opal can match that app to a single Windows media session. Turn off **Settings → Home panel → Music** to hide them.

**Clipboard and screenshots.** Search copied text, links, colours, files and pictures. Pin items you use often. With clipboard history on, a screenshot stays in the pill for a few seconds. Drag it into a chat or folder, or open it in the [image editor](#image-editor). You can find the screenshot in your history later.

![Clipboard history and a screenshot in the pill](docs/images/clipboard.jpg)

**Start and search.** Press <kbd>Win</kbd> to find an app, Steam game, setting or file. Try `timer 10`, `yt lo-fi`, `gh rust` or a calculation. Right-click an app to pin it, open its folder, run it as administrator or uninstall it.

**Quick settings** give you Wi-Fi, Bluetooth, audio output, per-app volume, monitor brightness, power mode, a colour picker and tray icons.

**AI limits.** Rings on the bar show how much of each allowance remains across [T3 Code](https://github.com/pingdotgg/t3code), Claude Code, Codex and [custom sources](#limits-from-anywhere). Click to check reset times and see how long the allowance is likely to last. Turn on **Settings → Notifications → Agents** for notifications when a T3 Code agent finishes, asks a question or needs permission. Click a notification to open the thread.

![Light theme with weather, the home panel and Start](docs/images/light.jpg)

Opal supports keyboard navigation and screen readers. Animations have three speeds and a calmer style. Turning off animations in Windows also disables them in Opal.

## Shortcuts

| Keys or action | Result |
|---|---|
| <kbd>Win</kbd> | Open Start and search |
| <kbd>Win</kbd> + <kbd>1</kbd>…<kbd>9</kbd> | Switch to that app on the bar. Add <kbd>Shift</kbd> to open a new window |
| <kbd>Win</kbd> + <kbd>A</kbd> | Open quick settings |
| <kbd>Win</kbd> + <kbd>B</kbd> | Focus the tray icons. Use the arrows to select one and <kbd>Shift</kbd> + <kbd>F10</kbd> or the Menu key to open its menu |
| <kbd>Win</kbd> + <kbd>V</kbd> | Open clipboard history. Type to search, select with the arrows and press <kbd>Enter</kbd> to paste |
| In clipboard history | <kbd>Ctrl</kbd> + <kbd>Enter</kbd> copies without pasting, <kbd>Ctrl</kbd> + <kbd>P</kbd> pins an item, <kbd>Ctrl</kbd> + <kbd>Tab</kbd> switches filters |
| <kbd>Alt</kbd> + <kbd>Tab</kbd> | Switch windows. Type to filter, press a number to jump or <kbd>Delete</kbd> to close |
| Middle-click an app | Open a new window. To close all its windows, turn on **Settings → Bar → Apps → Middle-click to close an app** |
| Drag a window preview | Move the window, including to another monitor. <kbd>Esc</kbd> cancels the move |
| Right-click | Open a menu. Hold <kbd>Shift</kbd> while right-clicking a tray icon to pin it, unpin it or quit its app |

In **Settings → Shortcuts** you can hand system shortcuts back to Windows.

## Installation and recovery

Run these commands in PowerShell from the folder containing `Opal.exe`. Pick the one you need.

| Command | Action |
|---|---|
| `.\Opal.exe --try` | Run alongside the Windows taskbar |
| `.\Opal.exe` | Start Opal or open the running copy’s settings |
| `.\Opal.exe --edit [path]` | Open the image editor. Omit the path to choose a file in a dialog |
| `.\Opal.exe --install` | Install Opal, create a shortcut and start the installed copy |
| `.\Opal.exe --version` | Show the version |
| `.\Opal.exe --quit` | Quit Opal |
| `.\Opal.exe --restore` | Bring back the Windows taskbar |
| `.\Opal.exe --uninstall` | Remove the installed copy. Opal asks separately whether to delete your data |

Opal saves the taskbar’s state before hiding it. A small guard process watches the main program and restores the Windows taskbar when Opal quits or crashes. After a crash it also tries to restart Opal if the program ran for at least a minute. If the taskbar stays hidden, run `.\Opal.exe --restore`.

**Switching from Smooth?** A fresh install goes to `%LOCALAPPDATA%\Programs\Opal`. If you installed Smooth with `--install`, Opal updates it in place in `%LOCALAPPDATA%\Programs\Smooth`. Opal and Smooth share startup settings and keep your settings, to-do lists and clipboard history in `%LOCALAPPDATA%\Smooth`. Opal reads `config.toml` until it saves its own `config-batteryhub.toml`. To isolate the data files, set the `SMOOTH_HOME` environment variable before launching.

## Privacy

Opal collects no telemetry. Update checks are on by default. Other network activity depends on the features you enable and the actions you take.

| Feature | Data used |
|---|---|
| Updates | GitHub receives release and download requests and sees your IP address and the application name |
| Weather | [Open-Meteo](https://open-meteo.com) receives your town search and the coordinates of the place you choose |
| GitHub activity | Opal requests the public contributions page for the username you enter |
| Calendars | Opal fetches the `.ics` URLs you add |
| AI limits | Opal reads local data or fetches an `https://` URL you supply |
| Web search | Your search opens in the browser |

Opal detects sign-in codes locally in Windows notifications. Clipboard history, including images, stays on your computer. You can turn it off. Opal skips entries that password managers mark as private. It reads T3 Code and Codex limits from local files and Claude Code usage from the status line you can connect in settings.

Opal's local Claude Code cache stores only the percentage used and the reset time for the five-hour and weekly windows. If you already had a status line command, it still receives the full original input. The next successful usage reading replaces the old cache.

## Limits from anywhere

Under **Settings → AI limits → Something else**, enter a path to a JSON file or an HTTPS URL. This example shows 40 out of 200 units used in a 30-day window.

```json
{
  "name": "Budget",
  "windows": [
    { "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }
  ]
}
```

Without `of`, `used` is a percentage. The optional fields `resets_at` and `minutes` specify the reset time (a date or Unix timestamp in seconds) and the length of the window in minutes. For multiple accounts, supply an array of objects or `{"accounts": [...]}`. Opal reads the source again every few minutes.

Opal reads the first 64 custom sources. Each JSON document can contain up to 8 MiB. Opal uses up to 128 accounts per source and 64 windows per account, with a combined limit of 2,048 windows per refresh across custom sources. If provided, `of` must be a positive number.

## Build

You need Windows 11 x64, [Rust](https://rustup.rs) 1.99 or later, Visual Studio C++ Build Tools and a Windows SDK. Run these commands from the repository root.

```powershell
cargo build --release --locked -p smooth-shell
cargo test --workspace --locked
```

The executable is `target\release\Opal.exe`. The first build fetches dependencies, including the pinned BatteryHub revision.

## Performance

The `smooth.exe` file in version 0.7.2 is about 6.3 MB. For comparison, these are **measurements of the original Smooth before BatteryHub was integrated**. The upstream project tested a release build in December 2026 on Windows 11 build 26300 with a Ryzen 7 9800X3D and Radeon RX 7900 XTX.

| Original build | Result |
|---|---|
| EXE size | 3.6 MB |
| Time from launch to the bar appearing | 120–150 ms |
| Private memory on one 1080p display | 25 MB, rising to 36 MB after opening Start |
| Private memory on three displays | 37 MB |
| Idle CPU with the CPU, memory and disk islands enabled | 0.4–0.9% of one of 16 logical cores |
| Guard process memory | Under 1 MB |

The interface sleeps between events. The Windows compositor handles animation. Usage islands refresh every two seconds, and Opal also updates the waveform while music plays.

## Known limits

- Windows handles virtual desktops and <kbd>Win</kbd> + <kbd>Tab</kbd>. Night light and casting open the corresponding Windows settings.
- When an elevated window has focus, Windows may handle <kbd>Win</kbd> and <kbd>Alt</kbd> + <kbd>Tab</kbd> itself.
- Testing for laptop battery status, brightness control and joining Wi-Fi networks has relied partly on simulated data. Touch screens, input method editors (IMEs), exclusive fullscreen games and ARM64 still need testing.

## The code

| Module | Responsibility |
|---|---|
| [`crates/shell`](crates/shell) | Bar, panels, settings and BatteryHub integration |
| [`crates/platform`](crates/platform) | Windows integration, sound, media sessions, notifications, network and taskbar |
| [`crates/core`](crates/core) | Settings, data and application logic |
| [`crates/compose`](crates/compose) | Glass, shadows, text and composition |
| [`crates/shapes`](crates/shapes) | Geometry, colours and wallpaper palettes |
| [`crates/motion`](crates/motion) | Interruptible spring animations |

[Architecture](docs/DESIGN.md) · [Contributing](CONTRIBUTING.md) · [Film and banner source](film)

## Licence

This fork of [Smooth](https://github.com/fursonek/smooth) is licensed under the [GNU GPL, version 3](LICENSE). [BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor) uses GPL-3.0-or-later. See the [third-party notices](BATTERYHUB-NOTICES.md). You can use `motion`, `shapes` and `compose` under MIT or Apache-2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

Opal is an independent project with no affiliation with or endorsement by Microsoft. Windows is a trademark of Microsoft.

[Read in Russian](README.md)
