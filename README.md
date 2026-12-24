# Crosshair Mira 0.3.0-beta.1

**English** · [Русский](README.ru.md)

The main version is written in Rust. The previous C# and WPF beta is available on [legacy-csharp](https://github.com/shemat0/Mira-Game-Crosshair/tree/legacy-csharp).

Crosshair Mira is a customizable, click-through crosshair overlay for Windows x64. Pick a shape, draw your own crosshair or import an image.

## Start

Download [Crosshair Mira.exe](./Crosshair%20Mira.exe) using **Download raw file**. Close any earlier version of Mira, then run the file. The app is unsigned and needs no installer.

Choose **English** or **Русский** each time you start the app manually. Both languages use the same local presets and settings.

Press **Ctrl + Alt + H** to hide or show the crosshair. Click the shortcut at the bottom of the editor to change it. If the overlay disappears in exclusive fullscreen mode, try borderless windowed mode.

## App settings

Click the gear at the top center of the editor. Choose English or Russian to switch immediately. **Open folder** opens the directory containing your presets.

**Start with Windows** is off by default. When enabled, Mira starts minimized when you sign in, using your last language without showing the language prompt. Enable **Start with the crosshair hidden** to keep the overlay off until you toggle it. This option applies only to automatic startup. If you move the executable, enable startup again from its new location.

## Design a crosshair

- **Simple** offers six quick shapes plus controls for lines, a center dot and a ring.
- **Advanced** gives inner and outer lines separate lengths, thicknesses, gaps, angles and opacity. Enable separate horizontal and vertical lengths to adjust each axis. Scroll down for more controls.
- **Draw** opens a transparent 65 × 65 canvas. Click **Canvas** to change its dimensions, background, grid or center guides. Each side can be 8–256 pixels, or up to 1024 with **Large canvas** enabled. Keep the drawing centered or scale it to fit. **Undo** also reverses a resize. Zoom up to 8× or 32× on a large canvas. Hold the right mouse button to pan.
- **Image** accepts PNG, JPEG, BMP and the first frame of a GIF, up to 20 MB and 32 megapixels. The app stores a copy up to 1024 pixels on its longest side. Use PNG for transparency.

Preview zoom affects only the editor. **Size** controls the overlay in pixels. Drawings and images can reach 1024 px. For geometric shapes the size follows the longest side, including rotation and outline. The maximum is 10.24 times the original size, rounded to the nearest pixel.

Click a number to enter an exact value. Press Enter to apply or Esc to cancel. Hover over the field to see its range.

## Position and presets

Select a display and click **Position**. Drag the marker on the display map, type offsets in pixels or choose **Drag on screen**. Drag the mint circle, release it and click **Apply**. Esc cancels the drag. Positive X moves right and positive Y moves down from the center.

Click **Save preset**, enter a name and click **Save**. Applying a preset keeps your display, position, visibility and shortcut.

The beta stores settings and presets in `%LOCALAPPDATA%\CrosshairMira`. On first launch it copies existing data from `%LOCALAPPDATA%\MiraCrosshair` without changing the original files. Community and Workshop are still in development. The app does not contact a server.


Mira backs up existing files as `config.before-rust.xml` and `presets.before-rust.xml` during migration. Both versions use the same data folder. To restore the older settings, close Mira, keep a separate copy of the current XML files and copy the backups to `config.xml` and `presets.xml`.

## Build

On Windows x64, install stable Rust (MSVC), Visual Studio Build Tools with C++ support and the Windows SDK. Run `.\build.ps1` from the repository root. This builds the app and copies `target\release\crosshair-mira.exe` to `Crosshair Mira.exe` in the root. Run `cargo test --release --locked` to verify the build.

SHA-256 of the included executable

`d5d97c02f747d710b49c8b394a8ea94c07b0a3cd660af30d4230d0d585b7577d`
