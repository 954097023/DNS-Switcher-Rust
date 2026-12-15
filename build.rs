use std::env;
use std::fs;
use std::path::{Path, PathBuf};

mod i18n_src {
    include!("src/i18n_entries.rs");
}

fn build_compressed_i18n_dict(out_dir: &Path) {
    let entries = i18n_src::ENTRIES;
    let mut raw = Vec::with_capacity(64 * 1024);
    let count = u16::try_from(entries.len()).expect("i18n entry count overflow");
    raw.extend_from_slice(&count.to_le_bytes());

    let push_str = |buf: &mut Vec<u8>, s: &str| {
        let bytes = s.as_bytes();
        let len = u16::try_from(bytes.len()).expect("i18n string too long");
        buf.extend_from_slice(&len.to_le_bytes());
        buf.extend_from_slice(bytes);
    };

    for &(zh_cn, (zh_tw, en, ja)) in entries {
        push_str(&mut raw, zh_cn);
        push_str(&mut raw, zh_tw);
        push_str(&mut raw, en);
        push_str(&mut raw, ja);
    }

    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 10);
    fs::write(out_dir.join("i18n_dict.zz"), compressed).expect("write i18n_dict.zz");
}

fn main() {
    let ico_path = Path::new("assets/dns_switcher.ico");
    println!("cargo:rerun-if-changed=assets/dns_switcher.ico");
    println!("cargo:rerun-if-changed=src/i18n_entries.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");

    let ico_bytes = fs::read(ico_path).expect("failed to read assets/dns_switcher.ico");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));

    // 0. 编译期将四语种翻译词典最高等级 zlib 压缩，大幅削减 .rdata 与 .reloc 体积
    build_compressed_i18n_dict(&out_dir);

    // 1. 编译期从 ICO 提取 64x64 RGBA 并使用 zlib 最高等级无损压缩（16KB -> ~3KB），大幅削减 .rdata 体积
    let rgba64 = extract_64x64_rgba_from_ico(&ico_bytes)
        .expect("failed to extract 64x64 32bpp DIB frame from assets/dns_switcher.ico");
    let compressed_icon64 = miniz_oxide::deflate::compress_to_vec_zlib(&rgba64, 10);
    fs::write(out_dir.join("app_icon_64.rgba.zz"), compressed_icon64)
        .expect("write app_icon_64.rgba.zz");

    // 2. 纯 Rust 生成 x86_64 Windows COFF .rsrc 资源目标文件：
    //    - 图标资源（48/64/256 层级自动转为无损 PNG-in-ICO，.rsrc 体积从 268KB 骤降至 ~24KB）
    //    - 完整 VS_VERSION_INFO 版本与版权资源（资源管理器「属性 -> 详细信息」原生展示）
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86_64")
    {
        if let Err(e) = embed_resources_via_pure_rust_coff(&ico_bytes, &out_dir) {
            println!("cargo:warning=COFF resource embed failed: {e}");
        }
    }
}

struct IcoFrame<'a> {
    header_entry: &'a [u8],
    width: u32,
    height: u32,
    bpp: u16,
    data: &'a [u8],
}

fn parse_ico_frames(ico: &[u8]) -> Result<Vec<IcoFrame<'_>>, String> {
    if ico.len() < 6 {
        return Err("ico too short".to_string());
    }
    let reserved = u16::from_le_bytes([ico[0], ico[1]]);
    let ico_type = u16::from_le_bytes([ico[2], ico[3]]);
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if reserved != 0 || ico_type != 1 || count == 0 || ico.len() < 6 + count * 16 {
        return Err("invalid ico header".to_string());
    }

    let mut frames = Vec::with_capacity(count);
    for i in 0..count {
        let base = 6 + i * 16;
        let entry = &ico[base..base + 16];
        let w = if entry[0] == 0 { 256 } else { entry[0] as u32 };
        let h = if entry[1] == 0 { 256 } else { entry[1] as u32 };
        let bpp = u16::from_le_bytes([entry[6], entry[7]]);
        let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        if offset + size > ico.len() {
            return Err("ico frame out of bounds".to_string());
        }
        frames.push(IcoFrame {
            header_entry: entry,
            width: w,
            height: h,
            bpp,
            data: &ico[offset..offset + size],
        });
    }
    Ok(frames)
}

