use std::io::Read;
use std::net::{Ipv4Addr, Ipv6Addr, ToSocketAddrs, UdpSocket};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU16, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::models::NetworkInfo;
use crate::win_sys::decode_console_bytes;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn is_valid_ipv4(addr: &str) -> bool {
    let s = addr.trim();
    if s.is_empty() {
        return false;
    }
    match s.parse::<Ipv4Addr>() {
        Ok(ip) => ip.to_string() == s,
        Err(_) => false,
    }
}

pub fn dns_ipv4_problem(addr: &str) -> Option<&'static str> {
    let Ok(ip) = addr.trim().parse::<Ipv4Addr>() else {
        return Some("不是合法的 IPv4 地址");
    };
    let octs = ip.octets();
    if octs[0] == 0 {
        return Some("0.0.0.0 不能作为 DNS 服务器");
    }
    if octs == [255, 255, 255, 255] {
        return Some("广播地址不能作为 DNS 服务器");
    }
    if ip.is_multicast() {
        return Some("组播地址不能作为 DNS 服务器");
    }
    if (octs[0] & 0xF0) == 0xF0 {
        return Some("保留地址段（240.0.0.0/4）不能作为 DNS 服务器");
    }
    None
}

/// 零正则依赖解析自定义 DNS 输入框（支持英文/中文逗号、分号、空白分隔）
pub fn parse_custom_dns_input(raw_text: &str) -> Result<(String, Option<String>), String> {
    let cleaned = raw_text.trim();
    if cleaned.is_empty() {
        return Err(
            "自定义 DNS 输入框为空，请输入有效的 IPv4 地址（例如：1.1.1.1,1.0.0.1）。".to_string(),
        );
    }

    let parts: Vec<&str> = cleaned
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '，' | ';' | '；'))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    if parts.is_empty() {
        return Err("未检测到有效的 IPv4 地址。".to_string());
    }
    if parts.len() > 2 {
        return Err("最多支持填写主 DNS 与备 DNS 两个 IPv4 地址（用逗号分隔）。".to_string());
    }

    let primary = parts[0];
    if !is_valid_ipv4(primary) {
        return Err(format!(
            "主 DNS 地址无效：{primary}（请输入合法的 IPv4 地址）"
        ));
    }
    if let Some(problem) = dns_ipv4_problem(primary) {
        return Err(format!("主 DNS 地址无效：{primary}（{problem}）"));
    }

    let mut secondary: Option<String> = None;
    if parts.len() == 2 {
        let sec = parts[1];
        if !is_valid_ipv4(sec) {
            return Err(format!("备 DNS 地址无效：{sec}（请输入合法的 IPv4 地址）"));
        }
        if let Some(problem) = dns_ipv4_problem(sec) {
            return Err(format!("备 DNS 地址无效：{sec}（{problem}）"));
        }
        if sec != primary {
            secondary = Some(sec.to_string());
        }
    }

    Ok((primary.to_string(), secondary))
}

fn decode_cmd_bytes(raw: &[u8]) -> String {
    decode_console_bytes(raw).trim().to_string()
}

#[cfg(target_os = "windows")]
fn resolve_system_tool(program: &str) -> std::path::PathBuf {
    let lower = program.to_ascii_lowercase();
    let base = lower.strip_suffix(".exe").unwrap_or(&lower);
    if matches!(base, "netsh" | "ipconfig" | "reg" | "ping") {
        let sys_root = std::env::var_os("SystemRoot")
            .or_else(|| std::env::var_os("WINDIR"))
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
        let candidate = sys_root.join("System32").join(format!("{base}.exe"));
        if candidate.is_file() {
            return candidate;
        }
    } else if base == "powershell" {
        let sys_root = std::env::var_os("SystemRoot")
            .or_else(|| std::env::var_os("WINDIR"))
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
        let candidate = sys_root
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        if candidate.is_file() {
            return candidate;
        }
    }
    std::path::PathBuf::from(program)
}

pub fn run_cmd(program: &str, args: &[&str], timeout_secs: u64) -> (i32, String, String) {
    #[cfg(target_os = "windows")]
    let resolved_program = resolve_system_tool(program);
    #[cfg(target_os = "windows")]
    let mut cmd = Command::new(&resolved_program);
    #[cfg(not(target_os = "windows"))]
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return (-1, String::new(), format!("未找到系统命令：{program}"));
        }
        Err(e) => {
            return (-1, String::new(), format!("命令执行异常：{e}"));
        }
    };

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();

    let out_handle = thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(move || {
            let mut buf = Vec::new();
            if let Some(ref mut pipe) = stdout_pipe {
                let _ = pipe.read_to_end(&mut buf);
            }
            buf
        })
        .ok();
    let err_handle = thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(move || {
            let mut buf = Vec::new();
            if let Some(ref mut pipe) = stderr_pipe {
                let _ = pipe.read_to_end(&mut buf);
            }
            buf
        })
        .ok();

    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Ok(st),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    // 超时不阻塞 join 读线程：Windows 下子进程派生的孙子进程可能继承管道写端导致 join 永久挂起
                    drop(out_handle);
                    drop(err_handle);
                    return (
                        -1,
                        String::new(),
                        format!("命令执行超时（超过 {timeout_secs} 秒）：{program}"),
                    );
                }
                thread::sleep(Duration::from_millis(12));
            }
            Err(e) => break Err(e),
        }
    };

    let out_bytes = out_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let err_bytes = err_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    match status {
        Ok(st) => {
            let code = st.code().unwrap_or(-1);
            (
                code,
                decode_cmd_bytes(&out_bytes),
                decode_cmd_bytes(&err_bytes),
            )
        }
        Err(e) => (-1, String::new(), format!("命令执行异常：{e}")),
    }
}

// ==================== Windows 原生 IP Helper (iphlpapi.dll) 网卡探测与 ICMP 测速 ====================

#[cfg(target_os = "windows")]
mod win_net {
    use std::ffi::c_void;
    use std::net::{Ipv4Addr, Ipv6Addr};
    use std::ptr::{null, null_mut};
    use std::time::Instant;

    const AF_UNSPEC: u32 = 0;
    const AF_INET: u16 = 2;
    const AF_INET6: u16 = 23;
    const ERROR_BUFFER_OVERFLOW: u32 = 111;
    const NO_ERROR: u32 = 0;
    const GAA_FLAG_INCLUDE_PREFIX: u32 = 0x0010;
    const GAA_FLAG_INCLUDE_GATEWAYS: u32 = 0x0080;

    const IF_OPER_STATUS_UP: i32 = 1;
    const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
    const IF_TYPE_IEEE80211: u32 = 71;
    const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;

    const HKEY_LOCAL_MACHINE: isize = -2147483646i32 as isize; // 0x80000002
    const KEY_READ: u32 = 0x20019;
    #[allow(dead_code)]
    const INVALID_HANDLE_VALUE: isize = -1;

    #[repr(C)]
    struct SockAddrIn {
        sin_family: u16,
        sin_port: u16,
        sin_addr: [u8; 4],
        sin_zero: [u8; 8],
    }

    #[repr(C)]
    struct SockAddrIn6 {
        sin6_family: u16,
        sin6_port: u16,
        sin6_flowinfo: u32,
        sin6_addr: [u8; 16],
        sin6_scope_id: u32,
    }

    #[repr(C)]
    struct SocketAddress {
        lp_sockaddr: *const SockAddrIn,
        i_sockaddr_length: i32,
    }

    #[repr(C)]
    struct IpAdapterAddrNode {
        alignment: u64,
        next: *const IpAdapterAddrNode,
        address: SocketAddress,
    }

    #[repr(C)]
    struct IpAdapterAddressesLh {
        length: u32,
        if_index: u32,
        next: *const IpAdapterAddressesLh,
        adapter_name: *const u8,
        first_unicast_address: *const IpAdapterAddrNode,
        first_anycast_address: *const c_void,
        first_multicast_address: *const c_void,
        first_dns_server_address: *const IpAdapterAddrNode,
        dns_suffix: *const u16,
        description: *const u16,
        friendly_name: *const u16,
        physical_address: [u8; 8],
        physical_address_length: u32,
        flags: u32,
        mtu: u32,
        if_type: u32,
        oper_status: i32,
        ipv6_if_index: u32,
        zone_indices: [u32; 16],
        first_prefix: *const c_void,
        transmit_link_speed: u64,
        receive_link_speed: u64,
        first_wins_server_address: *const c_void,
        first_gateway_address: *const IpAdapterAddrNode,
        ipv4_metric: u32,
        ipv6_metric: u32,
    }

