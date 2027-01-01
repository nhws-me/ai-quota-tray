//! Native Windows System Tray icon and context menu running on its own Win32 message-loop thread.
//!
//! Running `GetMessageW` / `DispatchMessageW` on a dedicated thread guarantees that left-clicks,
//! right-clicks, and context menus respond immediately on Windows 11 (both pinned on Taskbar and
//! inside the `^` overflow flyout), completely independent of `eframe` / `winit`'s render loop.

use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use eframe::egui;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPV5HEADER, BI_BITFIELDS,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    GetWindowLongPtrW, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SetForegroundWindow, SetWindowLongPtrW, TrackPopupMenu, TranslateMessage, CREATESTRUCTW,
    CW_USEDEFAULT, GWLP_USERDATA, HICON, ICONINFO, MF_SEPARATOR, MF_STRING, MSG, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CONTEXTMENU, WM_DESTROY,
    WM_LBUTTONUP, WM_NCCREATE, WM_NULL, WM_RBUTTONUP, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
const WM_TRAY_CMD: u32 = WM_APP + 2;
const TRAY_UID: u32 = 1;

const CMD_SHOW_DETAILS: u32 = 1001;
const CMD_REFRESH: u32 = 1002;
const CMD_OPEN_SETUP: u32 = 1003;
const CMD_QUIT: u32 = 1004;
const CMD_OPEN_DASHBOARD: u32 = 1005;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    LeftClick,
    MenuShowDetails,
    MenuOpenDashboard,
    MenuRefresh,
    MenuOpenSetup,
    MenuQuit,
}

enum TrayCmd {
    SetIcon { rgba: Vec<u8>, width: u32, height: u32 },
    SetTooltip(String),
    Shutdown,
}

struct WindowUserData {
    evt_tx: Sender<TrayEvent>,
    cmd_rx: Receiver<TrayCmd>,
    egui_ctx: egui::Context,
    taskbar_created_msg: u32,
    hicon: HICON,
    tooltip: String,
}

pub struct WinTray {
    hwnd: isize,
    cmd_tx: Sender<TrayCmd>,
    evt_rx: Receiver<TrayEvent>,
    thread: Option<JoinHandle<()>>,
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_tooltip(buf: &mut [u16; 128], text: &str) {
    buf.fill(0);
    for (dst, ch) in buf.iter_mut().take(127).zip(text.encode_utf16()) {
        *dst = ch;
    }
}

unsafe fn rgba_to_hicon(rgba: &[u8], width: u32, height: u32) -> Result<HICON, String> {
    let expected = (width as usize) * (height as usize) * 4;
    if rgba.len() != expected {
        return Err(format!(
            "Invalid RGBA buffer length: got {}, expected {}",
            rgba.len(),
            expected
        ));
    }

    let mut header: BITMAPV5HEADER = std::mem::zeroed();
    header.bV5Size = size_of::<BITMAPV5HEADER>() as u32;
    header.bV5Width = width as i32;
    header.bV5Height = -(height as i32); // top-down DIB
    header.bV5Planes = 1;
    header.bV5BitCount = 32;
    header.bV5Compression = BI_BITFIELDS;
    header.bV5RedMask = 0x00FF_0000;
    header.bV5GreenMask = 0x0000_FF00;
    header.bV5BlueMask = 0x0000_00FF;
    header.bV5AlphaMask = 0xFF00_0000;

    let mut bits: *mut std::ffi::c_void = null_mut();
    let hbm_color = CreateDIBSection(
        null_mut(),
        (&header as *const BITMAPV5HEADER).cast::<BITMAPINFO>(),
        DIB_RGB_COLORS,
        &mut bits,
        null_mut(),
        0,
    );
    if hbm_color.is_null() || bits.is_null() {
        return Err("CreateDIBSection failed".to_string());
    }

    let dst = std::slice::from_raw_parts_mut(bits.cast::<u8>(), expected);
    for (src_px, dst_px) in rgba.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
        dst_px[0] = src_px[2]; // B
        dst_px[1] = src_px[1]; // G
        dst_px[2] = src_px[0]; // R
        dst_px[3] = src_px[3]; // A
    }

    let hbm_mask = CreateBitmap(width as i32, height as i32, 1, 1, null());
    if hbm_mask.is_null() {
        DeleteObject(hbm_color);
        return Err("CreateBitmap mask failed".to_string());
    }

