//! Tam ekran uygulamalarda (oyun, F11'li tarayıcı, video) adayı gizler.
//!
//! Ada `alwaysOnTop` bir pencere olduğu için oyunların da üstünde kalıyordu.
//! Saniyede bir öndeki pencereye bakılır: adanın bulunduğu monitörün
//! tamamını kaplıyorsa (başlık çubuğu yok, simge durumunda değil) tam ekran
//! sayılır ve ada gizlenir. Böylece hem exclusive fullscreen hem de
//! borderless (pencereli tam ekran) oyunlar yakalanır. Oyun başka
//! monitördeyse ada kalır. Alt-tab ile oyundan çıkınca öndeki pencere
//! değiştiği için ada geri gelir.
//!
//! Gizleme/gösterme doğrudan `ShowWindow` ile yapılır: Tauri'nin `show()`'u
//! pencereyi etkinleştirip odağı o an öndeki uygulamadan çalıyordu; burada
//! `SW_SHOWNOACTIVATE` kullanılır.
//!
//! Yalnızca bu modülün gizlediği ada geri gösterilir; kullanıcı tepsiden
//! elle gizlediyse (`forget`) dokunulmaz.
//!
//! macOS'ta tam ekran uygulamalar zaten ayrı bir Space'te açıldığı için
//! bu iş yalnızca Windows'ta yapılır.

use tauri::AppHandle;

#[cfg(windows)]
use std::sync::atomic::{AtomicBool, Ordering};

/// Ada şu an bu modül tarafından mı gizlendi?
#[cfg(windows)]
static HIDDEN_BY_US: AtomicBool = AtomicBool::new(false);
/// Kullanıcı tam ekrandayken adayı elle gösterdi: o tam ekran bitene kadar
/// yeniden gizleme.
#[cfg(windows)]
static USER_OVERRIDE: AtomicBool = AtomicBool::new(false);

/// Kullanıcı adayı tepsiden elle gizleyip gösterdi: bu modülün durumu
/// unutulur, süren tam ekran boyunca ada kendi hâline bırakılır.
pub fn forget() {
    #[cfg(windows)]
    {
        HIDDEN_BY_US.store(false, Ordering::SeqCst);
        USER_OVERRIDE.store(true, Ordering::SeqCst);
    }
}

#[cfg(not(windows))]
pub fn start_watcher(_app: AppHandle) {}

#[cfg(windows)]
pub fn start_watcher(app: AppHandle) {
    use std::thread;
    use std::time::Duration;
    use tauri::{Emitter, Manager};

    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(1));
            let Some(window) = app.get_webview_window("main") else {
                continue;
            };
            let Ok(hwnd) = window.hwnd() else { continue };
            let enabled = app
                .state::<crate::settings::SettingsStore>()
                .get()
                .hide_in_fullscreen;
            let hidden = HIDDEN_BY_US.load(Ordering::SeqCst);
            let full = enabled && imp::fullscreen_over(hwnd);
            if !full {
                USER_OVERRIDE.store(false, Ordering::SeqCst);
            }

            if full && !hidden && !USER_OVERRIDE.load(Ordering::SeqCst) {
                // Kullanıcı elle gizlediyse zaten görünmüyordur; dokunma.
                if !imp::is_visible(hwnd) {
                    continue;
                }
                HIDDEN_BY_US.store(true, Ordering::SeqCst);
                // Açık panel kalmasın: geri geldiğinde ada kompakt olsun.
                let _ = app.emit("fullscreen-hidden", ());
                let h = imp::Hwnd(hwnd);
                let _ = app.run_on_main_thread(move || imp::hide(h));
            } else if !full && hidden {
                HIDDEN_BY_US.store(false, Ordering::SeqCst);
                let h = imp::Hwnd(hwnd);
                let _ = app.run_on_main_thread(move || imp::show(h));
            }
        }
    });
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetClassNameW, GetDesktopWindow, GetForegroundWindow, GetShellWindow,
        GetWindowLongPtrW, GetWindowRect, IsIconic, IsWindowVisible, SW_HIDE, SW_SHOWNOACTIVATE,
        ShowWindow, WS_CAPTION,
    };

    /// `run_on_main_thread`'e taşınabilsin diye (HWND `Send` değil).
    pub struct Hwnd(pub HWND);
    unsafe impl Send for Hwnd {}

    pub fn is_visible(hwnd: HWND) -> bool {
        unsafe { IsWindowVisible(hwnd) }.as_bool()
    }

    pub fn hide(h: Hwnd) {
        let _ = unsafe { ShowWindow(h.0, SW_HIDE) };
    }

    pub fn show(h: Hwnd) {
        let _ = unsafe { ShowWindow(h.0, SW_SHOWNOACTIVATE) };
    }

    /// Öndeki pencere, adanın (`island`) bulunduğu monitörü tamamen
    /// kaplıyor mu?
    pub fn fullscreen_over(island: HWND) -> bool {
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_invalid() || fg == island || fg == GetDesktopWindow() || fg == GetShellWindow()
            {
                return false;
            }
            if !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
                return false;
            }
            // Win+D sonrası masaüstü öne gelir; o da ekranı kaplar.
            let mut class = [0u16; 32];
            let n = GetClassNameW(fg, &mut class) as usize;
            let class = String::from_utf16_lossy(&class[..n]);
            if class == "Progman" || class == "WorkerW" {
                return false;
            }
            // Başlık çubuğu olan pencere ekranı kaplasa bile (gizlenen
            // görev çubuğunda büyütülmüş pencere) tam ekran sayılmaz.
            let style = GetWindowLongPtrW(fg, GWL_STYLE) as u32;
            if style & WS_CAPTION.0 == WS_CAPTION.0 {
                return false;
            }

            let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            if monitor != MonitorFromWindow(island, MONITOR_DEFAULTTONEAREST) {
                return false;
            }
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                return false;
            }
            let mut rect = RECT::default();
            if GetWindowRect(fg, &mut rect).is_err() {
                return false;
            }
            covers(&rect, &info.rcMonitor)
        }
    }

    fn covers(w: &RECT, m: &RECT) -> bool {
        w.left <= m.left && w.top <= m.top && w.right >= m.right && w.bottom >= m.bottom
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
            RECT { left, top, right, bottom }
        }

        #[test]
        fn ekrani_kaplayan_pencere_tam_ekrandir() {
            let m = r(0, 0, 1920, 1080);
            assert!(covers(&r(0, 0, 1920, 1080), &m));
            assert!(covers(&r(-8, -8, 1928, 1088), &m));
            assert!(!covers(&r(0, 0, 1920, 1040), &m));
            // İkinci monitör
            assert!(!covers(&r(1920, 0, 3840, 1080), &m));
        }
    }
}
