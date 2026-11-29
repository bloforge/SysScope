//! Windows calls egui cannot make: the work area of the monitor a window is on, which is the desktop
//! without the taskbar. The title bar's maximize fills it, and restore puts the window back.

/// The work area of the monitor that holds most of `window`. Both rectangles are left, top, right,
/// bottom in the same physical pixels. None when the monitor cannot be read.
#[cfg(windows)]
pub fn work_area(window: [f32; 4]) -> Option<[f32; 4]> {
    use std::ffi::c_void;

    const MONITOR_DEFAULTTONEAREST: u32 = 2;

    #[derive(Default)]
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[derive(Default)]
    #[repr(C)]
    struct MonitorInfo {
        size: u32,
        monitor: Rect,
        work: Rect,
        flags: u32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MonitorFromRect(rect: *const Rect, flags: u32) -> *mut c_void;
        fn GetMonitorInfoW(monitor: *mut c_void, info: *mut MonitorInfo) -> i32;
    }

    let [left, top, right, bottom] = window.map(|value| value.round() as i32);
    let rect = Rect {
        left,
        top,
        right,
        bottom,
    };
    let mut info = MonitorInfo {
        size: std::mem::size_of::<MonitorInfo>() as u32,
        ..Default::default()
    };
    // SAFETY: the rectangle and the info struct live for the calls, and the info struct carries the
    // size Windows checks for before it fills it in.
    let ok = unsafe {
        let monitor = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
        !monitor.is_null() && GetMonitorInfoW(monitor, &mut info) != 0
    };
    ok.then(|| {
        let work = &info.work;
        [
            work.left as f32,
            work.top as f32,
            work.right as f32,
            work.bottom as f32,
        ]
    })
}

#[cfg(not(windows))]
pub fn work_area(_window: [f32; 4]) -> Option<[f32; 4]> {
    None
}
