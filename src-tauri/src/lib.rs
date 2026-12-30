mod codex_usage;
mod connection;
mod experience;
mod updates;

use codex_usage::{CodexUsage, FetchError};
use serde::Serialize;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, Rect, WindowEvent,
};

const POPOVER_LABEL: &str = "main";
const AUTO_REFRESH_INTERVAL: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Copy, Debug)]
struct TrayAnchor {
    center_x: f64,
    top_y: f64,
}

struct NativeMenus {
    open: MenuItem<tauri::Wry>,
    refresh: MenuItem<tauri::Wry>,
    settings: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
}

#[derive(Default)]
struct PopoverState {
    anchor: Mutex<Option<TrayAnchor>>,
    icon_size: Mutex<Option<TrayIconSize>>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum UsageStatus {
    Loading,
    Available { data: CodexUsage },
    Unavailable { message: String },
    Error { message: String },
    Stale { data: CodexUsage, message: String },
}

impl UsageStatus {
    fn data(&self) -> Option<&CodexUsage> {
        match self {
            Self::Available { data } | Self::Stale { data, .. } => Some(data),
            _ => None,
        }
    }
}

struct UsageStore {
    current: Mutex<UsageStatus>,
    refresh_in_progress: AtomicBool,
    next_refresh_at: Mutex<Instant>,
    tray_language: Mutex<TrayLanguage>,
    tray_mode: Mutex<TrayMode>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TrayLanguage {
    English,
    Italian,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TrayMode {
    Auto,
    FiveHours,
    Weekly,
}

impl TrayMode {
    fn from_mode(mode: &str) -> Self {
        match mode {
            "fiveHours" => Self::FiveHours,
            "weekly" => Self::Weekly,
            _ => Self::Auto,
        }
    }
}

impl TrayLanguage {
    fn from_language(language: &str) -> Self {
        if language.eq_ignore_ascii_case("it") || language.starts_with("it-") {
            Self::Italian
        } else {
            Self::English
        }
    }
}

impl Default for UsageStore {
    fn default() -> Self {
        Self {
            current: Mutex::new(UsageStatus::Loading),
            refresh_in_progress: AtomicBool::new(false),
            next_refresh_at: Mutex::new(Instant::now()),
            tray_language: Mutex::new(TrayLanguage::from_language(experience::system_language())),
            tray_mode: Mutex::new(TrayMode::Auto),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PopoverLayout {
    x: f64,
    y: f64,
    pointer_x: f64,
}

#[derive(Clone, Copy)]
struct WorkArea {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

fn calculate_popover_layout(
    anchor: TrayAnchor,
    window_width: f64,
    window_height: f64,
    work_area: WorkArea,
    scale_factor: f64,
) -> PopoverLayout {
    let edge_margin = 8.0 * scale_factor;
    let tray_gap = -4.0 * scale_factor;
    let min_x = work_area.left + edge_margin;
    let max_x = (work_area.left + work_area.width - window_width - edge_margin).max(min_x);
    let x = (anchor.center_x - window_width / 2.0).clamp(min_x, max_x);
    let min_y = work_area.top + edge_margin;
    let max_y = (work_area.top + work_area.height - window_height - edge_margin).max(min_y);
    let y = (anchor.top_y - window_height - tray_gap).clamp(min_y, max_y);
    let pointer_x =
        ((anchor.center_x - x) / scale_factor).clamp(31.0, window_width / scale_factor - 31.0);
    PopoverLayout { x, y, pointer_x }
}

fn update_tray_anchor(app: &AppHandle, pointer_x: f64, pointer_y: f64, rect: Rect) {
    let scale_factor = app
        .monitor_from_point(pointer_x, pointer_y)
        .ok()
        .flatten()
        .map(|monitor| monitor.scale_factor())
        .unwrap_or(1.0);
    let position = rect.position.to_physical::<f64>(scale_factor);
    let size = rect.size.to_physical::<f64>(scale_factor);
    let anchor = if size.width > 0.0 && size.height > 0.0 {
        TrayAnchor {
            center_x: position.x + size.width / 2.0,
            top_y: position.y,
        }
    } else {
        TrayAnchor {
            center_x: pointer_x,
            top_y: pointer_y - 12.0 * scale_factor,
        }
    };
    let icon_size = TrayIconSize::for_scale_factor(scale_factor);
    let changed = app
        .state::<PopoverState>()
        .icon_size
        .lock()
        .map(|mut last| last.replace(icon_size) != Some(icon_size))
        .unwrap_or(false);
    if changed {
        update_tray_usage(app, &get_usage_state(app.clone()));
    }
    if let Ok(mut stored_anchor) = app.state::<PopoverState>().anchor.lock() {
        *stored_anchor = Some(anchor);
    }
}

fn position_popover(app: &AppHandle, requested: Option<(f64, f64)>) -> Option<f64> {
    let window = app.get_webview_window(POPOVER_LABEL)?;
    let anchor = app
        .state::<PopoverState>()
        .anchor
        .lock()
        .ok()
        .and_then(|anchor| *anchor)?;
    let monitor = app
        .monitor_from_point(anchor.center_x, anchor.top_y)
        .ok()
        .flatten()
        .or_else(|| window.current_monitor().ok().flatten())?;
    let scale_factor = monitor.scale_factor();
    let work = monitor.work_area();
    let limit = (work.size.height as f64 / scale_factor - 32.0)
        .floor()
        .max(300.0);
    let size = if let Some((width, height)) = requested {
        LogicalSize::new(width, height.min(limit)).to_physical::<u32>(scale_factor)
    } else {
        let _ = window.emit("work-height", limit);
        window.outer_size().ok()?
    };
    let layout = calculate_popover_layout(
        anchor,
        size.width as f64,
        size.height as f64,
        WorkArea {
            left: work.position.x as f64,
            top: work.position.y as f64,
            width: work.size.width as f64,
            height: work.size.height as f64,
        },
        scale_factor,
    );
    let position = PhysicalPosition::new(layout.x.round() as i32, layout.y.round() as i32);
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn SetWindowPos(
                hwnd: *mut std::ffi::c_void,
                after: *mut std::ffi::c_void,
                x: i32,
                y: i32,
                width: i32,
                height: i32,
                flags: u32,
            ) -> i32;
        }
        let hwnd = window.hwnd().ok()?;
        // SAFETY: live Tauri HWND on the window thread. SWP_NOZORDER | SWP_NOACTIVATE
        // keeps focus and stacking intact during the single move/resize operation.
        if unsafe {
            SetWindowPos(
                hwnd.0,
                std::ptr::null_mut(),
                position.x,
                position.y,
                size.width as i32,
                size.height as i32,
                0x0004 | 0x0010,
            )
        } == 0
        {
            return None;
        }
    }
    #[cfg(not(windows))]
    {
        window.set_size(size).ok()?;
        window.set_position(position).ok()?;
    }
    if requested.is_none() {
        let _ = window.emit("popover-pointer", layout.pointer_x);
    }
    Some(layout.pointer_x)
}

#[tauri::command]
fn hide_popover(app: AppHandle) -> Result<(), String> {
    let _ = app.emit("widget-visible", false);
    app.get_webview_window(POPOVER_LABEL)
        .ok_or_else(|| "popover window unavailable".to_string())?
        .hide()
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn sync_popover_geometry(app: AppHandle, width: f64, height: f64) -> Result<f64, String> {
    if !(340.0..=420.0).contains(&width) || !(300.0..=760.0).contains(&height) {
        return Err("popover dimensions outside safe bounds".to_string());
    }
    let window = app
        .get_webview_window(POPOVER_LABEL)
        .ok_or_else(|| "popover window unavailable".to_string())?;
    if let Some(pointer) = position_popover(&app, Some((width, height))) {
        return Ok(pointer);
    }
    window
        .set_size(LogicalSize::new(width, height))
        .map_err(|error| error.to_string())?;
    Ok(width / 2.0)
}

#[tauri::command]
fn get_usage_state(app: AppHandle) -> UsageStatus {
    app.state::<UsageStore>()
        .current
        .lock()
        .map(|state| state.clone())
        .unwrap_or_else(|_| UsageStatus::Error {
            message: "connection.error".into(),
        })
}

#[tauri::command]
async fn refresh_usage(app: AppHandle) -> UsageStatus {
    let app_for_refresh = app.clone();
    match tauri::async_runtime::spawn_blocking(move || refresh_usage_now(&app_for_refresh)).await {
        Ok(status) => status,
        Err(_) => {
            let status = UsageStatus::Error {
                message: "connection.error".into(),
            };
            publish_usage_status(&app, status.clone());
            status
        }
    }
}

#[tauri::command]
fn set_tray_language(app: AppHandle, language: String) {
    if let Ok(mut tray_language) = app.state::<UsageStore>().tray_language.lock() {
        *tray_language = TrayLanguage::from_language(&language);
    }
    if let Some(menu) = app.try_state::<NativeMenus>() {
        let lang = if language.starts_with("it") {
            "it"
        } else {
            "en"
        };
        let _ = menu.open.set_text(experience::text(lang, "tray.open"));
        let _ = menu
            .refresh
            .set_text(experience::text(lang, "common.refresh"));
        let _ = menu
            .settings
            .set_text(experience::text(lang, "menu.settings"));
        let _ = menu.quit.set_text(experience::text(lang, "menu.quit"));
    }
    let status = get_usage_state(app.clone());
    update_tray_usage(&app, &status);
}

#[tauri::command]
fn set_tray_mode(app: AppHandle, mode: String) {
    if let Ok(mut tray_mode) = app.state::<UsageStore>().tray_mode.lock() {
        *tray_mode = TrayMode::from_mode(&mode);
    }
    let status = get_usage_state(app.clone());
    update_tray_usage(&app, &status);
}

fn quit_application(app: &AppHandle) {
    codex_usage::terminate_active_child();
    app.exit(0);
}

#[tauri::command]
fn quit_application_command(app: AppHandle) -> Result<(), String> {
    let app_for_exit = app.clone();
    app.run_on_main_thread(move || quit_application(&app_for_exit))
        .map_err(|error| error.to_string())
}

fn toggle_popover(app: &AppHandle) {
    let Some(window) = app.get_webview_window(POPOVER_LABEL) else {
        return;
    };

    if window.is_visible().unwrap_or(false) {
        let _ = window.emit("widget-visible", false);
        let _ = window.hide();
        return;
    }

    show_popover(app);
}

fn show_popover(app: &AppHandle) {
    let Some(window) = app.get_webview_window(POPOVER_LABEL) else {
        return;
    };

    let _ = position_popover(app, None);
    let _ = window.emit("widget-visible", true);
    let _ = window.show();
    let _ = window.set_focus();
}

const GLYPHS_3X5: [[u8; 15]; 10] = [
    [1, 1, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 1, 1, 1],
    [0, 1, 0, 1, 1, 0, 0, 1, 0, 0, 1, 0, 1, 1, 1],
    [1, 1, 1, 0, 0, 1, 1, 1, 1, 1, 0, 0, 1, 1, 1],
    [1, 1, 1, 0, 0, 1, 0, 1, 1, 0, 0, 1, 1, 1, 1],
    [1, 0, 1, 1, 0, 1, 1, 1, 1, 0, 0, 1, 0, 0, 1],
    [1, 1, 1, 1, 0, 0, 1, 1, 1, 0, 0, 1, 1, 1, 1],
    [1, 1, 1, 1, 0, 0, 1, 1, 1, 1, 0, 1, 1, 1, 1],
    [1, 1, 1, 0, 0, 1, 0, 1, 0, 0, 1, 0, 0, 1, 0],
    [1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1],
    [1, 1, 1, 1, 0, 1, 1, 1, 1, 0, 0, 1, 1, 1, 1],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TrayIconSize {
    Px16,
    Px20,
    Px24,
    Px28,
    Px32,
}

impl TrayIconSize {
    fn pixels(self) -> usize {
        match self {
            Self::Px16 => 16,
            Self::Px20 => 20,
            Self::Px24 => 24,
            Self::Px28 => 28,
            Self::Px32 => 32,
        }
    }

    fn for_scale_factor(scale_factor: f64) -> Self {
        if scale_factor <= 1.0 {
            Self::Px16
        } else if scale_factor <= 1.25 {
            Self::Px20
        } else if scale_factor <= 1.5 {
            Self::Px24
        } else if scale_factor <= 1.75 {
            Self::Px28
        } else {
            Self::Px32
        }
    }
}

struct TrayRaster {
    rgba: Vec<u8>,
    size: usize,
}

fn set_mask_pixel(mask: &mut [bool], size: usize, x: i32, y: i32) {
    if x >= 0 && y >= 0 && x < size as i32 && y < size as i32 {
        mask[y as usize * size + x as usize] = true;
    }
}

fn stamp_digit(
    mask: &mut [bool],
    size: usize,
    digit: u8,
    origin_x: i32,
    origin_y: i32,
    scale_x: i32,
    scale_y: i32,
) {
    for row in 0..5 {
        for column in 0..3 {
            if GLYPHS_3X5[digit as usize][row * 3 + column] == 0 {
                continue;
            }
            for offset_y in 0..scale_y {
                for offset_x in 0..scale_x {
                    set_mask_pixel(
                        mask,
                        size,
                        origin_x + column as i32 * scale_x + offset_x,
                        origin_y + row as i32 * scale_y + offset_y,
                    );
                }
            }
        }
    }
}

fn paint_number(buffer: &mut [u8], mask: &[bool], size: usize) {
    // A continuous dark field preserves the negative space between strokes
    // even on pale or translucent taskbars. Leave the outside transparent.
    let mut bounds = (size, size, 0, 0);
    for (i, &lit) in mask.iter().enumerate() {
        if lit {
            bounds.0 = bounds.0.min(i % size);
            bounds.1 = bounds.1.min(i / size);
            bounds.2 = bounds.2.max(i % size);
            bounds.3 = bounds.3.max(i / size);
        }
    }
    let left = bounds.0.saturating_sub(1);
    let top = bounds.1.saturating_sub(1);
    let right = (bounds.2 + 1).min(size - 1);
    let bottom = (bounds.3 + 1).min(size - 1);
    for y in top..=bottom {
        for x in left..=right {
            let i = y * size + x;
            if mask[i] {
                buffer[4 * i..4 * i + 4].copy_from_slice(&[255; 4]);
            } else if (x != left && x != right) || (y != top && y != bottom) {
                buffer[4 * i..4 * i + 4].copy_from_slice(&[20, 20, 20, 250]);
            }
        }
    }
}

// A dedicated condensed 100 keeps both counters open on the 16px grid.
// (one width, zero width, stroke, spacing, height), all integer physical pixels.
fn stamp_hundred(mask: &mut [bool], size: usize) {
    let (one, zero, stroke, gap, height): (i32, i32, i32, i32, i32) = match size {
        16 => (4, 4, 1, 1, 11),
        20 => (4, 6, 2, 1, 12),
        24 => (4, 7, 2, 2, 15),
        28 => (5, 8, 2, 2, 17),
        _ => (6, 9, 3, 2, 20),
    };
    let left = (size as i32 - one - 2 * (gap + zero)) / 2;
    let top = (size as i32 - height) / 2;
    for y in 0..height {
        for x in 0..one {
            let stem = (one - stroke + 1) / 2;
            if (x >= stem && x < stem + stroke)
                || (x < stem && y >= stroke && y < stroke * 2)
                || y >= height - stroke
            {
                set_mask_pixel(mask, size, left + x, top + y);
            }
        }
        for start in [left + one + gap, left + one + 2 * gap + zero] {
            for x in 0..zero {
                if x < stroke || x >= zero - stroke || y < stroke || y >= height - stroke {
                    set_mask_pixel(mask, size, start + x, top + y);
                }
            }
        }
    }
}

fn stamp_single_tray_value(mask: &mut [bool], size: usize, value: u8) {
    if value == 100 {
        return stamp_hundred(mask, size);
    }
    let digits = if value >= 10 {
        vec![value / 10, value % 10]
    } else {
        vec![value]
    };
    let (scale_x, scale_y) = match (size, digits.len()) {
        (16, 1) => (3, 3),
        (16, 2) => (2, 2),
        (20, 1) => (3, 3),
        (20, 2) => (2, 3),
        (24, 1) => (4, 4),
        (24, 2) => (3, 3),
        (28, 1) => (5, 5),
        (28, 2) => (3, 4),
        (32, 1) => (5, 5),
        (32, 2) => (4, 4),
        _ => (1, 1),
    };
    let gap = if size >= 24 { 2 } else { 1 };
    let total_width = digits.len() as i32 * 3 * scale_x + (digits.len() as i32 - 1) * gap;
    let total_height = 5 * scale_y;
    let origin_x = (size as i32 - total_width) / 2;
    let origin_y = (size as i32 - total_height) / 2;
    for (index, digit) in digits.into_iter().enumerate() {
        stamp_digit(
            mask,
            size,
            digit,
            origin_x + index as i32 * (3 * scale_x + gap),
            origin_y,
            scale_x,
            scale_y,
        );
    }
}

fn render_tray_raster(value: u8, icon_size: TrayIconSize) -> TrayRaster {
    let size = icon_size.pixels();
    let mut rgba = vec![0_u8; size * size * 4];
    let mut number_mask = vec![false; size * size];
    stamp_single_tray_value(&mut number_mask, size, value.min(100));
    paint_number(&mut rgba, &number_mask, size);
    TrayRaster { rgba, size }
}

fn render_tray_icon(value: u8, icon_size: TrayIconSize) -> Image<'static> {
    let raster = render_tray_raster(value, icon_size);
    Image::new_owned(raster.rgba, raster.size as u32, raster.size as u32)
}

fn render_unavailable_tray_icon(icon_size: TrayIconSize) -> Image<'static> {
    let size = icon_size.pixels();
    let mut rgba = vec![0_u8; size * size * 4];
    let mut mask = vec![false; size * size];
    let scale = match size {
        16 | 20 => 1,
        24 | 28 => 2,
        32 => 3,
        _ => 1,
    };
    let dash_width = 4 * scale;
    let gap = scale + 1;
    let total_width = dash_width * 2 + gap;
    let origin_x = (size as i32 - total_width) / 2;
    let origin_y = size as i32 / 2 - scale / 2;
    for dash in 0..2 {
        for y in 0..scale {
            for x in 0..dash_width {
                set_mask_pixel(
                    &mut mask,
                    size,
                    origin_x + dash * (dash_width + gap) + x,
                    origin_y + y,
                );
            }
        }
    }
    paint_number(&mut rgba, &mask, size);
    Image::new_owned(rgba, size as u32, size as u32)
}

fn tray_icon_size(app: &AppHandle) -> TrayIconSize {
    app.primary_monitor()
        .ok()
        .flatten()
        .map(|monitor| TrayIconSize::for_scale_factor(monitor.scale_factor()))
        .unwrap_or(TrayIconSize::Px16)
}

fn tray_values(status: &UsageStatus) -> Option<(Option<u8>, Option<u8>)> {
    let data = status.data()?;
    Some((
        data.weekly.as_ref().map(|w| w.remaining_percent),
        data.five_hours.as_ref().map(|w| w.remaining_percent),
    ))
}

fn tray_value(data: &CodexUsage, mode: TrayMode) -> Option<u8> {
    match mode {
        TrayMode::Auto => Some(data.limiting_window.remaining_percent),
        TrayMode::FiveHours => data
            .five_hours
            .as_ref()
            .map(|window| window.remaining_percent),
        TrayMode::Weekly => data.weekly.as_ref().map(|window| window.remaining_percent),
    }
}

fn update_tray_usage(app: &AppHandle, status: &UsageStatus) {
    let language = app
        .state::<UsageStore>()
        .tray_language
        .lock()
        .map(|v| *v)
        .unwrap_or(TrayLanguage::English);
    let lang = if language == TrayLanguage::Italian {
        "it"
    } else {
        "en"
    };
    let Some(tray) = app.tray_by_id("meroa-tray") else {
        return;
    };
    let size = app
        .state::<PopoverState>()
        .icon_size
        .lock()
        .ok()
        .and_then(|size| *size)
        .unwrap_or_else(|| tray_icon_size(app));
    if let (Some(data), Some((weekly, five_hours))) = (status.data(), tray_values(status)) {
        let mode = app
            .state::<UsageStore>()
            .tray_mode
            .lock()
            .map(|value| *value)
            .unwrap_or(TrayMode::Auto);
        let value = tray_value(data, mode);
        let format =
            |quota: Option<u8>| quota.map(|v| format!("{v}%")).unwrap_or_else(|| "—".into());
        let mut tooltip = experience::text(lang, "tray.usage")
            .replace("{fiveHours}%", &format(five_hours))
            .replace("{weekly}%", &format(weekly));
        if matches!(status, UsageStatus::Stale { .. }) {
            tooltip.push_str(&format!("\n{}", experience::text(lang, "state.stale")));
        }
        let _ = tray.set_icon(Some(
            value
                .map(|value| render_tray_icon(value, size))
                .unwrap_or_else(|| render_unavailable_tray_icon(size)),
        ));
        let _ = tray.set_tooltip(Some(tooltip));
    } else {
        let _ = tray.set_icon(Some(render_unavailable_tray_icon(size)));
        let _ = tray.set_tooltip(Some(experience::text(lang, "tray.unavailable")));
    }
}

fn publish_usage_status(app: &AppHandle, status: UsageStatus) {
    if let Ok(mut current) = app.state::<UsageStore>().current.lock() {
        *current = status.clone();
    }
    update_tray_usage(app, &status);
    let _ = app.emit("usage-updated", status);
}

fn failed_usage_status(previous: UsageStatus, error: FetchError) -> UsageStatus {
    if let Some(data) = previous.data().cloned().filter(|_| {
        !matches!(
            error,
            FetchError::SignInRequired | FetchError::OtherAuth | FetchError::Missing
        )
    }) {
        return UsageStatus::Stale {
            data,
            message: error.message().into(),
        };
    }
    match error {
        FetchError::Unavailable
        | FetchError::Missing
        | FetchError::SignInRequired
        | FetchError::OtherAuth => UsageStatus::Unavailable {
            message: error.message().into(),
        },
        _ => UsageStatus::Error {
            message: error.message().into(),
        },
    }
}

fn reset_auto_refresh(store: &UsageStore) {
    if let Ok(mut deadline) = store.next_refresh_at.lock() {
        *deadline = Instant::now() + AUTO_REFRESH_INTERVAL;
    }
}

fn auto_refresh_due(store: &UsageStore, now: Instant) -> bool {
    store
        .next_refresh_at
        .lock()
        .map(|deadline| now >= *deadline)
        .unwrap_or(false)
}

fn refresh_usage_now(app: &AppHandle) -> UsageStatus {
    let store = app.state::<UsageStore>();
    if app
        .state::<connection::ConnectionStore>()
        .busy
        .load(Ordering::Acquire)
    {
        return get_usage_state(app.clone());
    }
    if store.refresh_in_progress.swap(true, Ordering::AcqRel) {
        return store
            .current
            .lock()
            .map(|state| state.clone())
            .unwrap_or_else(|_| UsageStatus::Error {
                message: "connection.error".into(),
            });
    }

    let _ = app.emit("usage-sync", true);
    let previous = store
        .current
        .lock()
        .map(|state| state.clone())
        .unwrap_or(UsageStatus::Loading);
    let status = match codex_usage::fetch_usage() {
        Ok(data) => UsageStatus::Available { data },
        Err(error) => failed_usage_status(previous, error),
    };
    store.refresh_in_progress.store(false, Ordering::Release);
    let _ = app.emit("usage-sync", false);
    reset_auto_refresh(&store);
    publish_usage_status(app, status.clone());
    status
}

fn start_usage_refresh(app: AppHandle) {
    thread::spawn(move || {
        // Startup always loads a real snapshot immediately; subsequent calls share
        // the same guarded refresh path as manual refreshes.
        refresh_usage_now(&app);
        loop {
            thread::sleep(Duration::from_secs(1));
            if auto_refresh_due(&app.state::<UsageStore>(), Instant::now()) {
                refresh_usage_now(&app);
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Single-instance must initialize before every other plugin so a second launch
        // exits before it can initialize services or create a tray icon.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            show_popover(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None::<Vec<&str>>,
        ))
        .manage(PopoverState::default())
        .manage(UsageStore::default())
        .manage(connection::ConnectionStore::default())
        .manage(experience::ExperienceStore::default())
        .manage(updates::UpdateStore::default())
        .invoke_handler(tauri::generate_handler![
            experience::system_language,
            experience::set_onboarding_active,
            connection::get_connection_state,
            connection::check_connection,
            connection::start_chatgpt_login,
            connection::cancel_chatgpt_login,
            connection::reopen_chatgpt_login,
            connection::open_codex_setup,
            hide_popover,
            sync_popover_geometry,
            get_usage_state,
            refresh_usage,
            set_tray_language,
            set_tray_mode,
            quit_application_command,
            updates::get_update_state,
            updates::check_for_update,
            updates::set_automatic_update_checks,
            updates::open_update_download
        ])
        .setup(|app| {
            let tray_icon_size = tray_icon_size(app.handle());
            let lang = experience::system_language();
            let open = MenuItem::with_id(
                app,
                "open",
                experience::text(lang, "tray.open"),
                true,
                None::<&str>,
            )?;
            let refresh = MenuItem::with_id(
                app,
                "refresh",
                experience::text(lang, "common.refresh"),
                true,
                None::<&str>,
            )?;
            let settings = MenuItem::with_id(
                app,
                "settings",
                experience::text(lang, "menu.settings"),
                true,
                None::<&str>,
            )?;
            let separator = PredefinedMenuItem::separator(app)?;
            let quit = MenuItem::with_id(
                app,
                "quit",
                experience::text(lang, "menu.quit"),
                true,
                None::<&str>,
            )?;
            let menu = Menu::with_items(app, &[&open, &refresh, &settings, &separator, &quit])?;

            app.manage(NativeMenus {
                open: open.clone(),
                refresh: refresh.clone(),
                settings: settings.clone(),
                quit: quit.clone(),
            });
            TrayIconBuilder::with_id("meroa-tray")
                .tooltip("MEROA — Loading Codex usage")
                .icon(render_unavailable_tray_icon(tray_icon_size))
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        position,
                        rect,
                        ..
                    } = event
                    {
                        update_tray_anchor(tray.app_handle(), position.x, position.y, rect);
                        toggle_popover(tray.app_handle());
                    } else if let TrayIconEvent::Click { position, rect, .. }
                    | TrayIconEvent::Enter { position, rect, .. }
                    | TrayIconEvent::Move { position, rect, .. } = event
                    {
                        update_tray_anchor(tray.app_handle(), position.x, position.y, rect);
                    }
                })
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => toggle_popover(app),
                    "refresh" => {
                        let app = app.clone();
                        thread::spawn(move || {
                            refresh_usage_now(&app);
                        });
                    }
                    "settings" => {
                        show_popover(app);
                        let _ = app.emit("navigate-settings", ());
                    }
                    "quit" => {
                        quit_application(app);
                    }
                    _ => {}
                })
                .build(app)?;

            if let Some(window) = app.get_webview_window(POPOVER_LABEL) {
                let window_for_events = window.clone();
                window.on_window_event(move |event| match event {
                    WindowEvent::Focused(false) => {
                        // WebView2 can briefly move keyboard focus to a child HWND
                        // while replacing controls. Only dismiss on actual deactivation.
                        let widget = window_for_events.clone();
                        tauri::async_runtime::spawn(async move {
                            tokio::time::sleep(Duration::from_millis(80)).await;
                            let handle = widget.app_handle().clone();
                            let _ = handle.run_on_main_thread(move || {
                                if widget
                                    .app_handle()
                                    .state::<experience::ExperienceStore>()
                                    .0
                                    .load(Ordering::Acquire)
                                    || !widget.is_visible().unwrap_or(false)
                                {
                                    return;
                                }
                                #[cfg(windows)]
                                {
                                    #[link(name = "user32")]
                                    extern "system" {
                                        fn GetForegroundWindow() -> *mut std::ffi::c_void;
                                    }
                                    // SAFETY: no parameters or ownership transfer, compare only.
                                    let foreground = unsafe { GetForegroundWindow() };
                                    if widget.hwnd().is_ok_and(|hwnd| hwnd.0 == foreground) {
                                        return;
                                    }
                                }
                                #[cfg(not(windows))]
                                if widget.is_focused().unwrap_or(true) {
                                    return;
                                }
                                let _ = widget.emit("widget-visible", false);
                                let _ = widget.hide();
                            });
                        });
                    }
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let _ = window_for_events.emit("widget-visible", false);
                        let _ = window_for_events.hide();
                    }
                    _ => {}
                });
            }
            start_usage_refresh(app.handle().clone());
            updates::start(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building MEROA")
        .run(|_, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                codex_usage::terminate_active_child();
            }
        });
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, time::Instant};

