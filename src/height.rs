// CPUI sizes the client in logical pixels. The work area excludes the taskbar.
#[cfg(any(windows, test))]
pub(crate) fn settings_height(work_height: i32, dpi: u32) -> i32 {
    if work_height <= 0 || dpi == 0 {
        return 688;
    }
    let logical = i64::from(work_height) * 96 / i64::from(dpi);
    (logical - 56).clamp(300, 688) as i32
}
