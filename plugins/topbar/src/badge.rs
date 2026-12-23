//! topbar: unread badges on the app buttons (shares main.rs through `super::*`).
//! Apps report unread items two ways, and the hidden Explorer taskbar used to get both:
//! - ITaskbarList3::SetOverlayIcon (desktop apps): it goes to the window named by the "TaskbandHWND" property of the first
//!   Shell_TrayWnd, which is our host now; the host passes it here (`set_overlay`).
//! - Badge notifications (Store apps: WhatsApp, Phone Link...): Windows keeps them in its notification database. Read with
//!   the SQLite that ships with Windows (winsqlite3.dll), again only when the database file changed.
use super::*;
use std::ffi::{c_char, c_void};
use windows_sys::Win32::Graphics::GdiPlus::{
    GdipCreateFont, GdipCreateFontFamilyFromName, GdipCreateSolidFill, GdipCreateStringFormat, GdipDeleteBrush, GdipDeleteFont, GdipDeleteFontFamily,
    GdipDeleteStringFormat, GdipDrawString, GdipFillEllipse, GdipFillRectangle, GdipSetSmoothingMode, GdipSetStringFormatAlign, GdipSetStringFormatLineAlign,
    GdipSetTextRenderingHint, GpBrush, GpFont, GpFontFamily, GpGraphics, GpSolidFill, GpStringFormat, RectF, SmoothingModeAntiAlias, StringAlignmentCenter,
    TextRenderingHintAntiAliasGridFit, UnitPixel,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

/// ITaskbarList3::SetOverlayIcon arrives at the task band as this message: wParam the window, lParam the icon (null: cleared).
pub(crate) const SET_OVERLAY: u32 = WM_USER + 79;

/// What a button shows in its corner.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Mark {
    Count(u32), // a number of unread items
    Dot,        // a glyph badge (new message, alert...): something waits, no number
}

thread_local! {
    static OVERLAYS: RefCell<Vec<(HWND, HICON)>> = const { RefCell::new(Vec::new()) }; // our own copies
    static BADGES: RefCell<Vec<(String, Mark)>> = const { RefCell::new(Vec::new()) };  // lower-case app id -> badge
    static STAMP: Cell<u128> = const { Cell::new(0) }; // the database files' change times when BADGES was read
    static APP_OF: RefCell<HashMap<isize, String>> = RefCell::new(HashMap::new()); // window -> lower-case app id ("" none)
}

/// Keeps a copy of the overlay `icon` window `w` set (the caller owns the original); null clears it.
pub(crate) unsafe fn set_overlay(w: HWND, icon: HICON) {
    if IsWindow(w) == 0 {
        return;
    }
    let copy = if icon.is_null() { null_mut() } else { CopyIcon(icon) };
    if !icon.is_null() && copy.is_null() {
        return;
    }
    OVERLAYS.with_borrow_mut(|icons| {
        if let Some(i) = icons.iter().position(|&(h, _)| h == w) {
            drop_icon(icons.remove(i).1);
        }
        if !copy.is_null() {
            if icons.len() >= 512 {
                drop_icon(icons.remove(0).1);
            }
            remember_icon(copy); // a smooth copy: the Delphos bar draws it after the glass, like the app icons
            icons.push((w, copy));
        }
    });
    let bar = BAR.load(Relaxed) as HWND;
    if !bar.is_null() {
        InvalidateRect(bar, null(), 0);
    }
}

unsafe fn drop_icon(icon: HICON) {
    forget_icon(icon);
    DestroyIcon(icon);
}

/// The newest overlay icon of these windows, null if none set one.
pub(crate) fn overlay_for(wins: &[HWND]) -> HICON {
    OVERLAYS.with_borrow(|icons| icons.iter().rev().find(|(w, _)| wins.contains(w)).map_or(null_mut(), |&(_, icon)| icon))
}

/// Drops what belongs to closed windows.
pub(crate) unsafe fn prune() {
    OVERLAYS.with_borrow_mut(|icons| {
        icons.retain(|&(w, icon)| {
            let alive = IsWindow(w) != 0;
            if !alive {
                drop_icon(icon);
            }
            alive
        })
    });
    APP_OF.with_borrow_mut(|m| m.retain(|&w, _| IsWindow(w as HWND) != 0));
}

/// The badge of a button: its windows' apps, or the pinned app's id `pin_id` when none of its windows is open.
pub(crate) unsafe fn mark_for(wins: &[HWND], pin_id: &str) -> Option<Mark> {
    let ids: Vec<String> = if wins.is_empty() { vec![pin_id.to_lowercase()] } else { wins.iter().map(|&w| app_of(w)).collect() };
    BADGES.with_borrow(|b| b.iter().filter(|(id, _)| ids.iter().any(|x| !x.is_empty() && x == id)).map(|e| e.1).max_by_key(|m| match m {
        Mark::Count(n) => *n,
        Mark::Dot => 0,
    }))
}

