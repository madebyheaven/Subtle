# Subtle 0.5 · Windows 11 x64 preview

## Automatic appearance

Subtle follows the current Windows system mode on launch and while settings are open. In Settings → Personalization → Colors → Custom, the Windows mode takes priority over the app mode. If Windows provides only an app preference, Subtle uses it. Without either preference, the window opens in light mode. Changing the theme preserves your saved taskbar and popup colors.

This release modifies the bundled CPUI Windows appearance reader to use the system preference first. Its existing notification watcher handles live changes without polling. Dark → light → dark switching was verified in a single open window under Wine with the app preference fixed to light.

## Updating from earlier versions

Choose Exit Subtle in the old copy. Extract this release over the same folder to keep your startup path and Subtle.ini. Previous color choices carry over. The old tray width is ignored.

## First run

1. Extract the entire ZIP to a writable folder you'll keep, such as a folder in Documents. Keep the engine folder beside Subtle.exe.
2. Close any existing TranslucentTB instance and other taskbar stylers. Run Subtle.exe. A regular user account is sufficient. The build is unsigned.
3. Turn on Clear to remove the full-width taskbar background. Turn it off to restore the saved color. Click the enabled color swatch to pick a new color or enter a hex code. Clear is on by default for new users.
4. Open the arrow next to the status icons to see the hidden apps. Border and Fill apply only to that popup. With both off, the popup keeps its Windows appearance. Clear affects only the taskbar. The settings preview is illustrative.
5. Changes save immediately. Close settings with X to keep Subtle running in the tray. Update is disabled in this version. Click the icon to reopen settings, or right-click for settings and Exit. Windows may put the icon in the overflow menu. Reset style keeps your startup preference.

## Startup and removal

Run on startup is opt-in. It writes a quoted path and --tray to the current user's Software\Microsoft\Windows\CurrentVersion\Run entry named Subtle. This starts at sign-in without a settings window. Turn it off before moving or deleting the folder. Re-enable it from the new location after moving. No service or scheduled task is installed.

Exit Subtle closes the helper and removes the custom surfaces. If a crash leaves the bundled TranslucentTB running, end that copy through Task Manager before reopening. Restart Windows Explorer from Task Manager if the appearance does not reset. Subtle.ini and engine/settings.json are local generated files. Subtle rewrites the helper settings.

## Compatibility and testing

The settings window uses the supplied CPUI dev framework, with Inter fonts. A separate Subtle.exe --settings process runs only while settings are open, freeing its renderer and fonts on close. See licenses for acknowledgments. The Win32 tray icon and its system menu stay available. The separate TranslucentTB process handles the XAML taskbar through its Explorer integration. It uses the Windows packages Microsoft.VCLibs.140.00 x64 (14.0.33519.0 or later) and Microsoft.UI.Xaml.2.8 x64 (8.2501.31001.0 or later). If the helper reports a missing package, update the Microsoft Store frameworks. The application does not download prerequisites.

Subtle leaves status text and icons under Windows control. Changing the popup style does not rewrite taskbar appearance. After the background changes, Subtle requests a repaint from Explorer. Foreground contrast still depends on Windows theme and wallpaper.

A click-through layer supplies the popup border and translucent fill. Subtle uses Windows UI Automation to locate app icons and leaves their original backgrounds visible in small cutouts. If icon positions are unavailable, a standard grid is used and empty slots may be visible. If neither method works, Subtle skips the fill to avoid obscuring icons. Modified Explorer layouts may affect positioning.

The x64 release was cross-compiled and the settings lifecycle was smoke-tested under Wine with a simulated popup, status strip and stand-in helper. The status strip was pixel-identical across all four popup styles. The reported hover issue could not be reproduced against real Explorer here. Actual Windows 11 26H2, Explorer integration, the live notification icon, logon launch and RAM use remain unverified. To assess idle use, close settings and check both Subtle and TranslucentTB in Task Manager. Try opening Start, maximizing a window and restarting Explorer to check restoration. Verify Exit returns the normal taskbar.

## Sources

Subtle is written in Rust using windows-sys. G-Helper informed the portable tray workflow. The icon is a vector interpretation of the supplied Quiet Whisper Mark.

The engine folder contains the unmodified files from TranslucentTB 2026.4 portable x64 by the TranslucentTB contributors, licensed under GPLv3. See engine/LICENSE.md. The companion Subtle-0.5-source.zip includes TranslucentTB-2026.4-source.zip with its corresponding upstream sources.

- https://github.com/TranslucentTB/TranslucentTB/releases/tag/2026.4
- https://github.com/TranslucentTB/TranslucentTB/tree/2026.4
- SHA-256 of the upstream portable archive is 7c0007cc1a1a1f6a3124fee3551fc3653a301d3162aeba78ed9ecf4cdd16aea3

## Rebuild from the source package

Use Rust stable with the Windows x64 MSVC target in an x64 Visual Studio developer shell with Windows SDK rc.exe on PATH. Run cargo test, then cargo build --release --locked. Copy target/release/subtle.exe beside the engine folder. For the tested Linux cross-build, install Rust 1.90 and the x86_64-pc-windows-gnu target plus MinGW-w64 gcc and windres. Run cargo build --release --locked --target x86_64-pc-windows-gnu. The executable is in target/x86_64-pc-windows-gnu/release.
