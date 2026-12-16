use std::env;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};

    const SW_SHOWNORMAL: i32 = 1;
    const CP_ACP: u32 = 0;
    const CP_OEMCP: u32 = 1;
    const CP_GBK: u32 = 936;
    const MB_ERR_INVALID_CHARS: u32 = 0x0000_0008;
    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
    const MOVEFILE_REPLACE_EXISTING: u32 = 0x0000_0001;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x0000_0008;
    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;
    const WM_NCACTIVATE: u32 = 0x0086;
    const RDW_INVALIDATE: u32 = 0x0001;
    const RDW_UPDATENOW: u32 = 0x0100;
    const RDW_FRAME: u32 = 0x0400;

    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
    const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_EXPLORER: u32 = 0x0008_0000;
    const OFN_HIDEREADONLY: u32 = 0x0000_0004;

    #[repr(C)]
    #[derive(Default)]
    struct SystemTimeWin32 {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[repr(C)]
    struct Margins {
        cx_left_width: i32,
        cx_right_width: i32,
        cy_top_height: i32,
        cy_bottom_height: i32,
    }

    #[repr(C)]
    struct AccentPolicy {
        accent_state: i32,
        accent_flags: u32,
        gradient_color: u32,
        animation_id: u32,
    }

    #[repr(C)]
    struct OsVersionInfoWin32 {
        dw_os_version_info_size: u32,
        dw_major_version: u32,
        dw_minor_version: u32,
        dw_build_number: u32,
        dw_platform_id: u32,
        sz_csd_version: [u16; 128],
        w_service_pack_major: u16,
        w_service_pack_minor: u16,
        w_suite_mask: u16,
        w_product_type: u8,
        w_reserved: u8,
    }

    #[repr(C)]
    struct WindowCompositionAttribData {
        attrib: u32,
        pv_data: *mut c_void,
        cb_data: usize,
    }

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: *mut c_void,
        h_instance: *mut c_void,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: *const c_void,
        lp_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    #[link(name = "shell32")]
    extern "system" {
        fn IsUserAnAdmin() -> i32;
        fn ShellExecuteW(
            hwnd: *mut c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultLocaleName(lp_locale_name: *mut u16, cch_locale_name: i32) -> i32;
        fn GetLocalTime(lp_system_time: *mut SystemTimeWin32);
        fn GetCurrentProcess() -> isize;
        fn GetCurrentThreadId() -> u32;
        fn GetProcessHeaps(number_of_heaps: u32, process_heaps: *mut isize) -> u32;
        fn HeapCompact(h_heap: isize, dw_flags: u32) -> usize;
        fn SetProcessWorkingSetSize(
            h_process: isize,
            dw_minimum_working_set_size: usize,
            dw_maximum_working_set_size: usize,
        ) -> i32;
        fn MultiByteToWideChar(
            code_page: u32,
            dw_flags: u32,
            lp_multi_byte_str: *const u8,
            cb_multi_byte: i32,
            lp_wide_char_str: *mut u16,
            cch_wide_char: i32,
        ) -> i32;
        fn LoadLibraryExA(
            lp_lib_file_name: *const u8,
            h_file: *mut c_void,
            dw_flags: u32,
        ) -> *mut c_void;
        fn FreeLibrary(h_lib_module: *mut c_void) -> i32;
        fn GetModuleHandleA(lp_module_name: *const u8) -> *mut c_void;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const u8) -> *const c_void;
        fn MoveFileExW(
            lp_existing_file_name: *const u16,
            lp_new_file_name: *const u16,
            dw_flags: u32,
        ) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumThreadWindows(
            dw_thread_id: u32,
            lpfn: unsafe extern "system" fn(*mut c_void, isize) -> i32,
            l_param: isize,
        ) -> i32;
        fn IsWindowVisible(h_wnd: *mut c_void) -> i32;
        fn GetWindowLongPtrW(h_wnd: *mut c_void, n_index: i32) -> isize;
        fn GetActiveWindow() -> *mut c_void;
        fn SetWindowPos(
            h_wnd: *mut c_void,
            h_wnd_insert_after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
        fn RedrawWindow(
            h_wnd: *mut c_void,
            lprc_update: *const c_void,
            hrgn_update: *mut c_void,
            flags: u32,
        ) -> i32;
        fn SendMessageW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> isize;
    }

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(lpofn: *mut OpenFileNameW) -> i32;
        fn GetSaveFileNameW(lpofn: *mut OpenFileNameW) -> i32;
    }

    fn to_wide_null<S: AsRef<std::ffi::OsStr>>(s: S) -> Vec<u16> {
        s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn is_admin() -> bool {
        unsafe { IsUserAnAdmin() != 0 }
    }

    pub fn relaunch_as_admin(target_exe: &Path, params_str: &str, work_dir: &Path) -> bool {
        let verb = to_wide_null("runas");
        let file = to_wide_null(target_exe);
        let params = to_wide_null(params_str);
        let dir = to_wide_null(work_dir);

        let ret = unsafe {
            ShellExecuteW(
                null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                if params_str.is_empty() {
                    null()
                } else {
                    params.as_ptr()
                },
                dir.as_ptr(),
                SW_SHOWNORMAL,
            )
        };
        ret > 32
    }

    pub fn system_locale_name() -> Option<String> {
        let mut buf = [0u16; 85];
        let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if len > 1 {
            let slice = &buf[..(len as usize - 1)];
            Some(String::from_utf16_lossy(slice))
        } else {
            None
        }
    }

    pub fn local_now_str() -> String {
        let mut st = SystemTimeWin32::default();
        unsafe {
            GetLocalTime(&mut st);
        }
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            st.year, st.month, st.day, st.hour, st.minute, st.second
        )
    }

    fn decode_with_codepages(raw: &[u8], codepages: &[u32]) -> String {
        if raw.is_empty() {
            return String::new();
        }
        let Ok(raw_len) = i32::try_from(raw.len()) else {
            return String::from_utf8_lossy(raw).into_owned();
        };
        // 第一轮严格校验（MB_ERR_INVALID_CHARS），避免误匹配错误代码页导致乱码
        for &cp in codepages {
            unsafe {
                let needed = MultiByteToWideChar(
                    cp,
                    MB_ERR_INVALID_CHARS,
                    raw.as_ptr(),
                    raw_len,
                    null_mut(),
                    0,
                );
                if needed > 0 {
                    let mut wide = vec![0u16; needed as usize];
                    let written = MultiByteToWideChar(
                        cp,
                        MB_ERR_INVALID_CHARS,
                        raw.as_ptr(),
                        raw_len,
                        wide.as_mut_ptr(),
                        needed,
                    );
                    if written > 0 {
                        return String::from_utf16_lossy(&wide[..written as usize]);
                    }
                }
            }
        }
        // 第二轮宽松回退（兼容含少量损坏字节的旧文本）
        for &cp in codepages {
            unsafe {
                let needed = MultiByteToWideChar(cp, 0, raw.as_ptr(), raw_len, null_mut(), 0);
                if needed > 0 {
                    let mut wide = vec![0u16; needed as usize];
                    let written = MultiByteToWideChar(
                        cp,
                        0,
                        raw.as_ptr(),
                        raw_len,
                        wide.as_mut_ptr(),
                        needed,
                    );
                    if written > 0 {
                        return String::from_utf16_lossy(&wide[..written as usize]);
                    }
                }
            }
        }
        String::from_utf8_lossy(raw).into_owned()
    }

    /// 零依赖解码系统 ANSI / GBK (CP936) 字节流（优先系统 CP_ACP 以兼容繁中 Big5 / 日文 Shift-JIS / 西欧 CP1252）
    pub fn decode_gbk_bytes(raw: &[u8]) -> String {
        decode_with_codepages(raw, &[CP_ACP, CP_GBK])
    }

    /// 解码控制台子进程输出（优先 OEM 代码页，兼容非中文 Windows 系统）
    pub fn decode_oem_bytes(raw: &[u8]) -> String {
        decode_with_codepages(raw, &[CP_OEMCP, CP_ACP, CP_GBK])
    }

    unsafe extern "system" fn find_main_hwnd_cb(hwnd: *mut c_void, lparam: isize) -> i32 {
        if IsWindowVisible(hwnd) != 0 {
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            if (ex_style & WS_EX_TOOLWINDOW) == 0 {
                let out_ptr = lparam as *mut *mut c_void;
                *out_ptr = hwnd;
                return 0;
            }
        }
        1
    }

    pub fn find_main_window_hwnd() -> Option<*mut c_void> {
        unsafe {
            let active = GetActiveWindow();
            if !active.is_null() && IsWindowVisible(active) != 0 {
                let ex_style = GetWindowLongPtrW(active, GWL_EXSTYLE);
                if (ex_style & WS_EX_TOOLWINDOW) == 0 {
                    return Some(active);
                }
            }
            let mut found: *mut c_void = null_mut();
            let tid = GetCurrentThreadId();
            EnumThreadWindows(
                tid,
                find_main_hwnd_cb,
                (&mut found as *mut *mut c_void) as isize,
            );
            if !found.is_null() {
                Some(found)
            } else {
                None
            }
        }
    }

    fn windows_major_and_build() -> Option<(u32, u32)> {
        use std::sync::OnceLock;
        type RtlGetVersionFn = unsafe extern "system" fn(*mut OsVersionInfoWin32) -> i32;
        static VERSION_CACHE: OnceLock<Option<(u32, u32)>> = OnceLock::new();
        *VERSION_CACHE.get_or_init(|| unsafe {
            let ntdll = GetModuleHandleA(b"ntdll.dll\0".as_ptr());
            if ntdll.is_null() {
                return None;
            }
            let p_get_version = GetProcAddress(ntdll, b"RtlGetVersion\0".as_ptr());
            if p_get_version.is_null() {
                return None;
            }
            let get_version: RtlGetVersionFn = std::mem::transmute(p_get_version);
            let mut info: OsVersionInfoWin32 = std::mem::zeroed();
            info.dw_os_version_info_size = size_of::<OsVersionInfoWin32>() as u32;
            if get_version(&mut info) != 0 {
                return None;
            }
            Some((info.dw_major_version, info.dw_build_number))
        })
    }

    /// 判断是否为 Windows 10：仅用于启动时禁用液态玻璃主题，Windows 11 不受影响。
    pub fn is_windows_10() -> bool {
        matches!(windows_major_and_build(), Some((10, build)) if build < 22000)
    }

    pub fn is_windows_11() -> bool {
        matches!(
            windows_major_and_build(),
            Some((major, build)) if major > 10 || (major == 10 && build >= 22000)
        )
    }

    pub fn open_url_in_browser(url: &str) -> bool {
        let trimmed = url.trim();
        let low = trimmed.to_ascii_lowercase();
        if !(low.starts_with("http://") || low.starts_with("https://")) {
            return false;
        }
        let op_w: Vec<u16> = "open\0".encode_utf16().collect();
        let url_w: Vec<u16> = trimmed.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let ret = ShellExecuteW(
                null_mut(),
                op_w.as_ptr(),
                url_w.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
            ret > 32
        }
    }

    /// 同步 Windows 10/11 原生 DWM 亚克力（Acrylic）毛玻璃背景、圆角与暗色/浅色标题栏
    pub fn apply_window_backdrop(enable_glass: bool, is_dark: bool) -> bool {
        let Some(hwnd) = find_main_window_hwnd() else {
            return false;
        };

        type DwmSetWindowAttributeFn =
            unsafe extern "system" fn(*mut c_void, u32, *const c_void, u32) -> i32;
        type DwmExtendFrameIntoClientAreaFn =
            unsafe extern "system" fn(*mut c_void, *const Margins) -> i32;
        type SetWindowCompositionAttributeFn =
            unsafe extern "system" fn(*mut c_void, *mut WindowCompositionAttribData) -> i32;

        unsafe {
            let dwm = LoadLibraryExA(
                b"dwmapi.dll\0".as_ptr(),
                null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            let mut dwm_backdrop_ok = false;

            if !dwm.is_null() {
                let p_set_attr = GetProcAddress(dwm, b"DwmSetWindowAttribute\0".as_ptr());
                let p_extend = GetProcAddress(dwm, b"DwmExtendFrameIntoClientArea\0".as_ptr());

                if !p_set_attr.is_null() {
                    let set_attr: DwmSetWindowAttributeFn = std::mem::transmute(p_set_attr);
                    // 1) 标题栏沉浸式深浅色（Win11 / Win10 20H1+ = 20, 早期 Win10 1809/1903 = 19）
                    let dark_val: i32 = if is_dark { 1 } else { 0 };
                    let r20 = set_attr(
                        hwnd,
                        20,
                        (&dark_val as *const i32).cast(),
                        size_of::<i32>() as u32,
                    );
                    if r20 != 0 {
                        let _ = set_attr(
                            hwnd,
                            19,
                            (&dark_val as *const i32).cast(),
                            size_of::<i32>() as u32,
                        );
                    }

                    // 2) Win11 原生圆角窗口 (DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2)
                    let corner_pref: i32 = 2;
                    let _ = set_attr(
                        hwnd,
                        33,
                        (&corner_pref as *const i32).cast(),
                        size_of::<i32>() as u32,
                    );

                    if !p_extend.is_null() {
                        let extend_fn: DwmExtendFrameIntoClientAreaFn =
                            std::mem::transmute(p_extend);
                        let margins = if enable_glass {
                            Margins {
                                cx_left_width: -1,
                                cx_right_width: -1,
                                cy_top_height: -1,
                                cy_bottom_height: -1,
                            }
                        } else {
                            Margins {
                                cx_left_width: 0,
                                cx_right_width: 0,
                                cy_top_height: 0,
                                cy_bottom_height: 0,
                            }
                        };
                        let _ = extend_fn(hwnd, &margins);
                    }

                    // 3) Win11 22H2+ 原生 Acrylic 实时毛玻璃材质 (DWMWA_SYSTEMBACKDROP_TYPE = 38)
                    // 3 = DWMSBT_TRANSIENTWINDOW (Acrylic 高斯模糊), 1 = DWMSBT_NONE
                    let backdrop_type: i32 = if enable_glass { 3 } else { 1 };
                    let hr = set_attr(
                        hwnd,
                        38,
                        (&backdrop_type as *const i32).cast(),
                        size_of::<i32>() as u32,
                    );
                    if hr == 0 {
                        dwm_backdrop_ok = true;
                    }
                }
                let _ = FreeLibrary(dwm);
            }

            // 4) Win10 / 早期 Win11 回退：SetWindowCompositionAttribute 亚克力模糊
            let user32 = GetModuleHandleA(b"user32.dll\0".as_ptr());
            if !user32.is_null() {
                let p_swca = GetProcAddress(user32, b"SetWindowCompositionAttribute\0".as_ptr());
                if !p_swca.is_null() {
                    let swca: SetWindowCompositionAttributeFn = std::mem::transmute(p_swca);
                    if enable_glass && !dwm_backdrop_ok {
                        // ACCENT_ENABLE_ACRYLICBLURBEHIND = 4, ABGR 半透明深海蓝底色
                        let mut policy = AccentPolicy {
                            accent_state: 4,
                            accent_flags: 2,
                            gradient_color: 0x6626_1509,
                            animation_id: 0,
                        };
                        let mut data = WindowCompositionAttribData {
                            attrib: 19, // WCA_ACCENT_POLICY
                            pv_data: (&mut policy as *mut AccentPolicy).cast(),
                            cb_data: size_of::<AccentPolicy>(),
                        };
                        let _ = swca(hwnd, &mut data);
                    } else if !enable_glass && !dwm_backdrop_ok {
                        let mut policy = AccentPolicy {
                            accent_state: 0, // ACCENT_DISABLED
                            accent_flags: 0,
                            gradient_color: 0,
                            animation_id: 0,
                        };
                        let mut data = WindowCompositionAttribData {
                            attrib: 19,
                            pv_data: (&mut policy as *mut AccentPolicy).cast(),
                            cb_data: size_of::<AccentPolicy>(),
                        };
                        let _ = swca(hwnd, &mut data);
                    }
                }
            }
            // 5) 强制刷新非客户区（标题栏），修复 Win10 下设置深色标题栏后未立即重绘、
            //    需要拖动窗口才变黑的问题。
            let _ = SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            if is_windows_10() && IsWindowVisible(hwnd) != 0 {
                let is_active = GetActiveWindow() == hwnd;
                let _ = SendMessageW(hwnd, WM_NCACTIVATE, if is_active { 0 } else { 1 }, 0);
                let _ = SendMessageW(hwnd, WM_NCACTIVATE, if is_active { 1 } else { 0 }, 0);
                let _ = RedrawWindow(
                    hwnd,
                    null(),
                    null_mut(),
                    RDW_FRAME | RDW_INVALIDATE | RDW_UPDATENOW,
                );
            }
        }
        true
    }

    /// 零依赖调用 Windows 原生 Explorer 文件选择对话框（替代重型 `rfd` 依赖）
    pub fn pick_table_file_dialog(
        title: &str,
        f_both: &str,
        f_xlsx: &str,
        f_csv: &str,
        f_all: &str,
    ) -> Option<PathBuf> {
        let mut filter_w: Vec<u16> = Vec::with_capacity(256);
        for (label, spec) in [
            (f_both, "*.xlsx;*.csv;*.txt"),
            (f_xlsx, "*.xlsx"),
            (f_csv, "*.csv;*.txt"),
            (f_all, "*.*"),
        ] {
            filter_w.extend(label.encode_utf16());
            filter_w.push(0);
            filter_w.extend(spec.encode_utf16());
            filter_w.push(0);
        }
        filter_w.push(0);

        let title_w = to_wide_null(title);
        let mut file_buf = vec![0u16; 4096];

        let mut ofn = OpenFileNameW {
            l_struct_size: size_of::<OpenFileNameW>() as u32,
            hwnd_owner: find_main_window_hwnd().unwrap_or(null_mut()),
            h_instance: null_mut(),
            lpstr_filter: filter_w.as_ptr(),
            lpstr_custom_filter: null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: file_buf.as_mut_ptr(),
            n_max_file: file_buf.len() as u32,
            lpstr_file_title: null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: null(),
            lpstr_title: title_w.as_ptr(),
            flags: OFN_EXPLORER
                | OFN_PATHMUSTEXIST
                | OFN_FILEMUSTEXIST
                | OFN_NOCHANGEDIR
                | OFN_HIDEREADONLY,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: null(),
            l_cust_data: 0,
            lpfn_hook: null(),
            lp_template_name: null(),
            pv_reserved: null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };

        let ok = unsafe { GetOpenFileNameW(&mut ofn) };
        if ok == 0 {
            return None;
        }
        let end = file_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(file_buf.len());
        if end == 0 {
            return None;
        }
        Some(PathBuf::from(std::ffi::OsString::from_wide(
            &file_buf[..end],
        )))
    }

    pub fn save_text_file_dialog(
        title: &str,
        default_name: &str,
        f_txt: &str,
        f_all: &str,
    ) -> Option<PathBuf> {
        let mut filter_w: Vec<u16> = Vec::with_capacity(128);
        for (label, spec) in [(f_txt, "*.txt"), (f_all, "*.*")] {
            filter_w.extend(label.encode_utf16());
            filter_w.push(0);
            filter_w.extend(spec.encode_utf16());
            filter_w.push(0);
        }
        filter_w.push(0);

        let title_w = to_wide_null(title);
        let def_ext_w = to_wide_null("txt");
        let mut file_buf = vec![0u16; 4096];
        let def_u16: Vec<u16> = default_name.encode_utf16().collect();
        let mut copy_len = def_u16.len().min(file_buf.len() - 1);
        if copy_len > 0 && (0xD800..=0xDBFF).contains(&def_u16[copy_len - 1]) {
            copy_len -= 1;
        }
        file_buf[..copy_len].copy_from_slice(&def_u16[..copy_len]);

        let mut ofn = OpenFileNameW {
            l_struct_size: size_of::<OpenFileNameW>() as u32,
            hwnd_owner: find_main_window_hwnd().unwrap_or(null_mut()),
            h_instance: null_mut(),
            lpstr_filter: filter_w.as_ptr(),
            lpstr_custom_filter: null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: file_buf.as_mut_ptr(),
            n_max_file: file_buf.len() as u32,
            lpstr_file_title: null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: null(),
            lpstr_title: title_w.as_ptr(),
            flags: OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: def_ext_w.as_ptr(),
            l_cust_data: 0,
            lpfn_hook: null(),
            lp_template_name: null(),
            pv_reserved: null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };

        let ok = unsafe { GetSaveFileNameW(&mut ofn) };
        if ok == 0 {
            return None;
        }
        let end = file_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(file_buf.len());
        if end == 0 {
            return None;
        }
        Some(PathBuf::from(std::ffi::OsString::from_wide(
            &file_buf[..end],
        )))
    }

    /// 整理进程堆碎片并回收初始化期/突发任务后不再访问的冷内存页（如显卡驱动一次性 GLSL 编译器表）
    pub fn trim_process_memory() {
        unsafe {
            let mut heaps = [0isize; 32];
            let count = GetProcessHeaps(heaps.len() as u32, heaps.as_mut_ptr()) as usize;
            for &h in heaps.iter().take(count.min(heaps.len())) {
                if h != 0 {
                    let _ = HeapCompact(h, 0);
                }
            }
            let h_proc = GetCurrentProcess();
            let _ = SetProcessWorkingSetSize(h_proc, usize::MAX, usize::MAX);
        }
    }

    pub fn replace_file_atomic(src: &Path, dst: &Path) -> std::io::Result<()> {
        let src_w = to_wide_null(src);
        let dst_w = to_wide_null(dst);
        let ok = unsafe {
            MoveFileExW(
                src_w.as_ptr(),
                dst_w.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok != 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }
}

pub fn is_admin() -> bool {
    #[cfg(target_os = "windows")]
    {
        imp::is_admin()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn quote_windows_arg(arg: &str) -> String {
    if !arg.is_empty()
        && !arg
            .chars()
            .any(|c| c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\x0b' || c == '"')
    {
        return arg.to_string();
    }
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        if ch == '\\' {
            backslashes += 1;
        } else if ch == '"' {
            for _ in 0..(backslashes * 2 + 1) {
                out.push('\\');
            }
            out.push('"');
            backslashes = 0;
        } else {
            for _ in 0..backslashes {
                out.push('\\');
            }
            backslashes = 0;
            out.push(ch);
        }
    }
    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
    out
}

pub fn relaunch_as_admin(extra_args: &[&str]) -> bool {
    #[cfg(target_os = "windows")]
    {
        let Ok(exe) = env::current_exe() else {
            return false;
        };
        let work_dir = exe.parent().unwrap_or_else(|| Path::new("."));
        let params = extra_args
            .iter()
            .map(|a| quote_windows_arg(a))
            .collect::<Vec<_>>()
            .join(" ");
        imp::relaunch_as_admin(&exe, &params, work_dir)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (extra_args, Path::new("."));
        false
    }
}

pub fn detect_system_locale() -> String {
    #[cfg(target_os = "windows")]
    {
        if let Some(loc) = imp::system_locale_name() {
            return loc;
        }
    }
    env::var("LC_ALL")
        .or_else(|_| env::var("LANG"))
        .unwrap_or_else(|_| "zh-CN".to_string())
}

pub fn now_timestamp_str() -> String {
    #[cfg(target_os = "windows")]
    {
        imp::local_now_str()
    }
    #[cfg(not(target_os = "windows"))]
    {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        format!("{secs}")
    }
}

pub fn decode_ansi_or_gbk(raw: &[u8]) -> String {
    if raw.is_empty() {
        return String::new();
    }
    // 支持 Excel / PowerShell 导出的 UTF-16 LE / BE BOM
    if raw.len() >= 2 && raw[0] == 0xFF && raw[1] == 0xFE {
        let units: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if raw.len() >= 2 && raw[0] == 0xFE && raw[1] == 0xFF {
        let units: Vec<u16> = raw[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    // 剥离 UTF-8 BOM，避免 UTF-8 解码失败回退到 ANSI/GBK 时把 BOM 变成首列乱码
    let stripped = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(raw);
    if let Ok(utf8) = std::str::from_utf8(stripped) {
        return utf8.to_string();
    }
    #[cfg(target_os = "windows")]
    {
        imp::decode_gbk_bytes(stripped)
    }
    #[cfg(not(target_os = "windows"))]
    {
        String::from_utf8_lossy(stripped).into_owned()
    }
}

pub fn decode_console_bytes(raw: &[u8]) -> String {
    if raw.is_empty() {
        return String::new();
    }
    if let Ok(utf8) = std::str::from_utf8(raw) {
        return utf8.trim_start_matches('\u{feff}').to_string();
    }
    #[cfg(target_os = "windows")]
    {
        imp::decode_oem_bytes(raw)
    }
    #[cfg(not(target_os = "windows"))]
    {
        String::from_utf8_lossy(raw).into_owned()
    }
}

pub fn is_windows_10() -> bool {
    #[cfg(target_os = "windows")]
    {
        imp::is_windows_10()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn is_windows_11() -> bool {
    #[cfg(target_os = "windows")]
    {
        imp::is_windows_11()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn open_url_in_browser(url: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        imp::open_url_in_browser(url)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = url;
        false
    }
}

pub fn apply_window_backdrop(enable_glass: bool, is_dark: bool) -> bool {
    #[cfg(target_os = "windows")]
    {
        imp::apply_window_backdrop(enable_glass, is_dark)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (enable_glass, is_dark);
        true
    }
}

pub fn pick_table_file_dialog(
    title: &str,
    f_both: &str,
    f_xlsx: &str,
    f_csv: &str,
    f_all: &str,
) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        imp::pick_table_file_dialog(title, f_both, f_xlsx, f_csv, f_all)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (title, f_both, f_xlsx, f_csv, f_all);
        None
    }
}

pub fn save_text_file_dialog(
    title: &str,
    default_name: &str,
    f_txt: &str,
    f_all: &str,
) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        imp::save_text_file_dialog(title, default_name, f_txt, f_all)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (title, default_name, f_txt, f_all);
        None
    }
}

pub fn trim_process_memory() {
    #[cfg(target_os = "windows")]
    {
        imp::trim_process_memory();
    }
}

pub fn replace_file_atomic(src: &Path, dst: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        imp::replace_file_atomic(src, dst)
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::fs::rename(src, dst)
    }
}

pub fn generate_unique_hex(len: usize) -> String {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    let pid = std::process::id() as u64;
    let c = SEQ.fetch_add(1, Ordering::Relaxed);

    let mix = |mut z: u64| -> u64 {
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let hi = mix(nanos ^ (pid << 32) ^ c);
    let lo = mix(hi.wrapping_add(0x9E37_79B9_7F4A_7C15) ^ c.rotate_left(17));
    let full = format!("{hi:016x}{lo:016x}");
    full[..len.min(32)].to_string()
}
