# Subtle 0.13.5 · Windows 11 x64 preview

On shorter displays the preview and styling controls scroll together. Run on startup, Reset style, Exit Subtle and Update remain visible. The popup also refreshes its highlight when it reopens under a stationary pointer.

## Recovering the taskbar background

Subtle waits for a stable, responding taskbar before launching TranslucentTB. The minimum wait is one second for manual launches and four seconds at sign-in. If Explorer is unavailable for a minute, another helper is running or the helper exits, settings stay accessible and show **Retry**. Changes are saved while the background is paused.

If TranslucentTB reports **Failed to initialize XAML Diagnostics** with **0x800706BF**, dismiss the helper error. Finish any Explorer file transfers, open Task Manager with Ctrl+Shift+Esc, select Windows Explorer and choose Restart task. Once the taskbar returns, reopen Subtle settings from the tray and click **Retry**. If the error returns, check for conflicting taskbar customizers. Subtle does not restart Explorer or repeatedly launch a failing helper. The responsiveness check cannot guarantee that Explorer's diagnostics service is ready.

## Hover tint

Leave **Hover tint** at **Default** (the far left) for Windows hover feedback. Each section has a separate color picker and opacity slider. Picking a new color at Default starts at 15%. Drag right for a stronger tint, or return to the far left to keep the color saved with no added tint. Reset style restores both defaults. Existing 0.12 glow strengths reset to Default on upgrade. Background and border choices carry over.

Windows draws the original highlight on the taskbar and unmodified or border-only popup. Popup Clear and Fill hide that background, so Subtle approximates it with a light or dark rounded tile. Optional tints use a stationary, click-through overlay on recognized buttons. Opacity controls the added color only. Windows animations and underlying highlights can still show through.

Subtle uses Windows control bounds or UI Automation for taskbar targets and occupied grid cells for hidden icons. To keep foreground details visible it samples the hovered button on entry in memory. Unusual layouts, detailed wallpaper and low-contrast icons can affect tint coverage. The highlight does not enlarge the clickable area of clipped icons.

## Opacity and border width

Turn off Taskbar Clear to adjust Opacity from 0% to 100%. In Hidden icons popup, turn off Clear and enable Fill to adjust Fill opacity independently. At 0% the background disappears. At 100% the chosen color is opaque. The sliders leave the icons and clock alone. Clear preserves the last slider positions.

Enable Border to set the stroke width from 1 to 8 physical pixels. This works even with popup Clear enabled. Drag the slider or use the arrow keys for single steps. Reset style restores 100% taskbar opacity, 81% fill opacity and a 2 px border along with the default switches and colors. Older settings files use those slider defaults and keep their existing switches and colors.

## Automatic appearance

Subtle follows the current Windows system mode on launch and while settings are open. In Settings → Personalization → Colors → Custom, the Windows mode takes priority over the app mode. If Windows provides only an app preference, Subtle uses it. Without either preference, the window opens in light mode. Changing the theme preserves your saved taskbar and popup colors.

This release modifies the bundled CPUI Windows appearance reader to use the system preference first. Its existing notification watcher handles live changes without polling. Dark → light → dark switching was verified in a single open window under Wine with the app preference fixed to light.

## Updating from earlier versions

Choose Exit Subtle in the old copy. Extract this release over the same folder to keep your startup path and Subtle.ini. Previous color choices carry over. The old tray width is ignored.

## First run

1. Extract the entire ZIP to a writable folder you'll keep, such as a folder in Documents. Keep the engine folder beside Subtle.exe.
2. Close any existing TranslucentTB instance and other taskbar stylers. Run Subtle.exe. A regular user account is sufficient. The build is unsigned.
3. Turn on Clear to remove the full-width taskbar background. Turn it off to restore the saved color. Click the enabled color swatch to pick a new color or enter a hex code. Clear is on by default for new users.
4. Open the arrow next to the status icons to see the hidden apps. In Hidden icons popup, Border draws a stroke just inside the panel edge. Clear removes the background between icons and temporarily disables Fill. Turn Clear off to use your saved Fill setting. Turn all three off for the native popup. The two Clear switches work independently.
5. Changes save immediately. Close settings with X to keep Subtle running in the tray. Update is disabled in this version. Click the icon to reopen settings, or right-click for settings and Exit. Windows may put the icon in the overflow menu. Reset style keeps your startup preference.

## Remove Subtle

Choose **Remove Subtle** to review the installation folder, files, startup entries and empty folders. Nothing is deleted until you choose **Remove permanently**. Cancel returns to settings. Close programs using the files first. Deletion bypasses the Recycle Bin.

The removal report follows the Windows theme. Select **Needs review** for errors and unverified startup entries, **Kept** for protected or intentionally skipped items, or **Removed** for successful deletions. **Copy report** copies the full results, including local paths, regardless of the current filter. Nothing is copied automatically.

The built-in Windows PowerShell process waits for Subtle to exit, checks each file against the reviewed SHA-256 hash and displays the results. No downloaded script or saved report is needed. A changed, locked or linked file can remain. The installation folder itself is removed only if named Subtle and empty. Other installation paths are preserved. If Windows blocks PowerShell, use the manual instructions below.

The helper now uses engine/SubtleTemp inside this installation. Older builds may have put helper DLLs and logs in %TEMP%\TranslucentTB. The review offers matching DLL copies and timestamped logs there as a separate, unchecked option because other installations may share them. Windows-managed history, shared frameworks, downloaded archives, unrelated files and other copies of Subtle are outside the cleanup scope.