/// For screenshots (`--preview bar`): app `id` shows badge `m`.
pub(crate) fn fake(id: &str, m: Mark) {
    BADGES.with_borrow_mut(|b| b.push((id.to_lowercase(), m)));
}

/// The app id of window `w`'s package (lower case), "" for a program that is not packaged. Remembered per window.
unsafe fn app_of(w: HWND) -> String {
    if let Some(id) = APP_OF.with_borrow(|m| m.get(&(w as isize)).cloned()) {
        return id;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(w, &mut pid);
    let id = aumid_of(pid).unwrap_or_else(|| win_aumid(w)).to_lowercase();
    APP_OF.with_borrow_mut(|m| m.insert(w as isize, id.clone()));
    id
}

/// The badge in a notification's payload: `<badge value="3"/>` is a count, `value="newMessage"` (any glyph) a dot,
/// "0" and "none" no badge.
pub(crate) fn parse(payload: &str) -> Option<Mark> {
    let rest = &payload[payload.find("value")? + 5..];
    let rest = rest.trim_start().strip_prefix('=')?.trim_start();
    let q = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let v = &rest[1..][..rest[1..].find(q)?];
    match v.parse::<u32>() {
        Ok(0) => None,
        Ok(n) => Some(Mark::Count(n)),
        Err(_) if v.eq_ignore_ascii_case("none") || v.is_empty() => None,
        Err(_) => Some(Mark::Dot),
    }
}

/// The text of a count as the taskbar shows it.
pub(crate) fn label(n: u32) -> String {
    if n > 99 { "99+".into() } else { n.to_string() }
}

/// Paints badge `m` on the top right corner of an app icon centered on (cx, cy), `size` px wide: a small pill in the
/// accent colour with the count in dark ink, its middle right on the icon's corner, or a dot when there is no number.
pub(crate) unsafe fn draw(g: *mut GpGraphics, cx: f32, cy: f32, size: f32, m: Mark) {
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let argb = |c: u32| 0xFF00_0000 | (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16 & 0xFF); // COLORREF -> ARGB
    let (fill, ink) = (argb(pal().accent), 0xFF10_1418);
    let (text, h) = match m {
        Mark::Count(n) => (label(n), (size * 0.4).max(sc(12) as f32)),
        Mark::Dot => (String::new(), (size * 0.24).max(sc(6) as f32)),
    };
    let w = h + (text.chars().count().max(1) - 1) as f32 * h * 0.38;
    // the middle of the pill a touch inside the icon's corner: it reads as the corner's, not as a second icon
    let (mx, my) = (cx + size * 0.5 - h * 0.18, cy - size * 0.5 + h * 0.18);
    let (l, t) = (mx + h / 2.0 - w, my - h / 2.0);
    let mut b: *mut GpSolidFill = null_mut();
    GdipCreateSolidFill(fill, &mut b);
    GdipFillEllipse(g, b as *mut GpBrush, l, t, h, h);
    GdipFillEllipse(g, b as *mut GpBrush, l + w - h, t, h, h);
    if w > h {
        GdipFillRectangle(g, b as *mut GpBrush, l + h / 2.0, t, w - h, h);
    }
    GdipDeleteBrush(b as *mut GpBrush);
    if text.is_empty() {
        return;
    }
    let (mut fam, mut font, mut fmt): (*mut GpFontFamily, *mut GpFont, *mut GpStringFormat) = (null_mut(), null_mut(), null_mut());
    if GdipCreateFontFamilyFromName(wide("Segoe UI Semibold").as_ptr(), null_mut(), &mut fam) == 0
        || GdipCreateFontFamilyFromName(wide("Segoe UI").as_ptr(), null_mut(), &mut fam) == 0
    {
        GdipCreateFont(fam, h * 0.68, 0, UnitPixel, &mut font);
        GdipCreateStringFormat(0, 0, &mut fmt);
        GdipSetStringFormatAlign(fmt, StringAlignmentCenter);
        GdipSetStringFormatLineAlign(fmt, StringAlignmentCenter);
        GdipSetTextRenderingHint(g, TextRenderingHintAntiAliasGridFit);
        GdipCreateSolidFill(ink, &mut b);
        let s = wide(&text);
        let rc = RectF { X: l - h, Y: t + h * 0.02, Width: w + 2.0 * h, Height: h }; // Segoe sits a hair high in its box
        GdipDrawString(g, s.as_ptr(), -1, font, &rc, fmt, b as *mut GpBrush);
        GdipDeleteBrush(b as *mut GpBrush);
        GdipDeleteStringFormat(fmt);
        GdipDeleteFont(font);
        GdipDeleteFontFamily(fam);
    }
}

fn db_path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
}