    #[link(name = "iphlpapi")]
    extern "system" {
        fn GetAdaptersAddresses(
            family: u32,
            flags: u32,
            reserved: *mut c_void,
            adapter_addresses: *mut IpAdapterAddressesLh,
            size_pointer: *mut u32,
        ) -> u32;
        fn GetBestInterface(dw_dest_addr: u32, pdw_best_if_index: *mut u32) -> u32;
        #[allow(dead_code)]
        fn IcmpCreateFile() -> isize;
        #[allow(dead_code)]
        fn IcmpCloseHandle(icmp_handle: isize) -> i32;
        #[allow(dead_code)]
        fn IcmpSendEcho(
            icmp_handle: isize,
            destination_address: u32,
            request_data: *const u8,
            request_size: u16,
            request_options: *const c_void,
            reply_buffer: *mut u8,
            reply_size: u32,
            timeout: u32,
        ) -> u32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            h_key: isize,
            lp_sub_key: *const u16,
            ul_options: u32,
            sam_desired: u32,
            phk_result: *mut isize,
        ) -> i32;
        fn RegQueryValueExW(
            h_key: isize,
            lp_value_name: *const u16,
            lp_reserved: *const u32,
            lp_type: *mut u32,
            lp_data: *mut u8,
            lpcb_data: *mut u32,
        ) -> i32;
        fn RegCloseKey(h_key: isize) -> i32;
    }

    unsafe fn pwstr_to_string(ptr: *const u16) -> String {
        if ptr.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
    }

    unsafe fn pcstr_to_string(ptr: *const u8) -> String {
        if ptr.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        String::from_utf8_lossy(std::slice::from_raw_parts(ptr, len)).into_owned()
    }

    unsafe fn collect_ipv4_chain(
        mut node: *const IpAdapterAddrNode,
        allow_loopback: bool,
    ) -> Vec<String> {
        let mut out = Vec::new();
        let mut guard = 0usize;
        while !node.is_null() && guard < 32 {
            guard += 1;
            let sa = (*node).address.lp_sockaddr;
            if !sa.is_null()
                && (*node).address.i_sockaddr_length >= 16
                && (*sa).sin_family == AF_INET
            {
                let oct = (*sa).sin_addr;
                let ip = Ipv4Addr::new(oct[0], oct[1], oct[2], oct[3]);
                if !ip.is_unspecified() && (allow_loopback || !ip.is_loopback()) {
                    let s = ip.to_string();
                    if !out.contains(&s) {
                        out.push(s);
                    }
                }
            }
            node = (*node).next;
        }
        out
    }

    unsafe fn collect_ipv6_chain(
        mut node: *const IpAdapterAddrNode,
        allow_loopback: bool,
    ) -> Vec<String> {
        let mut out = Vec::new();
        let mut guard = 0usize;
        while !node.is_null() && guard < 32 {
            guard += 1;
            let sa = (*node).address.lp_sockaddr;
            if !sa.is_null()
                && (*node).address.i_sockaddr_length >= 28
                && (*sa).sin_family == AF_INET6
            {
                let sa6 = sa.cast::<SockAddrIn6>();
                let ip = Ipv6Addr::from((*sa6).sin6_addr);
                // 过滤 site-local fec0:0:0:ffff:: Windows 默认占位 DNS 及未指定地址（DNS 列表保留 ::1 本机代理）
                let segs = ip.segments();
                let is_win_fec0_dummy =
                    segs[0] == 0xfec0 && segs[1] == 0 && segs[2] == 0 && segs[3] == 0xffff;
                if !ip.is_unspecified()
                    && (allow_loopback || !ip.is_loopback())
                    && !is_win_fec0_dummy
                {
                    let s = ip.to_string();
                    if !out.contains(&s) {
                        out.push(s);
                    }
                }
            }
            node = (*node).next;
        }
        out
    }

    fn query_registry_is_dhcp_dns_in_service(service: &str, guid_str: &str) -> Option<bool> {
        if guid_str.is_empty() {
            return None;
        }
        let subkey = format!(
            "SYSTEM\\CurrentControlSet\\Services\\{service}\\Parameters\\Interfaces\\{guid_str}"
        );
        let subkey_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
        let val_name_w: Vec<u16> = "NameServer\0".encode_utf16().collect();

        unsafe {
            let mut hkey: isize = 0;
            if RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                subkey_w.as_ptr(),
                0,
                KEY_READ,
                &mut hkey,
            ) != 0
                || hkey == 0
            {
                return None;
            }

            let mut buf = [0u16; 256];
            let mut cb = (buf.len() * 2) as u32;
            let mut reg_type = 0u32;
            let rc = RegQueryValueExW(
                hkey,
                val_name_w.as_ptr(),
                null(),
                &mut reg_type,
                buf.as_mut_ptr().cast(),
                &mut cb,
            );
            RegCloseKey(hkey);

            if rc == 2 {
                // ERROR_FILE_NOT_FOUND: NameServer 键不存在表示使用 DHCP 自动获取
                return Some(true);
            }
            if rc == 234 {
                // ERROR_MORE_DATA: NameServer 内容超过缓冲，说明存在较长的静态 DNS 列表
                return Some(false);
            }
            if rc != 0 {
                return None;
            }
            let u16_len = (cb as usize / 2).min(buf.len());
            let end = buf[..u16_len]
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(u16_len);
            let ns = String::from_utf16_lossy(&buf[..end]);
            Some(ns.trim().is_empty())
        }
    }

    fn query_registry_is_dhcp_dns(guid_str: &str) -> Option<bool> {
        query_registry_is_dhcp_dns_in_service("Tcpip", guid_str)
    }

    fn query_registry_is_dhcp_ipv6_dns(guid_str: &str) -> Option<bool> {
        query_registry_is_dhcp_dns_in_service("Tcpip6", guid_str)
    }

    fn is_virtual_adapter(alias: &str, desc: &str) -> bool {
        let combined = format!("{alias} {desc}").to_lowercase();
        [
            "hyper-v",
            "vethernet",
            "vmware",
            "virtualbox",
            "vbox",
            "wsl",
            "loopback",
            "npcap",
            "tap-windows",
            "wintun",
            "tailscale",
            "zerotier",
            "bluetooth",
        ]
        .iter()
        .any(|kw| combined.contains(kw))
    }

    pub struct RawAdapterSnapshot {
        pub if_index: u32,
        pub ipv6_if_index: u32,
        pub alias: String,
        pub desc: String,
        pub if_type: u32,
        pub ipv4: String,
        pub is_default_route: bool,
        pub is_dhcp_dns: bool,
        pub dns_servers: Vec<String>,
        pub is_dhcp_ipv6_dns: bool,
        pub ipv6_dns_servers: Vec<String>,
    }

    pub fn query_all_adapters_native() -> Vec<RawAdapterSnapshot> {
        unsafe {
            let mut best_if_idx: u32 = 0;
            let probe_dest = u32::from_ne_bytes([8, 8, 8, 8]);
            let has_best = GetBestInterface(probe_dest, &mut best_if_idx) == NO_ERROR;

            let flags = GAA_FLAG_INCLUDE_PREFIX | GAA_FLAG_INCLUDE_GATEWAYS;
            let mut buf_len: u32 = 48 * 1024;
            let mut raw_buf: Vec<u64> = vec![0u64; (buf_len as usize + 7) / 8];

            let mut ret = ERROR_BUFFER_OVERFLOW;
            for _ in 0..3 {
                ret = GetAdaptersAddresses(
                    AF_UNSPEC,
                    flags,
                    null_mut(),
                    raw_buf.as_mut_ptr().cast(),
                    &mut buf_len,
                );
                if ret != ERROR_BUFFER_OVERFLOW {
                    break;
                }
                raw_buf.resize((buf_len as usize + 7) / 8, 0);
            }
            if ret != NO_ERROR {
                return Vec::new();
            }

            struct Candidate {
                score: i32,
                metric: u32,
                snap: RawAdapterSnapshot,
            }

            let mut candidates: Vec<Candidate> = Vec::new();
            let mut cur: *const IpAdapterAddressesLh = raw_buf.as_ptr().cast();
            let mut guard = 0usize;

            while !cur.is_null() && guard < 512 {
                guard += 1;
                let item = &*cur;
                if item.oper_status == IF_OPER_STATUS_UP
                    && item.if_type != IF_TYPE_SOFTWARE_LOOPBACK
                {
                    let alias = pwstr_to_string(item.friendly_name);
                    let desc = pwstr_to_string(item.description);
                    let guid = pcstr_to_string(item.adapter_name);
                    let unicast = collect_ipv4_chain(item.first_unicast_address, false);
                    let unicast_v6 = collect_ipv6_chain(item.first_unicast_address, false);
                    let gateways = collect_ipv4_chain(item.first_gateway_address, false);
                    let dns_servers = collect_ipv4_chain(item.first_dns_server_address, true);
                    let ipv6_dns_servers = collect_ipv6_chain(item.first_dns_server_address, true);

                    let is_phys_type = matches!(
                        item.if_type,
                        IF_TYPE_ETHERNET_CSMACD | IF_TYPE_IEEE80211
                    );
                    let is_virt = is_virtual_adapter(&alias, &desc);
                    let is_default_route = has_best && item.if_index == best_if_idx;

                    // 列出所有已启用且有 IPv4/IPv6 地址或网关的物理/虚拟适配器
                    if !unicast.is_empty() || !unicast_v6.is_empty() || !gateways.is_empty() {
                        let mut score = 0i32;
                        if is_default_route {
                            score += 100;
                        }
                        if is_phys_type {
                            score += 50;
                        }
                        if !is_virt {
                            score += 40;
                        }
                        if !gateways.is_empty() {
                            score += 30;
                        }
                        if !unicast.is_empty() {
                            score += 15;
                        }

                        let is_dhcp_dns = query_registry_is_dhcp_dns(&guid)
                            .unwrap_or_else(|| dns_servers.is_empty());
                        let is_dhcp_ipv6_dns = query_registry_is_dhcp_ipv6_dns(&guid)
                            .unwrap_or_else(|| ipv6_dns_servers.is_empty());

                        candidates.push(Candidate {
                            score,
                            metric: item.ipv4_metric,
                            snap: RawAdapterSnapshot {
                                if_index: item.if_index,
                                ipv6_if_index: item.ipv6_if_index,
                                alias,
                                desc,
                                if_type: item.if_type,
                                ipv4: unicast
                                    .into_iter()
                                    .next()
                                    .unwrap_or_else(|| "-".to_string()),
                                is_default_route,
                                is_dhcp_dns,
                                dns_servers,
                                is_dhcp_ipv6_dns,
                                ipv6_dns_servers,
                            },
                        });
                    }
                }
                cur = item.next;
            }

            candidates.sort_by(|a, b| {
                b.score
                    .cmp(&a.score)
                    .then_with(|| a.metric.cmp(&b.metric))
            });
            candidates.into_iter().map(|c| c.snap).collect()
        }
    }

    /// 原生 Win32 `IcmpSendEcho` 零子进程延迟探测（无需管理员权限，耗时与内存仅为外部 `ping.exe` 的 1/20）
    #[allow(dead_code)]
    pub fn icmp_ping_ipv4(ip: Ipv4Addr, timeout_ms: u32) -> Option<(bool, Option<f64>)> {
        unsafe {
            let handle = IcmpCreateFile();
            if handle == INVALID_HANDLE_VALUE || handle == 0 {
                return None;
            }

            let dest = u32::from_ne_bytes(ip.octets());
            let payload = *b"DNSSW210";
            let mut reply_buf = [0u64; 32]; // 256 字节 8 字节对齐缓冲区

            let t0 = Instant::now();
            let count = IcmpSendEcho(
                handle,
                dest,
                payload.as_ptr(),
                payload.len() as u16,
                null(),
                reply_buf.as_mut_ptr().cast(),
                (reply_buf.len() * 8) as u32,
                timeout_ms.max(200),
            );
            let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
            IcmpCloseHandle(handle);

            if count == 0 {
                return Some((false, None));
            }

            let bytes: &[u8] =
                std::slice::from_raw_parts(reply_buf.as_ptr().cast(), reply_buf.len() * 8);
            let reply_addr = u32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            let status = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
            let rtt_u32 = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);

            if status == 0 && reply_addr == dest {
                let ms = if rtt_u32 > 0 {
                    wall_ms.min(rtt_u32 as f64 + 1.5).max(rtt_u32 as f64 * 0.85)
                } else {
                    wall_ms.clamp(0.4, 2.0)
                };
                Some((true, Some((ms * 10.0).round() / 10.0)))
            } else {
                Some((false, None))
            }
        }
    }
}