    let ii = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    let hicon = CreateIconIndirect(&ii);
    DeleteObject(hbm_color);
    DeleteObject(hbm_mask);

    if hicon.is_null() {
        return Err("CreateIconIndirect failed".to_string());
    }
    Ok(hicon)
}

unsafe fn add_tray_icon(hwnd: HWND, hicon: HICON, tooltip: &str) -> bool {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_UID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY_CALLBACK;
    nid.hIcon = hicon;
    copy_tooltip(&mut nid.szTip, tooltip);
    Shell_NotifyIconW(NIM_ADD, &nid) != 0
}

unsafe fn delete_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = TRAY_UID;
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn show_context_menu(hwnd: HWND, data: &WindowUserData) {
    let hmenu = CreatePopupMenu();
    if hmenu.is_null() {
        return;
    }

    let items: &[(u32, Option<&str>)] = &[
        (CMD_SHOW_DETAILS, Some("ดูรายละเอียดทั้งหมด")),
        (CMD_OPEN_DASHBOARD, Some("Token Usage Dashboard...")),
        (CMD_REFRESH, Some("รีเฟรชทันที")),
        (CMD_OPEN_SETUP, Some("ตั้งค่าบริการ AI...")),
        (0, None),
        (CMD_QUIT, Some("ออกจากโปรแกรม")),
    ];

    for &(id, label) in items {
        if let Some(text) = label {
            let wide = to_wide(text);
            AppendMenuW(hmenu, MF_STRING, id as usize, wide.as_ptr());
        } else {
            AppendMenuW(hmenu, MF_SEPARATOR, 0, null());
        }
    }

    let mut pt = POINT { x: 0, y: 0 };
    let _ = GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);

    let cmd = TrackPopupMenu(
        hmenu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    ) as u32;
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(hmenu);

    let evt = match cmd {
        CMD_SHOW_DETAILS => Some(TrayEvent::MenuShowDetails),
        CMD_OPEN_DASHBOARD => Some(TrayEvent::MenuOpenDashboard),
        CMD_REFRESH => Some(TrayEvent::MenuRefresh),
        CMD_OPEN_SETUP => Some(TrayEvent::MenuOpenSetup),
        CMD_QUIT => Some(TrayEvent::MenuQuit),
        _ => None,
    };
    if let Some(e) = evt {
        let _ = data.evt_tx.send(e);
        data.egui_ctx.request_repaint();
    }
}

