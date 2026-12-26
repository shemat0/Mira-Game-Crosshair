# Crosshair Mira 0.3.0-beta.27

**English** · [Русский](README.ru.md)

The main version is written in Rust. The previous C# and WPF beta is available on [legacy-csharp](https://github.com/shemat0/Mira-Game-Crosshair/tree/legacy-csharp).

Crosshair Mira is a customizable, click-through crosshair overlay for Windows x64. Pick a shape, draw your own crosshair or import an image.

## Start

- **[Windows installer](https://github.com/shemat0/Mira-Game-Crosshair/raw/refs/heads/main/CrosshairMira-Setup.msi)** installs the editor for your account. Close Mira before updating. Type a writable installation folder or click **Browse...** to choose one. Check the desktop and Start menu options independently. Both are off by default. Removing the editor through Installed apps preserves presets.
- **[Portable EXE](https://github.com/shemat0/Mira-Game-Crosshair/raw/refs/heads/main/Crosshair%20Mira.exe)** runs directly. Both versions use the same settings and presets in your Windows profile. The builds are unsigned.

## Xbox Game Bar · experimental

Launch the editor and select **Settings → Connect widget**. The optional widget registers separately. This build requires Xbox Game Bar, Microsoft VCLibs 14 x64 and Windows developer package registration. Mira leaves Windows security settings unchanged.

Open **Win + G → Widgets → Crosshair Mira**. Use the arrows to switch saved presets. Choose Center, pin the widget and dismiss Game Bar. Keep the editor running. The widget shows centered crosshairs on the primary display. Offsets, other monitors and oversized images use the desktop overlay. The widget has no Start menu shortcut and stays available to Portable after MSI removal. To remove the widget, run `Get-AppxPackage CrosshairMira.GameBar | Remove-AppxPackage` in PowerShell.

## Controls

Choose **English** or **Русский** each time you start the app manually. Both languages use the same local presets and settings.

Press **Ctrl + Alt + H** to hide or show the crosshair. Click the shortcut at the bottom of the editor to change it. If the overlay disappears in exclusive fullscreen mode, try borderless windowed mode.

## App settings

Click the gear at the top center of the editor. Choose English or Russian to switch immediately. **Presets** and **Drawings** open the two local preset folders.

**Start with Windows** is off by default. When enabled, Mira starts minimized when you sign in, using your last language without showing the language prompt. Enable **Start with the crosshair hidden** to keep the overlay off until you toggle it. This option applies only to automatic startup. If you move the executable, enable startup again from its new location.

## Design a crosshair

- **Simple** offers six quick shapes plus controls for lines, a center dot and a ring.
- **Advanced** gives inner and outer lines separate lengths, thicknesses, gaps, angles and opacity. Enable separate horizontal and vertical lengths to adjust each axis. Scroll down for more controls.
- **Editor** combines up to 16 layers. Select a layer on the left. In **Design**, drag to move it or pull a corner to resize it. Use the wheel to zoom, right-drag to pan and **Center camera** to restore the full view.

### Text, ruler and animation

Choose **Text** beside the triangle to add an editable line of up to 36 characters. In **Design**, adjust the font, size, colour, weight and spacing. The lower-left ruler measures output pixels in Design and canvas pixels in Paint.

Select a layer and open **Animation**. Auto loops continuously. Fire responds to holding the left mouse button and Aim to holding the right while another window is active. This works across apps without reading game state. Release to return to the original pose. Loop repeats while held. Hold the preview button to test inside Mira.

Duration controls one direction of travel. Scale and opacity multiply the starting values. Rotation and position are offsets. Presets retain these controls per layer. Imported layers with reset-on-release return instantly.

### Working with presets

Press Ctrl + N in the layer editor to add a blank drawing layer. Undo and redo sit on the canvas. Choose File → New preset to start a blank project.

Ctrl + O opens the library. Choose Apply to open a named preset. Ctrl + S updates it. Click its name or press Ctrl + Shift + S to save a copy. If the file changed on disk, save under a different name. Going back to another project through History detaches the current file.

Share saves a local .mira file. Choose an unused filename and send the file to someone who can load it through File → Import.

### Interface scale and history

Mira remembers separate interface scales for restored and maximized windows. The defaults are 100% and 65% respectively. Adjust the current scale in Settings, with Ctrl + mouse wheel or Ctrl + plus / minus. Ctrl + 0 resets the current window mode. Interface scale has no effect on crosshair size.

In Simple and Advanced, hover over a parameter name or question mark for 1.5 seconds. A looping preview demonstrates the setting using the seventh crosshair in Quick shapes.

In the editor, Crosshair size scales all layers together from 1% to 300%. Reset restores 100%. Drag the top or bottom edge of History to change its height.

File, Share and Save are grouped together. Drag any empty area to move the restored window. Close or Alt+F4 in the editor asks whether to exit or hide in the system tray. Change the remembered action under Settings → When closing the window. Click the tray icon to restore Mira or right-click for the exit menu.

In My presets, click a tile preview or its name to apply the crosshair. Center camera centers the canvas and adjusts only the preview zoom.

Open **History** and click a step to restore it. Ctrl + Z undoes an edit. Ctrl + Shift + Z or Ctrl + Y redoes it. Delete removes the selected layer. When editing text or numbers, the keys work inside the field. History keeps up to 100 changes per session, fewer for large images. A new edit after undo replaces the later steps.

### Gallery

The main window opens maximized after language selection. Automatic startup with Windows still opens minimized.

In **Editor → Design**, click **Sight** below the canvas. Scroll through 36 templates and choose a preview or **Random**. Mira adds an editable layer. Adjust color, gap, thickness and other properties on the right.

The toolbar adds editable crosshairs, rectangles, ellipses and triangles. Their properties remain editable after saving. **Snapshot** adds a raster copy of the last Simple or Advanced crosshair. **Paint** opens the selected drawing or image, or adds a new layer above the stack when a geometric layer is selected. **Other layers** shows transparent guides.

**Draw** opens a transparent 65 × 65 canvas. Click **Canvas** to change its dimensions, background, grid or center guides. Each side can be 8–256 pixels, or up to 1024 with **Large canvas** enabled. Keep the drawing centered or scale it to fit. **Undo** also reverses a resize. Zoom up to 8× or 32× on a large canvas. Hold the right mouse button to pan.
**Image** supports PNG, JPEG, BMP and GIF. Use **+ Image** in Editor or import a GIF in Presets. Design offers pause, loop and playback speed from 10 to 400%. By default GIFs loop with original frame delays. Zero delays use 10 ms. Presets embed the source GIF including transparency. Reimport older single-frame copies. Thumbnails are static.

GIF limits are 5 MiB and 600 frames per file, with 24 × 1024² total frame pixels per preset counting the larger of source and output dimensions. Layers are limited to 1024 pixels per side. Playback may skip frames at high speeds or under load to maintain timing.

Preview zoom affects only the editor. **Size** controls the overlay in pixels. Drawings and images can reach 1024 px. For geometric shapes the size follows the longest side, including rotation and outline. The maximum is 10.24 times the original size, rounded to the nearest pixel.

Click a number to enter an exact value. Press Enter to apply or Esc to cancel. Hover over the field to see its range.

## Position and presets

Select a display and click **Position**. Drag the marker on the display map, type offsets in pixels or choose **Drag on screen**. The editor hides completely. Drag the mint circle and release the mouse to bring the editor back. Click **Apply** to save. Esc cancels the drag. Positive X moves right and positive Y moves down from the center.

Click **Save preset**, enter a name and click **Save**. Applying a preset keeps your display, position, visibility and shortcut.

The beta stores settings and presets in `%LOCALAPPDATA%\CrosshairMira`. On first launch it copies existing data from `%LOCALAPPDATA%\MiraCrosshair` without changing the original files.

## Crosshair sources

In **Available crosshairs**, choose Steam Workshop or mod.io.

- **Steam Workshop** loads the public catalog via Windows curl. Search by name, combine one style and one game, and sort by trend, date or subscriptions. Use the controls at the bottom to jump to any page. **Download** replaces the clipboard with a download_item command for the selected item and opens Steam Console. Press Ctrl+V and Enter there. Mira checks the library and new Workshop log entries for up to 75 seconds while browsing. Steam decides access and may refuse the download. Alternatively, click the preview and subscribe via Steam. Use **Installed via Steam → Add** to save and apply the downloaded item. Local browsing works offline. If Steam has not delivered the item, check Steam Downloads. For some transparent previews matching the published file size, **As image** imports the preview at up to 48 px. This does not recover the original layer settings.
- **mod.io** uses the same gallery, filters and search. Press **Download** to save and apply a public Crosshair X ZIP. Mira reads public cards and manual download links via Microsoft Edge WebView2, checks the package in memory and imports supported presets without running files. Browse consecutive pages with the arrows. Click a preview for the original page. You can also import an existing ZIP in Presets.

Catalog availability depends on the services and the public page formats. Some items may be unsupported. Mira does not upload your local presets.


### Import from Crosshair X

Open **Presets** → **Import MIRA / ZIP / JSON** and select a mod.io ZIP, JSON or image (PNG, JPEG, BMP, GIF). Mira saves each supported preset under a unique name and applies the first. Save your current work before importing.

For a single model with repeated image arms, Mira shows Base and adds Source plus a static Firing pose when supported geometry changes. Extra layers start hidden. Use the eye icons to switch views.

For round glowing dots in Editor, use **Design → Dot diameter** to set the on-screen diameter including crosshair scaling. The layer bounds include glow and padding. Reimport the source ZIP to replace older low-resolution copies.

Simple models open in Advanced mode. Complex geometry, images, drawings and text become separate raster layers in Editor. Embedded GIF image layers play. Single-stage opacity fades on left or right mouse hold can be imported with per-layer delays, duration, linear timing and release reset. Mira also supports continuous rotation and selected single-stage line, dot and ring changes, including sine easing. A visible ring with zero thickness uses a 1 px stroke. Multi-stage effects are not converted. Fonts, outlines, blur and shapes may differ. ZIPs are read in memory without fetching external files. Limits include 16 MiB for input and total decompressed data, 64 JSON files, 16 layers per crosshair, 4096 × 4096 source images, 1024 px per layer and 8 MiB per saved preset. Excessively complex packages may be rejected.

### Preset files

The Presets tab combines two directories under %LOCALAPPDATA%\CrosshairMira. Settings has a button for each.

- **Presets** stores Simple and Advanced crosshairs and legacy image presets.
- **Drawings** stores Editor projects with all their layers and legacy drawings. Each preset is limited to 8 MiB.

Each preset has its own file. For example, Mint 2 is saved as Mint 2.mira. Use up to 36 English or Russian letters, digits, internal spaces, hyphens and underscores. Windows device names and case-insensitive duplicates across both folders are blocked. Updating a preset after changing its type moves the file to the appropriate directory.

Mira migrates presets from presets.xml once, assigning numbered names to invalid or duplicate entries and preserving the original file. Back up both folders to keep new presets. Reopen the tab after changing files manually. Mira skips damaged or unsupported files. The size limits are 8 MiB per file and 256 MiB for the combined list.

## Build

On Windows x64, install stable Rust (MSVC), Visual Studio Build Tools with C++ support and the Windows SDK. Run `.\build.ps1` from the repository root. This builds the app and copies `target\release\crosshair-mira.exe` to `Crosshair Mira.exe` in the root. Run `cargo test --release --locked` to verify the build.

To regenerate the bundled widget, run `.\gamebar\build.ps1` with MSVC x64 and Windows SDK 10.0.26100.0 before building Rust. After building the editor, run `python installer/build.py` on Windows to package the MSI.

### SHA-256

- Crosshair Mira.exe  `617d2eaa1d3976caf1d70b77353514720948d26ee90533c972c6c643de0fb161`
- CrosshairMira-Setup.msi  `5430486e30458381b89e335f89b9447798631514b1f166c032cfca23f231e4f8`