fn disconnected_info(alias: &str, media: &str) -> NetworkInfo {
    NetworkInfo {
        connected: false,
        degraded: false,
        is_default_route: false,
        if_index: None,
        ipv6_if_index: None,
        interface_alias: alias.to_string(),
        media_type: media.to_string(),
        adapter_display: alias.to_string(),
        dns_mode: "未知".to_string(),
        primary_dns: "-".to_string(),
        secondary_dns: "-".to_string(),
        ipv6_dns_mode: "未知".to_string(),
        ipv6_primary_dns: "-".to_string(),
        ipv6_secondary_dns: "-".to_string(),
        effective_dns: Vec::new(),
        ipv4: "-".to_string(),
        note: None,
        error: None,
    }
}

#[cfg(target_os = "windows")]
fn snapshot_to_network_info(snap: win_net::RawAdapterSnapshot) -> NetworkInfo {
    let alias = if snap.alias.trim().is_empty() {
        "未知接口".to_string()
    } else {
        snap.alias.trim().to_string()
    };

    let media_combined = format!("{} {}", snap.desc, alias).to_lowercase();
    let alias_low = alias.to_lowercase();

    let (media_label, is_default_alias) = if snap.if_type == 71
        || ["802.11", "wireless", "wi-fi", "wifi", "wlan", "无线"]
            .iter()
            .any(|k| media_combined.contains(k))
    {
        (
            "WLAN 无线".to_string(),
            matches!(
                alias_low.as_str(),
                "wlan" | "wi-fi" | "wifi" | "无线网络连接" | "无线局域网"
            ),
        )
    } else if snap.if_type == 6
        || [
            "802.3", "ethernet", "gigabit", "realtek", "intel", "以太网", "有线",
        ]
        .iter()
        .any(|k| media_combined.contains(k))
    {
        (
            "以太网".to_string(),
            matches!(alias_low.as_str(), "以太网" | "ethernet" | "本地连接"),
        )
    } else {
        ("网络适配器".to_string(), false)
    };

    let adapter_display = if is_default_alias || alias.is_empty() {
        media_label.clone()
    } else {
        format!("{media_label} ({alias})")
    };

    let (dns_mode, primary, secondary) = if snap.is_dhcp_dns {
        let pri = snap
            .dns_servers
            .first()
            .cloned()
            .unwrap_or_else(|| "自动分配".to_string());
        let sec = if let Some(s) = snap.dns_servers.get(1) {
            s.clone()
        } else if snap.dns_servers.is_empty() {
            "自动分配".to_string()
        } else {
            "无".to_string()
        };
        ("自动 (DHCP)".to_string(), pri, sec)
    } else {
        let pri = snap
            .dns_servers
            .first()
            .cloned()
            .unwrap_or_else(|| "未设置".to_string());
        let sec = snap
            .dns_servers
            .get(1)
            .cloned()
            .unwrap_or_else(|| "（空）".to_string());
        ("手动指定".to_string(), pri, sec)
    };

    let (ipv6_dns_mode, ipv6_primary, ipv6_secondary) = if snap.is_dhcp_ipv6_dns {
        let pri = snap
            .ipv6_dns_servers
            .first()
            .cloned()
            .unwrap_or_else(|| "自动分配".to_string());
        let sec = if let Some(s) = snap.ipv6_dns_servers.get(1) {
            s.clone()
        } else if snap.ipv6_dns_servers.is_empty() {
            "自动分配".to_string()
        } else {
            "无".to_string()
        };
        ("自动 (DHCP)".to_string(), pri, sec)
    } else {
        let pri = snap
            .ipv6_dns_servers
            .first()
            .cloned()
            .unwrap_or_else(|| "未设置".to_string());
        let sec = snap
            .ipv6_dns_servers
            .get(1)
            .cloned()
            .unwrap_or_else(|| "（空）".to_string());
        ("手动指定".to_string(), pri, sec)
    };

    NetworkInfo {
        connected: true,
        degraded: false,
        is_default_route: snap.is_default_route,
        if_index: if snap.if_index > 0 { Some(snap.if_index) } else { None },
        ipv6_if_index: if snap.ipv6_if_index > 0 { Some(snap.ipv6_if_index) } else { None },
        interface_alias: alias,
        media_type: media_label,
        adapter_display,
        dns_mode,
        primary_dns: primary,
        secondary_dns: secondary,
        ipv6_dns_mode,
        ipv6_primary_dns: ipv6_primary,
        ipv6_secondary_dns: ipv6_secondary,
        effective_dns: snap.dns_servers,
        ipv4: snap.ipv4,
        note: None,
        error: None,
    }
}