    use super::{
        auto_refresh_due, calculate_popover_layout,
        codex_usage::{CodexUsage, LimitingWindow, WindowKind},
        failed_usage_status, render_tray_raster, tray_value, tray_values, TrayAnchor, TrayIconSize,
        TrayMode, UsageStatus, UsageStore, WorkArea,
    };

    #[test]
    fn tray_renderer_covers_values_and_native_sizes() {
        for size in [
            TrayIconSize::Px16,
            TrayIconSize::Px20,
            TrayIconSize::Px24,
            TrayIconSize::Px28,
            TrayIconSize::Px32,
        ] {
            for value in 0..=100 {
                let raster = render_tray_raster(value, size);
                assert_eq!(raster.rgba.len(), size.pixels() * size.pixels() * 4);
                let (pixels, remainder) = raster.rgba.as_chunks::<4>();
                assert!(remainder.is_empty());
                assert!(pixels.iter().any(|pixel| pixel[3] == 255));
                assert!(pixels.iter().any(|pixel| pixel[3] == 0));
            }
        }
    }

    #[test]
    fn hundred_has_three_separate_glyphs_at_all_scales() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let raster = render_tray_raster(100, TrayIconSize::for_scale_factor(scale));
            let ink =
                |x: usize| (0..raster.size).any(|y| raster.rgba[(y * raster.size + x) * 4] == 255);
            let starts = (0..raster.size)
                .filter(|&x| ink(x) && (x == 0 || !ink(x - 1)))
                .count();
            assert_eq!(starts, 3);
            assert!(!ink(0) && !ink(raster.size - 1));
        }
    }

    #[test]
    fn tray_size_tracks_windows_dpi_scale() {
        assert_eq!(TrayIconSize::for_scale_factor(1.0), TrayIconSize::Px16);
        assert_eq!(TrayIconSize::for_scale_factor(1.25), TrayIconSize::Px20);
        assert_eq!(TrayIconSize::for_scale_factor(1.5), TrayIconSize::Px24);
        assert_eq!(TrayIconSize::for_scale_factor(1.75), TrayIconSize::Px28);
        assert_eq!(TrayIconSize::for_scale_factor(2.0), TrayIconSize::Px32);
    }

    #[test]
    fn tray_values_keep_weekly_first_and_five_hours_second() {
        let status = UsageStatus::Available {
            data: CodexUsage {
                five_hours: Some(super::codex_usage::UsageWindow {
                    kind: WindowKind::FiveHours,
                    used_percent: 13.0,
                    remaining_percent: 87,
                    resets_at: None,
                }),
                weekly: Some(super::codex_usage::UsageWindow {
                    kind: WindowKind::Weekly,
                    used_percent: 65.0,
                    remaining_percent: 35,
                    resets_at: None,
                }),
                credits: None,
                limiting_window: LimitingWindow {
                    kind: WindowKind::Weekly,
                    remaining_percent: 23,
                    resets_at: None,
                },
                fetched_at: 123,
            },
        };
        assert_eq!(tray_values(&status), Some((Some(35), Some(87))));
        let data = status.data().unwrap();
        assert_eq!(tray_value(data, TrayMode::Auto), Some(23));
        assert_eq!(tray_value(data, TrayMode::FiveHours), Some(87));
        assert_eq!(tray_value(data, TrayMode::Weekly), Some(35));
        assert_eq!(tray_values(&UsageStatus::Loading), None);
        for weekly in [true, false] {
            let mut single = data.clone();
            if weekly {
                single.five_hours = None;
            } else {
                single.weekly = None;
            }
            let remaining = if weekly { 35 } else { 87 };
            single.limiting_window.remaining_percent = remaining;
            assert_eq!(tray_value(&single, TrayMode::Auto), Some(remaining));
            assert_eq!(
                tray_value(
                    &single,
                    if weekly {
                        TrayMode::FiveHours
                    } else {
                        TrayMode::Weekly
                    }
                ),
                None
            );
            assert_eq!(
                tray_values(&UsageStatus::Available { data: single }),
                Some(if weekly {
                    (Some(35), None)
                } else {
                    (None, Some(87))
                })
            );
        }
    }

    #[test]
    fn failed_refresh_marks_cached_usage_stale_and_auth_loss_discards_it() {
        let data = CodexUsage {
            five_hours: None,
            weekly: None,
            credits: None,
            limiting_window: LimitingWindow {
                kind: WindowKind::Weekly,
                remaining_percent: 70,
                resets_at: None,
            },
            fetched_at: 123,
        };
        assert!(matches!(
            failed_usage_status(
                UsageStatus::Available { data: data.clone() },
                super::FetchError::Network
            ),
            UsageStatus::Stale { .. }
        ));
        assert!(matches!(
            failed_usage_status(
                UsageStatus::Available { data },
                super::FetchError::SignInRequired
            ),
            UsageStatus::Unavailable { .. }
        ));
    }

    #[test]
    fn automatic_refresh_is_due_only_at_its_scheduled_deadline() {
        let store = UsageStore::default();
        assert!(auto_refresh_due(&store, Instant::now()));
        super::reset_auto_refresh(&store);
        assert!(!auto_refresh_due(&store, Instant::now()));
    }

    #[test]
    #[ignore = "manual visual QA artifact"]
    fn export_tray_preview_matrix() {
        const SCALE: usize = 1;
        const CELL_ICON_SIZE: usize = 32 * SCALE;
        const CELL_GAP: usize = 8;
        const CELL_WIDTH: usize = CELL_ICON_SIZE * 2 + CELL_GAP;
        const CELL_HEIGHT: usize = CELL_ICON_SIZE + CELL_GAP;
        let values = 0u8..=100;
        let sizes = [
            TrayIconSize::Px16,
            TrayIconSize::Px20,
            TrayIconSize::Px24,
            TrayIconSize::Px28,
            TrayIconSize::Px32,
        ];
        let width = CELL_WIDTH * sizes.len();
        let height = CELL_HEIGHT * values.len();
        let mut rgb = vec![28_u8; width * height * 3];

        for (row, value) in values.enumerate() {
            for (column, size) in sizes.into_iter().enumerate() {
                let raster = render_tray_raster(value, size);
                let icon_extent = raster.size * SCALE;
                let top = row * CELL_HEIGHT + (CELL_ICON_SIZE - icon_extent) / 2;
                let left = column * CELL_WIDTH + (CELL_ICON_SIZE - icon_extent) / 2;
                for light_background in [false, true] {
                    let panel_left = left
                        + if light_background {
                            CELL_ICON_SIZE + CELL_GAP
                        } else {
                            0
                        };
                    let background = if light_background { 242_u8 } else { 28_u8 };
                    for y in 0..icon_extent {
                        for x in 0..icon_extent {
                            let source_x = x / SCALE;
                            let source_y = y / SCALE;
                            let source = (source_y * raster.size + source_x) * 4;
                            let alpha = raster.rgba[source + 3] as u16;
                            let destination = ((top + y) * width + panel_left + x) * 3;
                            for channel in 0..3 {
                                rgb[destination + channel] =
                                    ((raster.rgba[source + channel] as u16 * alpha
                                        + background as u16 * (255 - alpha))
                                        / 255) as u8;
                            }
                        }
                    }
                }
            }
        }

        let output = std::env::var_os("MEROA_TRAY_PREVIEW")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("target/tray-preview.bmp"));
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).expect("create tray preview directory");
        }
        let row_stride = (width * 3 + 3) & !3;
        let pixel_bytes = row_stride * height;
        let mut bmp = Vec::with_capacity(54 + pixel_bytes);
        bmp.extend(b"BM");
        bmp.extend(((54 + pixel_bytes) as u32).to_le_bytes());
        bmp.extend([0_u8; 4]);
        bmp.extend(54_u32.to_le_bytes());
        bmp.extend(40_u32.to_le_bytes());
        bmp.extend((width as i32).to_le_bytes());
        bmp.extend((height as i32).to_le_bytes());
        bmp.extend(1_u16.to_le_bytes());
        bmp.extend(24_u16.to_le_bytes());
        bmp.extend([0_u8; 24]);
        for row in (0..height).rev() {
            let start = row * width * 3;
            let (pixels, remainder) = rgb[start..start + width * 3].as_chunks::<3>();
            assert!(remainder.is_empty());
            for pixel in pixels {
                bmp.extend([pixel[2], pixel[1], pixel[0]]);
            }
            bmp.extend(std::iter::repeat_n(0, row_stride - width * 3));
        }
        fs::write(&output, bmp).expect("write tray preview");
        println!("{}", output.display());
    }

    #[test]
    fn popover_layout_tracks_anchor_across_supported_dpi_scales() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let width = 388.0 * scale;
            let height = 592.0 * scale;
            let anchor = TrayAnchor {
                center_x: 1800.0 * scale,
                top_y: 1040.0 * scale,
            };
            let layout = calculate_popover_layout(
                anchor,
                width,
                height,
                WorkArea {
                    left: 0.0,
                    top: 0.0,
                    width: 1920.0 * scale,
                    height: 1040.0 * scale,
                },
                scale,
            );
            assert!((layout.pointer_x - 276.0).abs() < 0.01);
            assert!(layout.x + width <= 1912.0 * scale + 0.01);
            assert!(layout.y >= 8.0 * scale);
        }
    }
}