## Startup and manual removal

Open Subtle.exe from its permanent folder. If Subtle finds a matching older Run entry, choose Yes to migrate it. Choosing No keeps the old entry. Otherwise turn on Run on startup. If Windows denies access, exit Subtle and run it as administrator once under the same account to enable startup.

Like G-Helper, Subtle registers a per-user task in Task Scheduler Library named Subtle_ followed by your Windows security identifier. It runs Subtle.exe --tray one second after sign-in or console reconnection, including on battery. It runs with normal user privileges and waits up to a minute for the taskbar. There is no service or stored password. The scheduled task may not appear under Startup apps. Turn off Run on startup before moving or removing the folder. Enable it again from the new location.

To verify, sign out and back in and check the hidden icons popup for Subtle. If missing, open Task Scheduler and check the task's last run result, enabled state and executable path. If you used an older version from another folder, disable that copy's startup entry before upgrading.

Exit Subtle closes the helper and removes the custom surfaces. If a crash leaves the bundled TranslucentTB running, end that copy through Task Manager before reopening. Restart Windows Explorer from Task Manager if the appearance does not reset. Subtle.ini and engine/settings.json are local generated files. Subtle rewrites the helper settings.

## Compatibility and testing

The settings window uses the supplied CPUI dev framework, with Inter fonts. The tray executable no longer links CPUI. It launches engine/SubtleSettings.exe on demand. Closing settings frees its renderer and fonts. When upgrading, exit Subtle and extract the entire ZIP over your existing installation to keep both programs together. See licenses for acknowledgments. The Win32 tray icon and its system menu stay available. The separate TranslucentTB process handles the XAML taskbar through its Explorer integration. It uses the Windows packages Microsoft.VCLibs.140.00 x64 (14.0.33519.0 or later) and Microsoft.UI.Xaml.2.8 x64 (8.2501.31001.0 or later). If the helper reports a missing package, update the Microsoft Store frameworks. The application does not download prerequisites.

Subtle reads Windows mode automatically and never changes it. The previous Windows dark mode switch has been removed. If you used it, your existing Windows selection stays in effect. Explorer supplies the native white clock and status icons in dark mode and dark icons in light mode. Subtle requests a repaint after theme and taskbar changes and Explorer restarts. To choose the Windows mode independently of app colors, use Settings → Personalization → Colors → Custom → Choose your default Windows mode.

Subtle retains the prepared popup layer and icon shapes in memory when Explorer hides and reuses a popup. Where supported, a layered child window follows the popup automatically. A separate layer handles unsupported hosts and the border in Clear mode. Clear and translucent Fill keep the host clipped to the native icons. The separate Fill layer can temporarily apply the same clipping while the tray is hidden to suppress gray on reopening. Turning the styles off or exiting normally restores the original region. If an unexpected exit leaves the tray clipped, restart Windows Explorer in Task Manager.

To identify icons, Subtle samples the visible popup area when building a mask. No screenshots are saved or sent. On first use, after layout changes or when Explorer replaces the popup, the Windows background may appear briefly. The fallback fill can follow the icons by a few milliseconds. Unreported icon changes can leave a stale mask. If an icon looks wrong, switch off Clear and Fill and reopen the popup before re-enabling the style. Clicks in transparent gaps may pass through.

The x64 build was cross-compiled and tested in Wine with a simulated popup, status strip and stand-in helper. The simulation covered stroke placement, transparency, restoring the popup and changing themes. It cannot verify Windows foreground contrast or hover behavior. Actual Windows 11 26H2, Explorer integration, the live notification icon, logon launch and RAM use remain unverified. To assess idle use, close settings and check both Subtle and TranslucentTB in Task Manager. Try opening Start, maximizing a window and restarting Explorer to check restoration. Verify Exit returns the normal taskbar.

## Sources

Subtle is written in Rust using windows-sys. G-Helper informed the portable tray workflow. The icon is a vector interpretation of the supplied Quiet Whisper Mark.

The engine folder contains the unmodified files from TranslucentTB 2026.4 portable x64 by the TranslucentTB contributors, licensed under GPLv3. See engine/LICENSE.md. The companion Subtle-0.13.5-source.zip includes TranslucentTB-2026.4-source.zip with its corresponding upstream sources.

- https://github.com/TranslucentTB/TranslucentTB/releases/tag/2026.4
- https://github.com/TranslucentTB/TranslucentTB/tree/2026.4
- SHA-256 of the upstream portable archive is 7c0007cc1a1a1f6a3124fee3551fc3653a301d3162aeba78ed9ecf4cdd16aea3

## Rebuild from the source package

Use Rust stable with the Windows x64 MSVC target in an x64 Visual Studio developer shell with Windows SDK rc.exe on PATH. Run cargo test, then cargo build --release --locked. Copy target/release/subtle.exe beside the engine folder. For the tested Linux cross-build, install Rust 1.90 and the x86_64-pc-windows-gnu target plus MinGW-w64 gcc and windres. Run cargo build --release --locked --target x86_64-pc-windows-gnu. The cross-build outputs are in target/x86_64-pc-windows-gnu/release. For either build, place subtle.exe at Subtle.exe in the portable folder and SubtleSettings.exe at engine/SubtleSettings.exe.