pub fn list_active_adapters() -> Vec<NetworkInfo> {
    #[cfg(target_os = "windows")]
    {
        let snaps = win_net::query_all_adapters_native();
        if !snaps.is_empty() {
            return snaps.into_iter().map(snapshot_to_network_info).collect();
        }
    }

    let fallback = get_active_network_info();
    if fallback.connected {
        vec![fallback]
    } else {
        Vec::new()
    }
}

pub fn get_active_network_info() -> NetworkInfo {
    #[cfg(target_os = "windows")]
    {
        let mut snaps = win_net::query_all_adapters_native();
        if !snaps.is_empty() {
            return snapshot_to_network_info(snaps.remove(0));
        }
    }

    // 降级探测回退（UDP 路由探测）
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:53").is_ok() {
            if let Ok(local_addr) = sock.local_addr() {
                let ip = local_addr.ip();
                if !ip.is_unspecified() && !ip.is_loopback() {
                    return NetworkInfo {
                        connected: true,
                        degraded: true,
                        is_default_route: true,
                        if_index: None,
                        ipv6_if_index: None,
                        interface_alias: "默认网络接口".to_string(),
                        media_type: "以太网 / WLAN".to_string(),
                        adapter_display: "以太网 / WLAN".to_string(),
                        dns_mode: "自动 (DHCP)".to_string(),
                        primary_dns: "自动".to_string(),
                        secondary_dns: "自动".to_string(),
                        ipv6_dns_mode: "自动 (DHCP)".to_string(),
                        ipv6_primary_dns: "自动".to_string(),
                        ipv6_secondary_dns: "自动".to_string(),
                        effective_dns: Vec::new(),
                        ipv4: ip.to_string(),
                        note: Some("未能完整读取 Windows 适配器详情".to_string()),
                        error: None,
                    };
                }
            }
        }
    }

    disconnected_info("未连接", "无活跃连接")
}

pub fn resolve_target_adapter_by_index(preferred_if_index: Option<u32>) -> Result<NetworkInfo, String> {
    let adapters = list_active_adapters();
    let info = if let Some(target_idx) = preferred_if_index {
        match adapters
            .into_iter()
            .find(|a| a.if_index == Some(target_idx) || a.ipv6_if_index == Some(target_idx))
        {
            Some(found) => found,
            None => {
                return Err(
                    "所选网络适配器已断开或不可用，为避免误修改其他网卡已中止。请点击「刷新」后重试。"
                        .to_string(),
                );
            }
        }
    } else {
        adapters
            .into_iter()
            .next()
            .unwrap_or_else(get_active_network_info)
    };

    if !info.connected {
        return Err("当前没有处于连接状态的以太网或 WLAN 适配器。".to_string());
    }
    if info.degraded {
        let note = info
            .note
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("未知原因");
        return Err(format!(
            "无法读取当前网卡的详细信息，为避免误操作已中止（{note}）。请点击「刷新网络状态」后重试。"
        ));
    }
    Ok(info)
}

#[allow(dead_code)]
pub fn resolve_target_adapter() -> Result<NetworkInfo, String> {
    resolve_target_adapter_by_index(None)
}

pub fn flush_dns_cache() -> (bool, String) {
    let (rc, out, err) = run_cmd("ipconfig", &["/flushdns"], 10);
    let raw_source = if !out.is_empty() { &out } else { &err };
    let raw_detail = raw_source.split_whitespace().collect::<Vec<_>>().join(" ");
    if rc == 0 {
        return (true, "已成功刷新本机 DNS 解析缓存。".to_string());
    }

    let raw_low = raw_detail.to_lowercase();
    if raw_detail.contains("提升")
        || raw_detail.contains("提高")
        || raw_detail.contains("權限")
        || raw_detail.contains("拒绝")
        || raw_detail.contains("拒絕")
        || raw_detail.contains("昇格")
        || raw_detail.contains("拒否")
        || raw_detail.contains("管理者")
        || raw_low.contains("elevation")
        || raw_low.contains("denied")
        || raw_low.contains("administrator")
    {
        return (
            false,
            format!(
                "刷新本机 DNS 缓存受系统安全策略限制（{raw_detail}），请先点击右上角「提升为管理员」后再试。"
            ),
        );
    }

    let fallback = if !raw_detail.is_empty() {
        raw_detail
    } else {
        "未知错误".to_string()
    };
    (false, format!("刷新本机 DNS 缓存失败：{fallback}"))
}

fn netsh_iface_target(interface_alias: &str, if_index: Option<u32>) -> String {
    match if_index {
        Some(idx) if idx > 0 => idx.to_string(),
        _ => interface_alias.to_string(),
    }
}

pub fn apply_dns_dhcp(interface_alias: &str, if_index: Option<u32>) -> (bool, String) {
    if !cfg!(target_os = "windows") {
        return (
            false,
            "当前非 Windows 系统，无法修改 Windows 网卡 DNS。".to_string(),
        );
    }
    let target = netsh_iface_target(interface_alias, if_index);
    let name_arg = format!("name={target}");
    let (rc, out, err) = run_cmd(
        "netsh",
        &[
            "interface",
            "ipv4",
            "set",
            "dnsservers",
            &name_arg,
            "source=dhcp",
        ],
        15,
    );
    if rc == 0 {
        let _ = flush_dns_cache();
        return (
            true,
            format!("已将【{interface_alias}】恢复为自动获取 DNS（DHCP）。"),
        );
    }
    let reason = if !err.is_empty() {
        err
    } else if !out.is_empty() {
        out
    } else {
        "未知错误".to_string()
    };
    (false, format!("恢复自动获取 DNS 失败：{reason}"))
}

pub fn apply_dns_static(
    interface_alias: &str,
    primary: &str,
    secondary: &str,
    if_index: Option<u32>,
) -> (bool, String) {
    if !cfg!(target_os = "windows") {
        return (
            false,
            "当前非 Windows 系统，无法修改 Windows 网卡 DNS。".to_string(),
        );
    }
    let primary = primary.trim();
    let secondary = secondary.trim();
    if !is_valid_ipv4(primary) {
        return (false, format!("主 DNS 地址无效：{primary}"));
    }
    if let Some(problem) = dns_ipv4_problem(primary) {
        return (false, format!("主 DNS 地址无效：{primary}（{problem}）"));
    }
    if !secondary.is_empty() && secondary != primary {
        if !is_valid_ipv4(secondary) {
            return (false, format!("备 DNS 地址无效：{secondary}"));
        }
        if let Some(problem) = dns_ipv4_problem(secondary) {
            return (false, format!("备 DNS 地址无效：{secondary}（{problem}）"));
        }
    }
    let target = netsh_iface_target(interface_alias, if_index);
    let name_arg = format!("name={target}");
    let addr1_arg = format!("address={primary}");

    let (rc1, out1, err1) = run_cmd(
        "netsh",
        &[
            "interface",
            "ipv4",
            "set",
            "dnsservers",
            &name_arg,
            "source=static",
            &addr1_arg,
            "validate=no",
        ],
        15,
    );
    if rc1 != 0 {
        let reason = if !err1.is_empty() {
            err1
        } else if !out1.is_empty() {
            out1
        } else {
            "未知错误".to_string()
        };
        return (false, format!("设置主 DNS ({primary}) 失败：{reason}"));
    }

    let mut sec_note = String::new();
    let has_valid_sec = !secondary.is_empty() && secondary != primary;
    let mut sec_added = false;
    if has_valid_sec {
        let addr2_arg = format!("address={secondary}");
        let (rc2, out2, err2) = run_cmd(
            "netsh",
            &[
                "interface",
                "ipv4",
                "add",
                "dnsservers",
                &name_arg,
                &addr2_arg,
                "index=2",
                "validate=no",
            ],
            15,
        );
        if rc2 == 0 {
            sec_added = true;
        } else {
            let detail = if !err2.is_empty() { err2 } else { out2 };
            sec_note = format!("；但添加备 DNS ({secondary}) 失败：{detail}");
        }
    }

    let (flush_ok, flush_msg) = flush_dns_cache();
    let sec_label = if !has_valid_sec {
        "（空）"
    } else if sec_added {
        secondary
    } else {
        "（添加失败）"
    };
    let flush_summary = if flush_ok {
        "已自动刷新 DNS 缓存".to_string()
    } else {
        format!("自动刷新 DNS 缓存提示：{flush_msg}")
    };

    (
        true,
        format!(
            "已将【{interface_alias}】切换为手动 DNS —— 主：{primary} / 备：{sec_label}，{flush_summary}{sec_note}。"
        ),
    )
}