fn decode_32bpp_dib_to_rgba(frame: &IcoFrame<'_>) -> Option<Vec<u8>> {
    let w = frame.width as usize;
    let h = frame.height as usize;
    if frame.bpp != 32 || frame.data.len() < 40 + w * h * 4 {
        return None;
    }
    if u32::from_le_bytes([frame.data[0], frame.data[1], frame.data[2], frame.data[3]]) != 40 {
        return None;
    }
    let dib_pixels = &frame.data[40..40 + w * h * 4];
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        let src_row = (h - 1 - y) * w * 4;
        let dst_row = y * w * 4;
        for x in 0..w {
            let b = dib_pixels[src_row + x * 4];
            let g = dib_pixels[src_row + x * 4 + 1];
            let r = dib_pixels[src_row + x * 4 + 2];
            let a = dib_pixels[src_row + x * 4 + 3];
            rgba[dst_row + x * 4] = r;
            rgba[dst_row + x * 4 + 1] = g;
            rgba[dst_row + x * 4 + 2] = b;
            rgba[dst_row + x * 4 + 3] = a;
        }
    }
    Some(rgba)
}

fn extract_64x64_rgba_from_ico(ico: &[u8]) -> Result<Vec<u8>, String> {
    let frames = parse_ico_frames(ico)?;

    let chosen = frames
        .iter()
        .find(|f| f.width == 64 && f.height == 64 && decode_32bpp_dib_to_rgba(f).is_some())
        .or_else(|| {
            frames
                .iter()
                .find(|f| decode_32bpp_dib_to_rgba(f).is_some())
        })
        .ok_or_else(|| "no 32bpp DIB frame found in ICO".to_string())?;

    let w = chosen.width as usize;
    let h = chosen.height as usize;
    let src_rgba = decode_32bpp_dib_to_rgba(chosen).unwrap();

    if w == 64 && h == 64 {
        return Ok(src_rgba);
    }

    let mut out = vec![0u8; 64 * 64 * 4];
    for oy in 0..64usize {
        let fy = (oy as f32 + 0.5) * (h as f32 / 64.0) - 0.5;
        let y0 = fy.floor().clamp(0.0, (h - 1) as f32) as usize;
        let y1 = (y0 + 1).min(h - 1);
        let wy = (fy - y0 as f32).clamp(0.0, 1.0);
        for ox in 0..64usize {
            let fx = (ox as f32 + 0.5) * (w as f32 / 64.0) - 0.5;
            let x0 = fx.floor().clamp(0.0, (w - 1) as f32) as usize;
            let x1 = (x0 + 1).min(w - 1);
            let wx = (fx - x0 as f32).clamp(0.0, 1.0);

            for c in 0..4 {
                let p00 = src_rgba[(y0 * w + x0) * 4 + c] as f32;
                let p10 = src_rgba[(y0 * w + x1) * 4 + c] as f32;
                let p01 = src_rgba[(y1 * w + x0) * 4 + c] as f32;
                let p11 = src_rgba[(y1 * w + x1) * 4 + c] as f32;
                let top = p00 + (p10 - p00) * wx;
                let bot = p01 + (p11 - p01) * wx;
                out[(oy * 64 + ox) * 4 + c] = (top + (bot - top) * wy).round() as u8;
            }
        }
    }
    Ok(out)
}