/// Reads the badges again when the notification database changed since the last read. True: they changed.
pub(crate) unsafe fn refresh() -> bool {
    let Some(db) = db_path() else { return false };
    let mtime = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    let wal = db.with_extension("db-wal");
    let stamp = mtime(&db) ^ mtime(&wal).rotate_left(64);
    if stamp == STAMP.get() {
        return false;
    }
    STAMP.set(stamp);
    let Some(now) = read_badges(&db) else { return false };
    BADGES.with_borrow_mut(|b| {
        let changed = *b != now;
        *b = now;
        changed
    })
}

type Open = unsafe extern "system" fn(*const c_char, *mut *mut c_void, i32, *const c_char) -> i32;
type Prepare = unsafe extern "system" fn(*mut c_void, *const c_char, i32, *mut *mut c_void, *mut *const c_char) -> i32;
type Step = unsafe extern "system" fn(*mut c_void) -> i32;
type Text = unsafe extern "system" fn(*mut c_void, i32) -> *const u8;
type Bytes = unsafe extern "system" fn(*mut c_void, i32) -> i32;
type Close = unsafe extern "system" fn(*mut c_void) -> i32;
type Timeout = unsafe extern "system" fn(*mut c_void, i32) -> i32;

/// Every badge in the notification database: (lower-case app id, badge). None: the database could not be read.
unsafe fn read_badges(db: &std::path::Path) -> Option<Vec<(String, Mark)>> {
    let lib = LoadLibraryW(wide("winsqlite3.dll").as_ptr()); // stays loaded: the bar reads again later
    if lib.is_null() {
        return None;
    }
    let f = |name: &str| GetProcAddress(lib, format!("{name}\0").as_ptr());
    let (open, prepare, step, text, bytes, finalize, close, timeout) = (
        std::mem::transmute::<_, Open>(f("sqlite3_open_v2")?),
        std::mem::transmute::<_, Prepare>(f("sqlite3_prepare_v2")?),
        std::mem::transmute::<_, Step>(f("sqlite3_step")?),
        std::mem::transmute::<_, Text>(f("sqlite3_column_text")?),
        std::mem::transmute::<_, Bytes>(f("sqlite3_column_bytes")?),
        std::mem::transmute::<_, Close>(f("sqlite3_finalize")?),
        std::mem::transmute::<_, Close>(f("sqlite3_close")?),
        std::mem::transmute::<_, Timeout>(f("sqlite3_busy_timeout")?),
    );
    let path = format!("{}\0", db.to_string_lossy());
    let mut h: *mut c_void = null_mut();
    // 1 = SQLITE_OPEN_READONLY: Windows' own service writes it, we only look
    if open(path.as_ptr() as *const c_char, &mut h, 1, null()) != 0 {
        if !h.is_null() {
            close(h);
        }
        return None;
    }
    timeout(h, 200);
    let sql = "SELECT h.PrimaryId, CAST(n.Payload AS TEXT) FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Type = 'badge'\0";
    let mut st: *mut c_void = null_mut();
    let mut out = None;
    if prepare(h, sql.as_ptr() as *const c_char, -1, &mut st, null_mut()) == 0 {
        let col = |i: i32| {
            let (p, n) = (text(st, i), bytes(st, i));
            if p.is_null() || n <= 0 { String::new() } else { String::from_utf8_lossy(std::slice::from_raw_parts(p, n as usize)).into_owned() }
        };
        let mut v = Vec::new();
        let mut rc = step(st);
        while rc == 100 {
            // 100 = SQLITE_ROW
            if let Some(m) = parse(&col(1)) {
                v.push((col(0).to_lowercase(), m));
            }
            rc = step(st);
        }
        if rc == 101 {
            out = Some(v); // 101 = SQLITE_DONE: the whole table was read
        }
        finalize(st);
    }
    close(h);
    out
}

#[cfg(test)]
mod tests {
    use super::{Mark, label, parse};

    #[test]
    fn badge_payloads() {
        assert_eq!(parse(r#"<badge value="12"/>"#), Some(Mark::Count(12)));
        assert_eq!(parse("<badge value='5'/>"), Some(Mark::Count(5)));
        assert_eq!(parse(r#"<badge version="1" value = "newMessage"/>"#), Some(Mark::Dot));
        assert_eq!(parse(r#"<badge value="0"/>"#), None);
        assert_eq!(parse(r#"<badge value="none"/>"#), None);
        assert_eq!(parse("<badge/>"), None);
        assert_eq!((label(7), label(100)), ("7".to_string(), "99+".to_string()));
    }

    #[test]
    fn reads_the_windows_notification_database() {
        // the real database on this PC: it must open and read through without an error (its badges may be none)
        let Some(db) = super::db_path().filter(|p| p.is_file()) else { return };
        assert!(unsafe { super::read_badges(&db) }.is_some());
    }
}