#[allow(dead_code)]
fn extract_ping_ms(out: &str) -> Option<f64> {
    let low = out.to_lowercase();
    for marker in ["时间=", "时间<", "time=", "time<"] {
        if let Some(idx) = low.find(marker) {
            let after = low[idx + marker.len()..].trim_start();
            let num_len = after
                .bytes()
                .take_while(|b| b.is_ascii_digit() || *b == b'.')
                .count();
            if num_len > 0 {
                let tail = after[num_len..].trim_start();
                if tail.starts_with("ms") {
                    if let Ok(v) = after[..num_len].parse::<f64>() {
                        return Some(v);
                    }
                }
            }
        }
    }
    None
}

#[allow(dead_code)]
pub fn ping_ipv4(ip: &str, timeout_ms: u32) -> (bool, Option<f64>) {
    let Ok(parsed_ip) = ip.trim().parse::<Ipv4Addr>() else {
        return (false, None);
    };
    if ip.trim() != parsed_ip.to_string() {
        return (false, None);
    }

    #[cfg(target_os = "windows")]
    if let Some(res) = win_net::icmp_ping_ipv4(parsed_ip, timeout_ms) {
        return res;
    }

    let timeout_str = if cfg!(target_os = "windows") {
        timeout_ms.to_string()
    } else {
        ((timeout_ms.max(1000) + 500) / 1000).to_string()
    };

    let args: [&str; 5] = if cfg!(target_os = "windows") {
        ["-n", "1", "-w", &timeout_str, ip]
    } else {
        ["-c", "1", "-W", &timeout_str, ip]
    };

    let t0 = Instant::now();
    let (rc, out, _) = run_cmd("ping", &args, 5);
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

    if rc != 0 || !out.to_lowercase().contains("ttl=") {
        return (false, None);
    }

    if let Some(ms) = extract_ping_ms(&out) {
        return (true, Some(ms));
    }

    (true, Some((elapsed_ms * 10.0).round() / 10.0))
}

pub fn format_ping_single(ip: &str, reachable: bool, ms: Option<f64>) -> String {
    if ip.is_empty() {
        "空".to_string()
    } else if reachable {
        if let Some(v) = ms {
            format!("{:.0}ms", v)
        } else {
            "超时".to_string()
        }
    } else {
        "超时".to_string()
    }
}

// ==================== UDP 53 真实 DNS 解析测速与域名诊断（零外部依赖） ====================

static DNS_TX_ID: AtomicU16 = AtomicU16::new(0x1357);

fn build_dns_a_query_packet(tx_id: u16, domain: &str) -> Result<Vec<u8>, String> {
    let clean = domain.trim().trim_end_matches('.');
    if clean.is_empty() || clean.len() > 253 {
        return Err("域名格式无效，请输入合法域名（例如：github.com）。".to_string());
    }
    let mut pkt = Vec::with_capacity(64);
    // Header: ID(2), Flags(2)=0x0100 (RD=1), QDCOUNT=1, ANCOUNT=0, NSCOUNT=0, ARCOUNT=0
    pkt.extend_from_slice(&tx_id.to_be_bytes());
    pkt.extend_from_slice(&[0x01, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);

    for label in clean.split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err("域名格式无效，请检查各段名称。".to_string());
        }
        if !label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err("域名包含非法字符，请输入标准英文域名。".to_string());
        }
        pkt.push(label.len() as u8);
        pkt.extend_from_slice(label.as_bytes());
    }
    pkt.push(0x00); // root label
    pkt.extend_from_slice(&[0x00, 0x01]); // QTYPE = A (1)
    pkt.extend_from_slice(&[0x00, 0x01]); // QCLASS = IN (1)
    Ok(pkt)
}

fn skip_dns_name(buf: &[u8], mut pos: usize) -> Option<usize> {
    let mut guard = 0usize;
    while pos < buf.len() && guard < 64 {
        guard += 1;
        let len = buf[pos];
        if len == 0 {
            return Some(pos + 1);
        }
        let tag = len & 0xC0;
        if tag == 0xC0 {
            if pos + 2 > buf.len() {
                return None;
            }
            return Some(pos + 2);
        }
        if tag != 0 {
            // 非法保留标签位（01 / 10）
            return None;
        }
        pos += 1 + (len as usize);
    }
    None
}

fn parse_dns_a_answers(resp: &[u8], expected_tx_id: u16) -> Result<Vec<String>, String> {
    if resp.len() < 12 {
        return Err("DNS 响应报文长度不足".to_string());
    }
    let rx_id = u16::from_be_bytes([resp[0], resp[1]]);
    if rx_id != expected_tx_id {
        return Err("DNS 响应事务 ID 不匹配".to_string());
    }
    let flags = u16::from_be_bytes([resp[2], resp[3]]);
    if (flags & 0x8000) == 0 {
        return Err("收到的不是有效 DNS 响应包".to_string());
    }
    let rcode = flags & 0x000F;
    if rcode != 0 {
        let reason = match rcode {
            1 => "格式错误 (FORMERR)",
            2 => "服务器失败 (SERVFAIL)",
            3 => "域名不存在 (NXDOMAIN)",
            5 => "拒绝查询 (REFUSED)",
            _ => "解析异常",
        };
        return Err(format!("DNS 返回错误：{reason}"));
    }

    let qd_count = u16::from_be_bytes([resp[4], resp[5]]) as usize;
    let an_count = u16::from_be_bytes([resp[6], resp[7]]) as usize;
    let mut pos = 12usize;

    for _ in 0..qd_count {
        pos = skip_dns_name(resp, pos).ok_or_else(|| "解析 DNS 问题段失败".to_string())?;
        if pos + 4 > resp.len() {
            return Err("DNS 问题段越界".to_string());
        }
        pos += 4;
    }

    let mut ips = Vec::new();
    for _ in 0..an_count {
        let Some(after_name) = skip_dns_name(resp, pos) else {
            break;
        };
        pos = after_name;
        if pos + 10 > resp.len() {
            break;
        }
        let rtype = u16::from_be_bytes([resp[pos], resp[pos + 1]]);
        let rclass = u16::from_be_bytes([resp[pos + 2], resp[pos + 3]]);
        let rdlength = u16::from_be_bytes([resp[pos + 8], resp[pos + 9]]) as usize;
        pos += 10;
        if pos + rdlength > resp.len() {
            break;
        }
        if rtype == 1 && rclass == 1 && rdlength == 4 {
            let ip = Ipv4Addr::new(resp[pos], resp[pos + 1], resp[pos + 2], resp[pos + 3]);
            let s = ip.to_string();
            if !ips.contains(&s) {
                ips.push(s);
            }
        } else if rtype == 28 && rclass == 1 && rdlength == 16 {
            let mut octets = [0u8; 16];
            octets.copy_from_slice(&resp[pos..pos + 16]);
            let s = Ipv6Addr::from(octets).to_string();
            if !ips.contains(&s) {
                ips.push(s);
            }
        }
        pos += rdlength;
    }

    Ok(ips)
}