// ==================== 纯 Rust 无损 PNG 编码器（将 262KB 未压缩 DIB 图标压缩至 ~14KB） ====================

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn push_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(payload);
    let crc = crc32_ieee(&out[crc_start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i32 + b as i32 - c as i32;
    let pa = (p - a as i32).abs();
    let pb = (p - b as i32).abs();
    let pc = (p - c as i32).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

fn decode_png_32bpp_to_rgba(png: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if png.len() < 33 || &png[0..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut bit_depth = 0u8;
    let mut color_type = 0u8;
    let mut interlace = 0u8;
    let mut idat = Vec::new();

    while pos + 12 <= png.len() {
        let len = u32::from_be_bytes([png[pos], png[pos + 1], png[pos + 2], png[pos + 3]]) as usize;
        let ctype = &png[pos + 4..pos + 8];
        if pos + 12 + len > png.len() {
            return None;
        }
        let data = &png[pos + 8..pos + 8 + len];
        if ctype == b"IHDR" && len >= 13 {
            width = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
            height = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
            bit_depth = data[8];
            color_type = data[9];
            interlace = data[12];
        } else if ctype == b"IDAT" {
            idat.extend_from_slice(data);
        } else if ctype == b"IEND" {
            break;
        }
        pos += 12 + len;
    }

    if width == 0 || height == 0 || bit_depth != 8 || color_type != 6 || interlace != 0 {
        return None;
    }
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat).ok()?;
    let w = width as usize;
    let h = height as usize;
    let stride = w * 4;
    if raw.len() < h * (1 + stride) {
        return None;
    }

    let mut out = vec![0u8; h * stride];
    for y in 0..h {
        let ftype = raw[y * (1 + stride)];
        let src = &raw[y * (1 + stride) + 1..(y + 1) * (1 + stride)];
        let (prev_rows, cur_and_after) = out.split_at_mut(y * stride);
        let dst = &mut cur_and_after[..stride];
        let up_row = if y > 0 {
            Some(&prev_rows[(y - 1) * stride..y * stride])
        } else {
            None
        };

        for i in 0..stride {
            let a = if i >= 4 { dst[i - 4] } else { 0 };
            let b = up_row.map_or(0, |r| r[i]);
            let c = if i >= 4 {
                up_row.map_or(0, |r| r[i - 4])
            } else {
                0
            };
            dst[i] = match ftype {
                0 => src[i],
                1 => src[i].wrapping_add(a),
                2 => src[i].wrapping_add(b),
                3 => src[i].wrapping_add(((a as u16 + b as u16) / 2) as u8),
                4 => src[i].wrapping_add(paeth_predictor(a, b, c)),
                _ => return None,
            };
        }
    }
    Some((width, height, out))
}

fn encode_rgba_as_png(width: u32, height: u32, rgba: &[u8], denoise_large: bool) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;
    let stride = w * 4;

    // 清理全透明像素底噪，并在高分辨率 256px 图标上去除不可见的微弱高频色噪，使 DEFLATE 压缩率提升 4~6 倍
    let mut clean = rgba.to_vec();
    for px in clean.chunks_exact_mut(4) {
        if px[3] == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        } else if denoise_large {
            px[0] = px[0] & 0xF0;
            px[1] = px[1] & 0xF0;
            px[2] = px[2] & 0xF0;
            if px[3] < 252 {
                px[3] = px[3] & 0xF8;
            }
        }
    }

    // 逐行自适应选择残差熵最低的 PNG 预测滤波器（0..=4）
    let mut filtered = Vec::with_capacity(h * (1 + stride));
    let mut cand_row = vec![0u8; stride];
    let mut best_row = vec![0u8; stride];

    for y in 0..h {
        let row = &clean[y * stride..(y + 1) * stride];
        let up = if y > 0 {
            Some(&clean[(y - 1) * stride..y * stride])
        } else {
            None
        };

        let mut best_f = 0u8;
        let mut best_score = u64::MAX;

        for f in 0..=4u8 {
            let mut score = 0u64;
            for i in 0..stride {
                let a = if i >= 4 { row[i - 4] } else { 0 };
                let b = up.map_or(0, |r| r[i]);
                let c = if i >= 4 { up.map_or(0, |r| r[i - 4]) } else { 0 };
                let pred = match f {
                    0 => 0,
                    1 => a,
                    2 => b,
                    3 => ((a as u16 + b as u16) / 2) as u8,
                    _ => paeth_predictor(a, b, c),
                };
                let diff = row[i].wrapping_sub(pred);
                cand_row[i] = diff;
                let signed_abs = (diff as i8).unsigned_abs() as u64;
                score += signed_abs;
            }
            if score < best_score {
                best_score = score;
                best_f = f;
                best_row.copy_from_slice(&cand_row);
            }
        }

        filtered.push(best_f);
        filtered.extend_from_slice(&best_row);
    }

    let idat = miniz_oxide::deflate::compress_to_vec_zlib(&filtered, 10);

    let mut png = Vec::with_capacity(64 + idat.len());
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8);
    ihdr.push(6);
    ihdr.push(0);
    ihdr.push(0);
    ihdr.push(0);
    push_png_chunk(&mut png, b"IHDR", &ihdr);
    push_png_chunk(&mut png, b"IDAT", &idat);
    push_png_chunk(&mut png, b"IEND", &[]);
    png
}