unsafe fn process_pending_cmds(hwnd: HWND, data: &mut WindowUserData) {
    while let Ok(cmd) = data.cmd_rx.try_recv() {
        match cmd {
            TrayCmd::SetIcon {
                rgba,
                width,
                height,
            } => {
                if let Ok(new_hicon) = rgba_to_hicon(&rgba, width, height) {
                    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
                    nid.hWnd = hwnd;
                    nid.uID = TRAY_UID;
                    nid.uFlags = NIF_ICON;
                    nid.hIcon = new_hicon;
                    if Shell_NotifyIconW(NIM_MODIFY, &nid) != 0 {
                        let old = data.hicon;
                        data.hicon = new_hicon;
                        if !old.is_null() {
                            DestroyIcon(old);
                        }
                    } else {
                        DestroyIcon(new_hicon);
                    }
                }
            }
            TrayCmd::SetTooltip(tooltip) => {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = TRAY_UID;
                nid.uFlags = NIF_TIP;
                copy_tooltip(&mut nid.szTip, &tooltip);
                if Shell_NotifyIconW(NIM_MODIFY, &nid) != 0 {
                    data.tooltip = tooltip;
                }
            }
            TrayCmd::Shutdown => {
                delete_tray_icon(hwnd);
                DestroyWindow(hwnd);
                return;
            }
        }
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowUserData;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let data = &mut *ptr;

    if msg == WM_DESTROY {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let boxed = Box::from_raw(ptr);
        if !boxed.hicon.is_null() {
            DestroyIcon(boxed.hicon);
        }
        PostQuitMessage(0);
        return 0;
    }

    if msg == WM_TRAY_CMD {
        process_pending_cmds(hwnd, data);
        return 0;
    }

    if msg == WM_TRAY_CALLBACK {
        let mouse_msg = (lparam & 0xFFFF) as u32;
        match mouse_msg {
            WM_LBUTTONUP => {
                let _ = data.evt_tx.send(TrayEvent::LeftClick);
                data.egui_ctx.request_repaint();
                return 0;
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                show_context_menu(hwnd, data);
                return 0;
            }
            _ => {}
        }
    } else if data.taskbar_created_msg != 0 && msg == data.taskbar_created_msg {
        let _ = add_tray_icon(hwnd, data.hicon, &data.tooltip);
        return 0;
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

impl WinTray {
    pub fn new(
        rgba: Vec<u8>,
        width: u32,
        height: u32,
        tooltip: &str,
        egui_ctx: egui::Context,
    ) -> Result<Self, String> {
        let (evt_tx, evt_rx) = mpsc::channel();
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (init_tx, init_rx) = mpsc::channel::<Result<isize, String>>();
        let initial_tip = tooltip.to_string();

        let handle = thread::Builder::new()
            .name("win-tray".to_string())
            .spawn(move || unsafe {
                let hicon = match rgba_to_hicon(&rgba, width, height) {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = init_tx.send(Err(e));
                        return;
                    }
                };

                let hinstance = GetModuleHandleW(null());
                let class_name = to_wide("ai_quota_tray_win32_host");
                let taskbar_msg_name = to_wide("TaskbarCreated");
                let taskbar_created_msg = RegisterWindowMessageW(taskbar_msg_name.as_ptr());

                let wc = WNDCLASSW {
                    lpfnWndProc: Some(tray_wnd_proc),
                    hInstance: hinstance,
                    lpszClassName: class_name.as_ptr(),
                    ..std::mem::zeroed()
                };
                RegisterClassW(&wc);

                let user_data = Box::new(WindowUserData {
                    evt_tx,
                    cmd_rx,
                    egui_ctx,
                    taskbar_created_msg,
                    hicon,
                    tooltip: initial_tip.clone(),
                });
                let user_data_ptr = Box::into_raw(user_data);

                let hwnd = CreateWindowExW(
                    WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                    class_name.as_ptr(),
                    null(),
                    WS_OVERLAPPED,
                    CW_USEDEFAULT,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    hinstance,
                    user_data_ptr.cast(),
                );
                if hwnd.is_null() {
                    let boxed = Box::from_raw(user_data_ptr);
                    DestroyIcon(boxed.hicon);
                    let _ = init_tx.send(Err("CreateWindowExW for tray failed".to_string()));
                    return;
                }

                if !add_tray_icon(hwnd, hicon, &initial_tip) {
                    DestroyWindow(hwnd);
                    let _ = init_tx.send(Err("Shell_NotifyIconW(NIM_ADD) failed".to_string()));
                    return;
                }

                let _ = init_tx.send(Ok(hwnd as isize));

                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            })
            .map_err(|e| format!("Failed to spawn win-tray thread: {e}"))?;

        let hwnd = init_rx
            .recv()
            .map_err(|_| "win-tray thread exited before init".to_string())??;

        Ok(Self {
            hwnd,
            cmd_tx,
            evt_rx,
            thread: Some(handle),
        })
    }

    pub fn try_recv(&self) -> Option<TrayEvent> {
        self.evt_rx.try_recv().ok()
    }

    pub fn set_icon(&mut self, rgba: &[u8], width: u32, height: u32) -> Result<(), String> {
        self.cmd_tx
            .send(TrayCmd::SetIcon {
                rgba: rgba.to_vec(),
                width,
                height,
            })
            .map_err(|_| "win-tray channel closed".to_string())?;
        unsafe {
            PostMessageW(self.hwnd as HWND, WM_TRAY_CMD, 0, 0);
        }
        Ok(())
    }

    pub fn set_tooltip(&mut self, tooltip: &str) -> Result<(), String> {
        self.cmd_tx
            .send(TrayCmd::SetTooltip(tooltip.to_string()))
            .map_err(|_| "win-tray channel closed".to_string())?;
        unsafe {
            PostMessageW(self.hwnd as HWND, WM_TRAY_CMD, 0, 0);
        }
        Ok(())
    }
}

impl Drop for WinTray {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(TrayCmd::Shutdown);
        unsafe {
            if self.hwnd != 0 {
                PostMessageW(self.hwnd as HWND, WM_TRAY_CMD, 0, 0);
            }
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}