fn dns_udp53_probe_once(parsed_ip: Ipv4Addr, domain: &str, timeout_ms: u32) -> (bool, Option<f64>) {
    let tx_id = DNS_TX_ID.fetch_add(1, Ordering::Relaxed);
    let Ok(pkt) = build_dns_a_query_packet(tx_id, domain) else {
        return (false, None);
    };

    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
        return (false, None);
    };
    let dur = Duration::from_millis(timeout_ms.max(200) as u64);
    let _ = sock.set_read_timeout(Some(dur));
    let _ = sock.set_write_timeout(Some(dur));

    let target = (parsed_ip, 53u16);
    if sock.connect(target).is_err() {
        return (false, None);
    }
    let t0 = Instant::now();
    let deadline = t0 + dur;
    if sock.send(&pkt).is_err() {
        return (false, None);
    }

    let mut buf = [0u8; 512];
    loop {
        let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
            return (false, None);
        };
        let _ = sock.set_read_timeout(Some(rem));
        match sock.recv(&mut buf) {
            Ok(n) if n >= 12 => {
                let rx_id = u16::from_be_bytes([buf[0], buf[1]]);
                if rx_id != tx_id {
                    continue;
                }
                let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
                let flags = u16::from_be_bytes([buf[2], buf[3]]);
                let is_response = (flags & 0x8000) != 0;
                let rcode = flags & 0x000F;
                // rcode == 0 (NOERROR) 或 3 (NXDOMAIN) 均说明该 DNS 服务器正常响应 UDP 53 解析
                if is_response && (rcode == 0 || rcode == 3) {
                    return (true, Some((elapsed_ms * 10.0).round() / 10.0));
                }
                return (false, None);
            }
            Ok(_) => continue,
            Err(_) => return (false, None),
        }
    }
}

/// 标准库 UdpSocket 构造最小 DNS A 记录查询包，直测 UDP 53 真实解析耗时与可用性（支持指定区域探测域名与单次丢包重试）
pub fn dns_udp53_probe_ipv4_with_domain(ip: &str, domain: &str, timeout_ms: u32) -> (bool, Option<f64>) {
    let Ok(parsed_ip) = ip.trim().parse::<Ipv4Addr>() else {
        return (false, None);
    };
    if ip.trim() != parsed_ip.to_string() {
        return (false, None);
    }
    let total_ms = timeout_ms.max(250);
    if total_ms >= 600 {
        let first_ms = (total_ms * 3) / 5;
        let retry_ms = total_ms.saturating_sub(first_ms).max(250);
        let r1 = dns_udp53_probe_once(parsed_ip, domain, first_ms);
        if r1.0 {
            return r1;
        }
        dns_udp53_probe_once(parsed_ip, domain, retry_ms)
    } else {
        dns_udp53_probe_once(parsed_ip, domain, total_ms)
    }
}

pub fn dns_udp53_probe_ipv4(ip: &str, timeout_ms: u32) -> (bool, Option<f64>) {
    dns_udp53_probe_ipv4_with_domain(ip, "www.baidu.com", timeout_ms)
}

fn clean_diagnose_host(raw: &str) -> &str {
    let trimmed = raw.trim();
    let low = trimmed.to_ascii_lowercase();
    let without_scheme = if low.starts_with("https://") {
        &trimmed[8..]
    } else if low.starts_with("http://") {
        &trimmed[7..]
    } else {
        trimmed
    };
    let host_port = without_scheme
        .split(|c| matches!(c, '/' | '?' | '#'))
        .next()
        .unwrap_or("")
        .trim();
    // 仅在包含单个冒号（IPv4/域名:端口）时剥离端口，保留裸 IPv6
    if host_port.matches(':').count() == 1 {
        host_port.split(':').next().unwrap_or("").trim()
    } else {
        host_port
    }
}

/// 轻量 DNS 诊断工具：支持单个或多个域名/IPv4（用分号分隔）并发批量解析验证
pub fn diagnose_multi_targets(
    raw_input: &str,
    dns_server_opt: Option<&str>,
    timeout_ms: u32,
    allow_cn_semi: bool,
) -> Vec<(String, Result<(Vec<String>, f64, String), String>)> {
    let cleaned_targets: Vec<String> = raw_input
        .split(|c: char| c == ';' || (allow_cn_semi && c == '；'))
        .map(clean_diagnose_host)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();

    if cleaned_targets.len() <= 1 {
        return cleaned_targets
            .into_iter()
            .map(|clean| {
                let res = diagnose_single_target(&clean, dns_server_opt, timeout_ms);
                (clean, res)
            })
            .collect();
    }

    let worker_count = cleaned_targets.len().clamp(1, 6);
    let queue = std::sync::Mutex::new(
        cleaned_targets
            .into_iter()
            .enumerate()
            .collect::<std::collections::VecDeque<(usize, String)>>(),
    );
    let results = std::sync::Mutex::new(Vec::<(usize, String, Result<(Vec<String>, f64, String), String>)>::new());

    thread::scope(|s| {
        for _ in 0..worker_count {
            let q = &queue;
            let r = &results;
            s.spawn(move || loop {
                let next = q.lock().ok().and_then(|mut g| g.pop_front());
                let Some((idx, clean)) = next else { break };
                let res = diagnose_single_target(&clean, dns_server_opt, timeout_ms);
                if let Ok(mut g) = r.lock() {
                    g.push((idx, clean, res));
                }
            });
        }
    });

    let mut collected = results.into_inner().unwrap_or_default();
    collected.sort_by_key(|(idx, _, _)| *idx);
    collected.into_iter().map(|(_, k, v)| (k, v)).collect()
}

fn diagnose_single_target(
    clean: &str,
    dns_server_opt: Option<&str>,
    timeout_ms: u32,
) -> Result<(Vec<String>, f64, String), String> {
    if is_valid_ipv4(clean) {
        let (ok, ms_opt) = dns_udp53_probe_ipv4(clean, timeout_ms);
        if ok {
            Ok((
                vec![format!("UDP 53 可达 ({clean})")],
                ms_opt.unwrap_or(0.0),
                clean.to_string(),
            ))
        } else {
            Err(format!("IP {clean}:53 超时或不可达"))
        }
    } else {
        diagnose_domain_resolve(clean, dns_server_opt, timeout_ms)
    }
}

