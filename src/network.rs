use std::io::Read;
use std::net::{Ipv4Addr, UdpSocket};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::models::NetworkInfo;
use crate::win_sys::decode_ansi_or_gbk;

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
    if ip.is_unspecified() {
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
    decode_ansi_or_gbk(raw).trim().to_string()
}

pub fn run_cmd(program: &str, args: &[&str], timeout_secs: u64) -> (i32, String, String) {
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
                    if let Some(h) = out_handle {
                        let _ = h.join();
                    }
                    if let Some(h) = err_handle {
                        let _ = h.join();
                    }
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
    use std::net::Ipv4Addr;
    use std::ptr::{null, null_mut};
    use std::time::Instant;

    const AF_INET: u32 = 2;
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
    const INVALID_HANDLE_VALUE: isize = -1;

    #[repr(C)]
    struct SockAddrIn {
        sin_family: u16,
        sin_port: u16,
        sin_addr: [u8; 4],
        sin_zero: [u8; 8],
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
        fn IcmpCreateFile() -> isize;
        fn IcmpCloseHandle(icmp_handle: isize) -> i32;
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

    unsafe fn collect_ipv4_chain(mut node: *const IpAdapterAddrNode) -> Vec<String> {
        let mut out = Vec::new();
        let mut guard = 0usize;
        while !node.is_null() && guard < 32 {
            guard += 1;
            let sa = (*node).address.lp_sockaddr;
            if !sa.is_null() && (*node).address.i_sockaddr_length >= 16 && (*sa).sin_family == 2 {
                let oct = (*sa).sin_addr;
                let ip = Ipv4Addr::new(oct[0], oct[1], oct[2], oct[3]);
                if !ip.is_unspecified() && !ip.is_loopback() {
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

    fn query_registry_is_dhcp_dns(guid_str: &str) -> Option<bool> {
        if guid_str.is_empty() {
            return None;
        }
        let subkey = format!(
            "SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters\\Interfaces\\{guid_str}"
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

            if rc != 0 {
                // NameServer 键不存在表示使用 DHCP 自动获取
                return Some(true);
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
        pub alias: String,
        pub desc: String,
        pub if_type: u32,
        pub ipv4: String,
        pub is_dhcp_dns: bool,
        pub dns_servers: Vec<String>,
    }

    pub fn query_active_adapter_native() -> Option<RawAdapterSnapshot> {
        unsafe {
            let mut best_if_idx: u32 = 0;
            let probe_dest = u32::from_ne_bytes([8, 8, 8, 8]);
            let has_best = GetBestInterface(probe_dest, &mut best_if_idx) == NO_ERROR;

            let flags = GAA_FLAG_INCLUDE_PREFIX | GAA_FLAG_INCLUDE_GATEWAYS;
            let mut buf_len: u32 = 32 * 1024;
            let mut raw_buf: Vec<u64> = vec![0u64; (buf_len as usize + 7) / 8];

            let mut ret = GetAdaptersAddresses(
                AF_INET,
                flags,
                null_mut(),
                raw_buf.as_mut_ptr().cast(),
                &mut buf_len,
            );
            if ret == ERROR_BUFFER_OVERFLOW {
                raw_buf.resize((buf_len as usize + 7) / 8, 0);
                ret = GetAdaptersAddresses(
                    AF_INET,
                    flags,
                    null_mut(),
                    raw_buf.as_mut_ptr().cast(),
                    &mut buf_len,
                );
            }
            if ret != NO_ERROR {
                return None;
            }

            struct Candidate {
                score: i32,
                metric: u32,
                snap: RawAdapterSnapshot,
            }

            let mut candidates: Vec<Candidate> = Vec::new();
            let mut cur: *const IpAdapterAddressesLh = raw_buf.as_ptr().cast();
            let mut guard = 0usize;

            while !cur.is_null() && guard < 128 {
                guard += 1;
                let item = &*cur;
                if item.oper_status == IF_OPER_STATUS_UP
                    && item.if_type != IF_TYPE_SOFTWARE_LOOPBACK
                {
                    let alias = pwstr_to_string(item.friendly_name);
                    let desc = pwstr_to_string(item.description);
                    let guid = pcstr_to_string(item.adapter_name);
                    let unicast = collect_ipv4_chain(item.first_unicast_address);
                    let gateways = collect_ipv4_chain(item.first_gateway_address);
                    let dns_servers = collect_ipv4_chain(item.first_dns_server_address);

                    let is_phys_type = matches!(
                        item.if_type,
                        IF_TYPE_ETHERNET_CSMACD | IF_TYPE_IEEE80211
                    );
                    let is_virt = is_virtual_adapter(&alias, &desc);

                    // 仅选择有 IPv4 地址或活跃网关的适配器
                    if !unicast.is_empty() || !gateways.is_empty() {
                        let mut score = 0i32;
                        if has_best && item.if_index == best_if_idx {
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

                        candidates.push(Candidate {
                            score,
                            metric: item.ipv4_metric,
                            snap: RawAdapterSnapshot {
                                if_index: item.if_index,
                                alias,
                                desc,
                                if_type: item.if_type,
                                ipv4: unicast
                                    .into_iter()
                                    .next()
                                    .unwrap_or_else(|| "-".to_string()),
                                is_dhcp_dns,
                                dns_servers,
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
            candidates.into_iter().next().map(|c| c.snap)
        }
    }

    /// 原生 Win32 `IcmpSendEcho` 零子进程延迟探测（无需管理员权限，耗时与内存仅为外部 `ping.exe` 的 1/20）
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
        if_index: None,
        interface_alias: alias.to_string(),
        media_type: media.to_string(),
        adapter_display: alias.to_string(),
        dns_mode: "未知".to_string(),
        primary_dns: "-".to_string(),
        secondary_dns: "-".to_string(),
        effective_dns: Vec::new(),
        ipv4: "-".to_string(),
        note: None,
        error: None,
    }
}

pub fn get_active_network_info() -> NetworkInfo {
    #[cfg(target_os = "windows")]
    if let Some(snap) = win_net::query_active_adapter_native() {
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

        return NetworkInfo {
            connected: true,
            degraded: false,
            if_index: Some(snap.if_index),
            interface_alias: alias,
            media_type: media_label,
            adapter_display,
            dns_mode,
            primary_dns: primary,
            secondary_dns: secondary,
            effective_dns: snap.dns_servers,
            ipv4: snap.ipv4,
            note: None,
            error: None,
        };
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
                        if_index: None,
                        interface_alias: "默认网络接口".to_string(),
                        media_type: "以太网 / WLAN".to_string(),
                        adapter_display: "以太网 / WLAN".to_string(),
                        dns_mode: "自动 (DHCP)".to_string(),
                        primary_dns: "自动".to_string(),
                        secondary_dns: "自动".to_string(),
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

pub fn resolve_target_adapter() -> Result<NetworkInfo, String> {
    let info = get_active_network_info();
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

pub fn flush_dns_cache() -> (bool, String) {
    let (rc, out, err) = run_cmd("ipconfig", &["/flushdns"], 10);
    let raw_source = if !out.is_empty() { &out } else { &err };
    let raw_detail = raw_source.split_whitespace().collect::<Vec<_>>().join(" ");
    if rc == 0 {
        return (true, "已成功刷新本机 DNS 解析缓存。".to_string());
    }

    if raw_detail.contains("提升")
        || raw_detail.to_lowercase().contains("elevation")
        || raw_detail.contains("拒绝")
    {
        return (
            false,
            format!(
                "刷新本机 DNS 缓存受系统安全策略限制（{raw_detail}），请先点击右上角「提升为管理员身份(一次)」后再试。"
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
    let has_valid_sec = !secondary.is_empty() && is_valid_ipv4(secondary);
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
        if rc2 != 0 {
            let detail = if !err2.is_empty() { err2 } else { out2 };
            sec_note = format!("；但添加备 DNS ({secondary}) 失败：{detail}");
        }
    }

    let (flush_ok, flush_msg) = flush_dns_cache();
    let sec_label = if has_valid_sec { secondary } else { "（空）" };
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