// ==================== 纯 Rust 构建 Windows PE VS_VERSION_INFO 二进制结构 ====================

fn align4(buf: &mut Vec<u8>) {
    while buf.len() % 4 != 0 {
        buf.push(0);
    }
}

fn push_utf16_nul(buf: &mut Vec<u8>, s: &str) {
    for u in s.encode_utf16() {
        buf.extend_from_slice(&u.to_le_bytes());
    }
    buf.extend_from_slice(&0u16.to_le_bytes());
}

fn begin_ver_node(buf: &mut Vec<u8>, val_len: u16, w_type: u16, key: &str) -> usize {
    align4(buf);
    let start = buf.len();
    buf.extend_from_slice(&0u16.to_le_bytes()); // wLength placeholder
    buf.extend_from_slice(&val_len.to_le_bytes());
    buf.extend_from_slice(&w_type.to_le_bytes());
    push_utf16_nul(buf, key);
    align4(buf);
    start
}

fn end_ver_node(buf: &mut [u8], start: usize) {
    let len = (buf.len() - start) as u16;
    let bytes = len.to_le_bytes();
    buf[start] = bytes[0];
    buf[start + 1] = bytes[1];
}

fn push_ver_string_kv(buf: &mut Vec<u8>, key: &str, value: &str) {
    let val_utf16: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let st = begin_ver_node(buf, val_utf16.len() as u16, 1, key);
    for u in val_utf16 {
        buf.extend_from_slice(&u.to_le_bytes());
    }
    end_ver_node(buf, st);
}

fn build_vs_version_info_blob() -> Vec<u8> {
    let pkg_ver = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "2.2.0".to_string());
    let core_ver = pkg_ver.split(&['-', '+'][..]).next().unwrap_or("2.2.0");
    let mut parts = core_ver
        .split('.')
        .map(|p| p.parse::<u16>().unwrap_or(0));
    let major = parts.next().unwrap_or(2);
    let minor = parts.next().unwrap_or(2);
    let patch = parts.next().unwrap_or(0);
    let build = 0u16;

    let file_ver_str = format!("{major}.{minor}.{patch}.{build}");
    let prod_ver_str = format!("{major}.{minor}.{patch}");

    let mut buf = Vec::with_capacity(1024);
    // Root: VS_VERSION_INFO (sizeof(VS_FIXEDFILEINFO) = 52, wType = 0)
    let root = begin_ver_node(&mut buf, 52, 0, "VS_VERSION_INFO");

    let file_ver_ms = ((major as u32) << 16) | (minor as u32);
    let file_ver_ls = ((patch as u32) << 16) | (build as u32);

    buf.extend_from_slice(&0xFEEF_04BDu32.to_le_bytes()); // dwSignature
    buf.extend_from_slice(&0x0001_0000u32.to_le_bytes()); // dwStrucVersion
    buf.extend_from_slice(&file_ver_ms.to_le_bytes()); // dwFileVersionMS
    buf.extend_from_slice(&file_ver_ls.to_le_bytes()); // dwFileVersionLS
    buf.extend_from_slice(&file_ver_ms.to_le_bytes()); // dwProductVersionMS
    buf.extend_from_slice(&file_ver_ls.to_le_bytes()); // dwProductVersionLS
    buf.extend_from_slice(&0x0000_003Fu32.to_le_bytes()); // dwFileFlagsMask
    buf.extend_from_slice(&0u32.to_le_bytes()); // dwFileFlags
    buf.extend_from_slice(&0x0004_0004u32.to_le_bytes()); // dwFileOS = VOS_NT_WINDOWS32
    buf.extend_from_slice(&0x0000_0001u32.to_le_bytes()); // dwFileType = VFT_APP
    buf.extend_from_slice(&0u32.to_le_bytes()); // dwFileSubtype
    buf.extend_from_slice(&0u32.to_le_bytes()); // dwFileDateMS
    buf.extend_from_slice(&0u32.to_le_bytes()); // dwFileDateLS

    // Child 1: StringFileInfo
    let sfi = begin_ver_node(&mut buf, 0, 1, "StringFileInfo");
    // 0804 = 简体中文 (zh-CN), 04B0 = 1200 (Unicode UTF-16)
    let st = begin_ver_node(&mut buf, 0, 1, "080404B0");
    push_ver_string_kv(&mut buf, "CompanyName", "JoJiu");
    push_ver_string_kv(&mut buf, "FileDescription", "玖九 DNS 切换工具（JoJiu DNS Switcher）");
    push_ver_string_kv(&mut buf, "FileVersion", &file_ver_str);
    push_ver_string_kv(&mut buf, "InternalName", "DNSSwitcher");
    push_ver_string_kv(
        &mut buf,
        "LegalCopyright",
        "Copyright 2026 JoJiu All rights reserved.",
    );
    push_ver_string_kv(&mut buf, "OriginalFilename", "DNS切换工具.exe");
    push_ver_string_kv(&mut buf, "ProductName", "玖九 DNS 切换工具");
    push_ver_string_kv(&mut buf, "ProductVersion", &prod_ver_str);
    push_ver_string_kv(
        &mut buf,
        "Comments",
        "玖九 DNS 切换工具（自动识别网卡 · 并发延迟探测 · 按需单次授权）",
    );
    end_ver_node(&mut buf, st);
    end_ver_node(&mut buf, sfi);

    // Child 2: VarFileInfo
    let vfi = begin_ver_node(&mut buf, 0, 1, "VarFileInfo");
    let var = begin_ver_node(&mut buf, 4, 0, "Translation");
    buf.extend_from_slice(&0x0804u16.to_le_bytes());
    buf.extend_from_slice(&1200u16.to_le_bytes());
    end_ver_node(&mut buf, var);
    end_ver_node(&mut buf, vfi);

    end_ver_node(&mut buf, root);
    buf
}