/// 轻量 DNS 诊断工具：验证域名解析结果 IP 与耗时
pub fn diagnose_domain_resolve(
    domain: &str,
    dns_server_opt: Option<&str>,
    timeout_ms: u32,
) -> Result<(Vec<String>, f64, String), String> {
    let clean = clean_diagnose_host(domain);
    if clean.is_empty() {
        return Err("请输入要验证解析的域名（例如：github.com）。".to_string());
    }

    // 优先向当前网卡生效的 IPv4 DNS 发送 UDP 53 真实查询
    if let Some(dns_ip) = dns_server_opt.filter(|s| is_valid_ipv4(s)) {
        let tx_id = DNS_TX_ID.fetch_add(1, Ordering::Relaxed);
        let pkt = build_dns_a_query_packet(tx_id, clean)?;
        let sock = UdpSocket::bind("0.0.0.0:0")
            .map_err(|e| format!("创建 UDP 套接字失败：{e}"))?;
        let dur = Duration::from_millis(timeout_ms.max(800) as u64);
        let _ = sock.set_read_timeout(Some(dur));
        let _ = sock.set_write_timeout(Some(dur));

        let parsed: Ipv4Addr = dns_ip
            .parse()
            .map_err(|_| format!("当前 DNS 地址无效：{dns_ip}"))?;
        sock.connect((parsed, 53))
            .map_err(|e| format!("连接 DNS 服务器失败：{e}"))?;
        let t0 = Instant::now();
        let deadline = t0 + dur;
        sock.send(&pkt)
            .map_err(|e| format!("发送 DNS 查询失败：{e}"))?;

        let mut buf = [0u8; 1500];
        let n = loop {
            let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                return Err(format!("向 {dns_ip}:53 查询 {clean} 超时或无响应"));
            };
            let _ = sock.set_read_timeout(Some(rem));
            match sock.recv(&mut buf) {
                Ok(n) if n >= 12 && u16::from_be_bytes([buf[0], buf[1]]) == tx_id => break n,
                Ok(_) => continue,
                Err(_) => return Err(format!("向 {dns_ip}:53 查询 {clean} 超时或无响应")),
            }
        };
        let elapsed_ms = (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
        let ips = parse_dns_a_answers(&buf[..n], tx_id)?;
        return Ok((ips, elapsed_ms, dns_ip.to_string()));
    }

    // 回退到系统默认解析器
    let t0 = Instant::now();
    let addrs = (clean, 80)
        .to_socket_addrs()
        .map_err(|e| format!("系统解析 {clean} 失败：{e}"))?;
    let elapsed_ms = (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
    let mut ips = Vec::new();
    for a in addrs {
        let s = a.ip().to_string();
        if !ips.contains(&s) {
            ips.push(s);
        }
    }
    Ok((ips, elapsed_ms, "系统默认".to_string()))
}

// ==================== IPv6 DNS 与 Windows 11 系统级 DoH 模板支持 ====================

pub fn is_valid_ipv6(addr: &str) -> bool {
    let s = addr.trim();
    let Ok(ip) = s.parse::<Ipv6Addr>() else {
        return false;
    };
    let is_link_local = (ip.segments()[0] & 0xffc0) == 0xfe80;
    !ip.is_unspecified() && !ip.is_multicast() && !is_link_local
}

/// 常见公共 IPv4 DNS 对应的 IPv6 DNS 与 Windows 11 DoH 模板映射
pub fn preset_ipv6_and_doh(primary_v4: &str) -> (Option<(&'static str, &'static str)>, Option<&'static str>) {
    match primary_v4.trim() {
        "8.8.8.8" | "8.8.4.4" => (
            Some(("2001:4860:4860::8888", "2001:4860:4860::8844")),
            Some("https://dns.google/dns-query"),
        ),
        "223.5.5.5" | "223.6.6.6" => (
            Some(("2400:3200::1", "2400:3200:baba::1")),
            Some("https://dns.alidns.com/dns-query"),
        ),
        "119.29.29.29" | "182.254.116.116" => (
            Some(("2402:4e00::", "2402:4e00:1::")),
            Some("https://doh.pub/dns-query"),
        ),
        "180.76.76.76" => (Some(("2400:da00::6666", "")), None),
        "101.226.4.6" | "218.30.118.6" | "123.125.81.6" | "140.207.198.6" => {
            (None, Some("https://doh.360.cn/dns-query"))
        }
        "1.1.1.1" | "1.0.0.1" => (
            Some(("2606:4700:4700::1111", "2606:4700:4700::1001")),
            Some("https://cloudflare-dns.com/dns-query"),
        ),
        "1.1.1.2" | "1.0.0.2" => (
            Some(("2606:4700:4700::1112", "2606:4700:4700::1002")),
            Some("https://security.cloudflare-dns.com/dns-query"),
        ),
        "1.1.1.3" | "1.0.0.3" => (
            Some(("2606:4700:4700::1113", "2606:4700:4700::1003")),
            Some("https://family.cloudflare-dns.com/dns-query"),
        ),
        "9.9.9.9" | "149.112.112.112" => (
            Some(("2620:fe::fe", "2620:fe::9")),
            Some("https://dns.quad9.net/dns-query"),
        ),
        "208.67.222.222" | "208.67.220.220" => (
            Some(("2620:119:35::35", "2620:119:53::53")),
            Some("https://doh.opendns.com/dns-query"),
        ),
        "94.140.14.14" | "94.140.15.15" => (
            Some(("2a10:50c0::ad1:ff", "2a10:50c0::ad2:ff")),
            Some("https://dns.adguard-dns.com/dns-query"),
        ),
        "76.76.2.0" | "76.76.10.0" => (
            Some(("2606:1a40::", "2606:1a40:1::")),
            Some("https://freedns.controld.com/p0"),
        ),
        "185.228.168.9" | "185.228.169.9" => (
            Some(("2a0d:2a00:1::2", "2a0d:2a00:2::2")),
            Some("https://doh.cleanbrowsing.org/doh/security-filter/"),
        ),
        "101.101.101.101" | "101.102.103.104" => (
            Some(("2001:de4::101", "2001:de4::102")),
            Some("https://dns.twnic.tw/dns-query"),
        ),
        "103.2.57.5" | "103.2.57.6" => (
            Some(("2404:1a8:7f01:a::3", "2404:1a8:7f01:b::3")),
            Some("https://public.dns.iij.jp/dns-query"),
        ),
        _ => (None, None),
    }
}

pub fn apply_ipv6_dns_static(
    interface_alias: &str,
    primary_v6: &str,
    secondary_v6: &str,
    if_index: Option<u32>,
) -> (bool, String) {
    let primary_v6 = primary_v6.trim();
    let secondary_v6 = secondary_v6.trim();
    if !cfg!(target_os = "windows") || !is_valid_ipv6(primary_v6) {
        return (false, "IPv6 DNS 地址无效".to_string());
    }
    if !secondary_v6.is_empty() && secondary_v6 != primary_v6 && !is_valid_ipv6(secondary_v6) {
        return (false, format!("IPv6 备 DNS 地址无效：{secondary_v6}"));
    }
    let target = netsh_iface_target(interface_alias, if_index);
    let name_arg = format!("name={target}");
    let addr1_arg = format!("address={primary_v6}");

    let (rc1, out1, err1) = run_cmd(
        "netsh",
        &[
            "interface",
            "ipv6",
            "set",
            "dnsservers",
            &name_arg,
            "source=static",
            &addr1_arg,
            "validate=no",
        ],
        15,
    );
    if rc1 != 0 {
        let reason = if !err1.is_empty() { err1 } else { out1 };
        return (false, format!("设置 IPv6 主 DNS ({primary_v6}) 失败：{reason}"));
    }

    let mut sec_note = String::new();
    let has_sec = !secondary_v6.is_empty() && secondary_v6 != primary_v6;
    let mut sec_added = false;
    if has_sec {
        let addr2_arg = format!("address={secondary_v6}");
        let (rc2, out2, err2) = run_cmd(
            "netsh",
            &[
                "interface",
                "ipv6",
                "add",
                "dnsservers",
                &name_arg,
                &addr2_arg,
                "index=2",
                "validate=no",
            ],
            15,
        );
        if rc2 == 0 {
            sec_added = true;
        } else {
            let detail = if !err2.is_empty() { err2 } else { out2 };
            sec_note = format!("（备 IPv6 DNS 添加失败：{detail}）");
        }
    }

    let _ = flush_dns_cache();
    let sec_label = if !has_sec {
        "（空）"
    } else if sec_added {
        secondary_v6
    } else {
        "（添加失败）"
    };
    (
        true,
        format!("IPv6 DNS 已同步：{primary_v6} / {sec_label}{sec_note}"),
    )
}

pub fn apply_ipv6_dns_dhcp(interface_alias: &str, if_index: Option<u32>) -> (bool, String) {
    if !cfg!(target_os = "windows") {
        return (false, String::new());
    }
    let target = netsh_iface_target(interface_alias, if_index);
    let name_arg = format!("name={target}");
    let (rc, out, err) = run_cmd(
        "netsh",
        &[
            "interface",
            "ipv6",
            "set",
            "dnsservers",
            &name_arg,
            "source=dhcp",
        ],
        15,
    );
    if rc == 0 {
        let _ = flush_dns_cache();
        (true, "IPv6 DNS 已恢复自动获取 (DHCP)".to_string())
    } else {
        let reason = if !err.is_empty() { err } else { out };
        (false, reason)
    }
}

/// 开启或关闭指定网络适配器的「Internet 协议版本 6 (TCP/IPv6)」(ms_tcpip6) 绑定
pub fn set_adapter_ipv6_enabled(interface_alias: &str, enable: bool) -> (bool, String) {
    if !cfg!(target_os = "windows") {
        return (
            false,
            "当前非 Windows 系统，无法修改网卡 IPv6 协议状态。".to_string(),
        );
    }
    let alias_trimmed = interface_alias.trim();
    if alias_trimmed.is_empty() {
        return (false, "未找到有效的网络适配器名称。".to_string());
    }
    let escaped = alias_trimmed.replace('\'', "''");
    let cmdlet = if enable {
        "Enable-NetAdapterBinding"
    } else {
        "Disable-NetAdapterBinding"
    };
    let ps_cmd = format!(
        "$ErrorActionPreference='Stop'; {cmdlet} -Name '{escaped}' -ComponentID ms_tcpip6 -Confirm:$false"
    );
    let (rc, out, err) = run_cmd(
        "powershell",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &ps_cmd,
        ],
        20,
    );
    let action_label = if enable { "开启" } else { "关闭" };
    if rc == 0 {
        let _ = flush_dns_cache();
        (
            true,
            format!("已{action_label}【{alias_trimmed}】的 Internet 协议版本 6 (TCP/IPv6)。"),
        )
    } else {
        let reason = if !err.is_empty() {
            err
        } else if !out.is_empty() {
            out
        } else {
            "未知错误".to_string()
        };
        (
            false,
            format!("{action_label}【{alias_trimmed}】IPv6 协议失败：{reason}"),
        )
    }
}

pub fn is_valid_doh_template(tpl: &str) -> bool {
    let t = tpl.trim();
    t.len() > 8
        && t.len() <= 256
        && t.to_ascii_lowercase().starts_with("https://")
        && !t
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '\'')
}

pub fn apply_win11_doh_template(server_ip: &str, doh_template: &str) -> (bool, String) {
    let srv = server_ip.trim();
    let tpl = doh_template.trim();
    if !cfg!(target_os = "windows")
        || !crate::win_sys::is_windows_11()
        || (!is_valid_ipv4(srv) && !is_valid_ipv6(srv))
        || !is_valid_doh_template(tpl)
    {
        return (false, String::new());
    }
    let srv_arg = format!("server={srv}");
    let tpl_arg = format!("dohtemplate={tpl}");
    // 允许 udpfallback=yes，防止受限网络屏蔽 443 DoH 时完全断网
    let (rc, out, err) = run_cmd(
        "netsh",
        &[
            "dns",
            "add",
            "encryption",
            &srv_arg,
            &tpl_arg,
            "autoupgrade=yes",
            "udpfallback=yes",
        ],
        15,
    );
    if rc == 0 {
        return (true, format!("Win11 DoH 已启用 ({srv} -> {tpl})"));
    }
    // 规则已存在（如 Win11 内置 8.8.8.8/1.1.1.1 或重复切换）时改用 set 更新
    let (rc2, out2, err2) = run_cmd(
        "netsh",
        &[
            "dns",
            "set",
            "encryption",
            &srv_arg,
            &tpl_arg,
            "autoupgrade=yes",
            "udpfallback=yes",
        ],
        15,
    );
    if rc2 == 0 {
        (true, format!("Win11 DoH 已启用 ({srv} -> {tpl})"))
    } else {
        let reason = if !err2.is_empty() {
            err2
        } else if !out2.is_empty() {
            out2
        } else if !err.is_empty() {
            err
        } else {
            out
        };
        (false, format!("Win11 DoH 配置失败 ({srv})：{reason}"))
    }
}

pub fn remove_win11_doh_template(server_ip: &str) -> (bool, String) {
    let srv = server_ip.trim();
    if !cfg!(target_os = "windows")
        || !crate::win_sys::is_windows_11()
        || (!is_valid_ipv4(srv) && !is_valid_ipv6(srv))
    {
        return (false, String::new());
    }
    let srv_arg = format!("server={srv}");
    let (rc, out, err) = run_cmd("netsh", &["dns", "delete", "encryption", &srv_arg], 10);
    if rc == 0 {
        (true, format!("已移除 {srv} 的 DoH 加密规则"))
    } else {
        let reason = if !err.is_empty() { err } else { out };
        (false, reason)
    }
}

// ==================== 系统网络重置（恢复网络出厂设置） ====================

pub fn reset_system_network() -> (bool, String) {
    if !cfg!(target_os = "windows") {
        return (false, "当前非 Windows 系统，无法执行系统网络重置。".to_string());
    }

    let mut failed_steps: Vec<&str> = Vec::new();

    // 1. 清空代理残留（WinHTTP + 当前用户系统代理注册表）
    let (rc_wh, _, _) = run_cmd("netsh", &["winhttp", "reset", "proxy"], 15);
    if rc_wh != 0 {
        failed_steps.push("WinHTTP 代理重置");
    }
    let (rc_proxy, _, _) = run_cmd(
        "reg",
        &[
            "add",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            "/v",
            "ProxyEnable",
            "/t",
            "REG_DWORD",
            "/d",
            "0",
            "/f",
        ],
        10,
    );
    if rc_proxy != 0 {
        failed_steps.push("系统代理开关重置");
    }
    // ProxyServer / AutoConfigURL 不存在时 reg delete 返回非 0 属正常现象，忽略即可
    let _ = run_cmd(
        "reg",
        &[
            "delete",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            "/v",
            "ProxyServer",
            "/f",
        ],
        10,
    );
    let _ = run_cmd(
        "reg",
        &[
            "delete",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            "/v",
            "AutoConfigURL",
            "/f",
        ],
        10,
    );

    // 2. 修复网络底层（Winsock / IPv4 / IPv6 协议栈）
    let (rc_ws, _, _) = run_cmd("netsh", &["winsock", "reset"], 20);
    if rc_ws != 0 {
        failed_steps.push("Winsock 重置");
    }
    let (rc_ip, _, _) = run_cmd("netsh", &["int", "ip", "reset"], 20);
    if rc_ip != 0 {
        failed_steps.push("IPv4 协议栈重置");
    }
    let (rc_ip6, _, _) = run_cmd("netsh", &["int", "ipv6", "reset"], 20);
    if rc_ip6 != 0 {
        failed_steps.push("IPv6 协议栈重置");
    }

    // 3. 清空 DNS 缓存
    let (flush_ok, _) = flush_dns_cache();
    if !flush_ok {
        failed_steps.push("DNS 缓存清空");
    }

    if failed_steps.is_empty() {
        (
            true,
            "已清空代理残留、修复网络底层协议栈并清空 DNS 缓存，请重启系统使全部更改生效。"
                .to_string(),
        )
    } else if rc_ws != 0 || rc_ip != 0 {
        (
            false,
            format!(
                "系统网络重置失败（{}），请确认已使用管理员身份运行后重试。",
                failed_steps.join("、")
            ),
        )
    } else {
        (
            true,
            format!(
                "网络重置已执行（部分子项提示：{}），请重启系统使更改生效。",
                failed_steps.join("、")
            ),
        )
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv4_and_ipv6_validation() {
        assert!(is_valid_ipv4("1.1.1.1"));
        assert!(dns_ipv4_problem("127.0.0.1").is_none());
        assert!(dns_ipv4_problem("0.0.0.0").is_some());
        assert!(dns_ipv4_problem("224.0.0.1").is_some());

        assert!(is_valid_ipv6("2400:3200::1"));
        assert!(is_valid_ipv6("::1"));
        assert!(!is_valid_ipv6("::"));
        assert!(!is_valid_ipv6("ff02::1"));
        assert!(!is_valid_ipv6("fe80::1"));
    }

    #[test]
    fn doh_template_validation_rejects_bad_chars() {
        assert!(is_valid_doh_template("https://dns.alidns.com/dns-query"));
        assert!(!is_valid_doh_template("http://dns.alidns.com/dns-query"));
        assert!(!is_valid_doh_template("https://dns.example.com/q foo=bar"));
        assert!(!is_valid_doh_template("https://dns.example.com/\"bad\""));
    }

    #[test]
    fn dns_packet_build_and_parse_a_and_aaaa() {
        let q = build_dns_a_query_packet(0x1234, "example.com").expect("build query");
        assert_eq!(&q[0..2], &[0x12, 0x34]);

        // Minimal valid response with 1 question + 1 A answer (93.184.216.34)
        let mut resp = q.clone();
        resp[2] = 0x81; // QR=1, RD=1
        resp[3] = 0x80; // RA=1, RCODE=0
        resp[6] = 0x00;
        resp[7] = 0x01; // ANCOUNT=1
        resp.extend_from_slice(&[
            0xC0, 0x0C, // Name pointer to offset 12
            0x00, 0x01, // TYPE A
            0x00, 0x01, // CLASS IN
            0x00, 0x00, 0x00, 0x3C, // TTL 60
            0x00, 0x04, // RDLENGTH 4
            93, 184, 216, 34,
        ]);
        let ips = parse_dns_a_answers(&resp, 0x1234).expect("parse A");
        assert_eq!(ips, vec!["93.184.216.34".to_string()]);
    }
}