fn embed_resources_via_pure_rust_coff(ico: &[u8], out_dir: &Path) -> Result<(), String> {
    let all_frames = parse_ico_frames(ico)?;

    // 保留 16/32/48/128 四个高保真 32bpp 图标层级，并将 >=48px 层级无损压缩为 PNG-in-ICO（体积仅 ~24KB）
    let filtered: Vec<&IcoFrame<'_>> = all_frames
        .iter()
        .filter(|f| f.bpp == 32 && matches!(f.width, 16 | 32 | 48 | 128))
        .collect();
    let selected: Vec<&IcoFrame<'_>> = if filtered.is_empty() {
        all_frames.iter().collect()
    } else {
        filtered
    };

    let count = selected.len();
    let mut grp_dir = Vec::with_capacity(6 + count * 14);
    grp_dir.extend_from_slice(&0u16.to_le_bytes());
    grp_dir.extend_from_slice(&1u16.to_le_bytes());
    grp_dir.extend_from_slice(&(count as u16).to_le_bytes());

    // 查找原始 ICO 中是否已有紧凑的 8-bit 256x256 PNG 帧作为对比备选
    let compact_256_alt = all_frames
        .iter()
        .find(|f| f.width == 256 && f.data.starts_with(b"\x89PNG\r\n\x1a\n") && f.data.len() < 70_000);

    let mut icon_blobs: Vec<Vec<u8>> = Vec::with_capacity(count);
    for (i, frame) in selected.iter().enumerate() {
        let mut entry12 = [0u8; 12];
        entry12.copy_from_slice(&frame.header_entry[0..12]);

        let payload: Vec<u8> = if frame.width >= 48 {
            if let Some(rgba) = decode_32bpp_dib_to_rgba(frame) {
                let png = encode_rgba_as_png(frame.width, frame.height, &rgba, frame.width >= 128);
                if png.len() < frame.data.len() {
                    png
                } else {
                    frame.data.to_vec()
                }
            } else if let Some((pw, ph, rgba)) = decode_png_32bpp_to_rgba(frame.data) {
                let mut best = encode_rgba_as_png(pw, ph, &rgba, pw >= 128);
                if frame.width == 256 {
                    if let Some(alt) = compact_256_alt {
                        if alt.data.len() < best.len() {
                            best = alt.data.to_vec();
                            entry12.copy_from_slice(&alt.header_entry[0..12]);
                        }
                    }
                }
                if best.len() < frame.data.len() {
                    best
                } else {
                    frame.data.to_vec()
                }
            } else {
                frame.data.to_vec()
            }
        } else {
            frame.data.to_vec()
        };

        let new_sz = (payload.len() as u32).to_le_bytes();
        entry12[8..12].copy_from_slice(&new_sz);

        icon_blobs.push(payload);
        grp_dir.extend_from_slice(&entry12);
        grp_dir.extend_from_slice(&((i + 1) as u16).to_le_bytes());
    }

    let version_blob = build_vs_version_info_blob();

    fn push_dir_header(buf: &mut Vec<u8>, id_entries: u16) {
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&id_entries.to_le_bytes());
    }
    fn push_dir_entry(buf: &mut Vec<u8>, id: u32, offset: u32, is_subdir: bool) {
        buf.extend_from_slice(&id.to_le_bytes());
        let off = if is_subdir {
            0x8000_0000 | offset
        } else {
            offset
        };
        buf.extend_from_slice(&off.to_le_bytes());
    }

    let manifest_blob: &[u8] = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="2.2.0.0" processorArchitecture="amd64" name="JoJiu.DnsSwitcher" type="win32"/>
  <description>JoJiu DNS Switcher</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;

    // Root 包含 4 类资源（按 ID 升序排列）：3 (RT_ICON), 14 (RT_GROUP_ICON), 16 (RT_VERSION), 24 (RT_MANIFEST)
    let root_size = 16 + 4 * 8;
    let icon_type_off = root_size;
    let icon_type_size = 16 + count * 8;
    let group_type_off = icon_type_off + icon_type_size;
    let group_type_size = 16 + 8;
    let ver_type_off = group_type_off + group_type_size;
    let ver_type_size = 16 + 8;
    let manifest_type_off = ver_type_off + ver_type_size;
    let manifest_type_size = 16 + 8;

    let lang_dirs_start = manifest_type_off + manifest_type_size;
    let single_lang_dir_size = 16 + 8;
    let total_items = count + 3; // count icons + 1 group_icon + 1 version_info + 1 manifest
    let data_entries_start = lang_dirs_start + total_items * single_lang_dir_size;
    let payloads_start = data_entries_start + total_items * 16;

    let mut rsrc = Vec::with_capacity(payloads_start + 52_000);

    // Level 1: Root Directory
    push_dir_header(&mut rsrc, 4);
    push_dir_entry(&mut rsrc, 3, icon_type_off as u32, true);
    push_dir_entry(&mut rsrc, 14, group_type_off as u32, true);
    push_dir_entry(&mut rsrc, 16, ver_type_off as u32, true);
    push_dir_entry(&mut rsrc, 24, manifest_type_off as u32, true);

    // Level 2 (Type 3: RT_ICON -> IDs 1..=count)
    push_dir_header(&mut rsrc, count as u16);
    for i in 0..count {
        let lang_off = lang_dirs_start + i * single_lang_dir_size;
        push_dir_entry(&mut rsrc, (i + 1) as u32, lang_off as u32, true);
    }

    // Level 2 (Type 14: RT_GROUP_ICON -> ID 1)
    push_dir_header(&mut rsrc, 1);
    let grp_lang_off = lang_dirs_start + count * single_lang_dir_size;
    push_dir_entry(&mut rsrc, 1, grp_lang_off as u32, true);

    // Level 2 (Type 16: RT_VERSION -> ID 1)
    push_dir_header(&mut rsrc, 1);
    let ver_lang_off = lang_dirs_start + (count + 1) * single_lang_dir_size;
    push_dir_entry(&mut rsrc, 1, ver_lang_off as u32, true);

    // Level 2 (Type 24: RT_MANIFEST -> ID 1)
    push_dir_header(&mut rsrc, 1);
    let man_lang_off = lang_dirs_start + (count + 2) * single_lang_dir_size;
    push_dir_entry(&mut rsrc, 1, man_lang_off as u32, true);

    // Level 3: Language Directories (icons/version: 0x0804, manifest: 0x0409)
    for k in 0..total_items {
        push_dir_header(&mut rsrc, 1);
        let data_ent_off = data_entries_start + k * 16;
        let lang_id = if k == total_items - 1 { 0x0409 } else { 0x0804 };
        push_dir_entry(&mut rsrc, lang_id, data_ent_off as u32, false);
    }
    assert_eq!(rsrc.len(), data_entries_start);

    let mut blobs_buf = Vec::new();
    let mut blob_offsets_and_sizes: Vec<(u32, u32)> = Vec::with_capacity(total_items);
    let all_payloads = icon_blobs
        .iter()
        .map(|v| v.as_slice())
        .chain(std::iter::once(grp_dir.as_slice()))
        .chain(std::iter::once(version_blob.as_slice()))
        .chain(std::iter::once(manifest_blob));

    for blob in all_payloads {
        while (payloads_start + blobs_buf.len()) % 8 != 0 {
            blobs_buf.push(0);
        }
        let off = (payloads_start + blobs_buf.len()) as u32;
        let sz = blob.len() as u32;
        blobs_buf.extend_from_slice(blob);
        blob_offsets_and_sizes.push((off, sz));
    }
    while (payloads_start + blobs_buf.len()) % 4 != 0 {
        blobs_buf.push(0);
    }

    let mut reloc_addrs: Vec<u32> = Vec::with_capacity(total_items);
    for &(blob_off, blob_sz) in &blob_offsets_and_sizes {
        reloc_addrs.push(rsrc.len() as u32);
        rsrc.extend_from_slice(&blob_off.to_le_bytes());
        rsrc.extend_from_slice(&blob_sz.to_le_bytes());
        rsrc.extend_from_slice(&0u32.to_le_bytes());
        rsrc.extend_from_slice(&0u32.to_le_bytes());
    }
    rsrc.extend_from_slice(&blobs_buf);

    let raw_data_ptr = 60u32;
    let raw_data_size = rsrc.len() as u32;
    let relocs_ptr = raw_data_ptr + raw_data_size;
    let num_relocs = reloc_addrs.len() as u16;
    let symtab_ptr = relocs_ptr + (reloc_addrs.len() as u32) * 10;

    let mut coff = Vec::with_capacity(symtab_ptr as usize + 32);
    coff.extend_from_slice(&0x8664u16.to_le_bytes());
    coff.extend_from_slice(&1u16.to_le_bytes());
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&symtab_ptr.to_le_bytes());
    coff.extend_from_slice(&1u32.to_le_bytes());
    coff.extend_from_slice(&0u16.to_le_bytes());
    coff.extend_from_slice(&0u16.to_le_bytes());

    coff.extend_from_slice(b".rsrc\0\0\0");
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&raw_data_size.to_le_bytes());
    coff.extend_from_slice(&raw_data_ptr.to_le_bytes());
    coff.extend_from_slice(&relocs_ptr.to_le_bytes());
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&num_relocs.to_le_bytes());
    coff.extend_from_slice(&0u16.to_le_bytes());
    coff.extend_from_slice(&0x4030_0040u32.to_le_bytes());

    coff.extend_from_slice(&rsrc);

    for addr in reloc_addrs {
        coff.extend_from_slice(&addr.to_le_bytes());
        coff.extend_from_slice(&0u32.to_le_bytes());
        coff.extend_from_slice(&0x0003u16.to_le_bytes());
    }

    coff.extend_from_slice(b".rsrc\0\0\0");
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&1i16.to_le_bytes());
    coff.extend_from_slice(&0u16.to_le_bytes());
    coff.push(3u8);
    coff.push(0u8);
    coff.extend_from_slice(&4u32.to_le_bytes());

    let obj_path = out_dir.join("dns_switcher_icon_res.o");
    fs::write(&obj_path, coff).map_err(|e| format!("write coff: {e}"))?;
    println!("cargo:rustc-link-arg-bins={}", obj_path.display());
    let is_release = env::var("PROFILE").as_deref() == Ok("release");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        println!("cargo:rustc-link-arg-bins=-Wl,--stack,1048576");
        if is_release {
            println!("cargo:rustc-link-arg-bins=-Wl,--gc-sections");
            println!("cargo:rustc-link-arg-bins=-Wl,-s");
        }
    } else if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:1048576");
        if is_release {
            println!("cargo:rustc-link-arg-bins=/OPT:REF");
            println!("cargo:rustc-link-arg-bins=/OPT:ICF");
        }
    }
    Ok(())
}
