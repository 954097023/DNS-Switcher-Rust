//! 玖九 DNS 切换工具 —— 零堆分配超轻量四语种翻译引擎（简体中文 / 繁體中文 / English / 日本語）

use crate::win_sys::detect_system_locale;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    ZhCn,
    ZhTw,
    En,
    Ja,
}

impl Default for Lang {
    fn default() -> Self {
        Self::ZhCn
    }
}

pub const LANGUAGES: &[(Lang, &str)] = &[
    (Lang::ZhCn, "简体中文"),
    (Lang::ZhTw, "繁體中文"),
    (Lang::En, "English"),
    (Lang::Ja, "日本語"),
];

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::ZhCn => "zh-CN",
            Lang::ZhTw => "zh-TW",
            Lang::En => "en",
            Lang::Ja => "ja",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Lang::ZhCn => "简体中文",
            Lang::ZhTw => "繁體中文",
            Lang::En => "English",
            Lang::Ja => "日本語",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code.trim() {
            "zh-CN" => Lang::ZhCn,
            "zh-TW" => Lang::ZhTw,
            "en" => Lang::En,
            "ja" => Lang::Ja,
            _ => Lang::ZhCn,
        }
    }

    pub fn detect_system() -> Self {
        let name = detect_system_locale().to_lowercase();
        if name.starts_with("ja") {
            Lang::Ja
        } else if name.starts_with("en") {
            Lang::En
        } else if name.contains("tw")
            || name.contains("hk")
            || name.contains("mo")
            || name.contains("traditional")
            || name.contains("hant")
        {
            Lang::ZhTw
        } else {
            Lang::ZhCn
        }
    }
}

type TrRow = (&'static str, &'static str, &'static str);

static ENTRIES: &[(&str, TrRow)] = &[
    // —— 标题 / 顶部栏 / 5 大主题 ——
    // 大标题专用旧品牌键（仅界面大标题使用，其余位置仍用新品牌键）
    ("DNS 切换工具", ("DNS 切換工具", "DNS Switcher", "DNS 切替ツール")),
    ("玖九 DNS 切换工具", ("玖九 DNS 切換工具", "JoJiu DNS Switcher", "JoJiu DNS 切替ツール")),
    (
        "自动识别网卡 · 并发延迟探测 · 按需单次授权",
        (
            "自動識別網卡 · 併發延遲探測 · 按需單次授權",
            "Auto-detect adapter · Concurrent latency probe · One-time elevation",
            "アダプター自動検出 · 並列遅延測定 · 必要時のみ昇格",
        ),
    ),
    ("提升为管理员", ("提升為管理員", "Run as Admin", "管理者に昇格")),
    (
        "标准用户模式（按需提权）",
        (
            "標準使用者模式（按需提權）",
            "Standard user mode",
            "標準ユーザーモード",
        ),
    ),
    (
        "管理员模式（已授权）",
        (
            "管理員模式（已授權）",
            "Administrator mode",
            "管理者モード（承認済み）",
        ),
    ),
    ("深色主题", ("深色主題", "Dark", "ダーク")),
    ("浅色主题", ("淺色主題", "Light", "ライト")),
    ("液态玻璃", ("液態玻璃", "Liquid Glass", "リキッドグラス")),
    ("简约线条黑", ("簡約線條黑", "Minimal Line Black", "ミニマルライン黒")),
    ("简约线条白", ("簡約線條白", "Minimal Line White", "ミニマルライン白")),
    ("浅色", ("淺色", "Light", "ライト")),
    ("深色", ("深色", "Dark", "ダーク")),
    ("白底模式", ("白底模式", "Light mode", "ライトモード")),
    ("黑夜模式", ("黑夜模式", "Dark mode", "ダークモード")),
    // —— 网络状态卡片 ——
    ("当前网络状态", ("目前網路狀態", "Current Network Status", "現在のネットワーク状態")),
    ("刷新", ("重新整理", "Refresh", "更新")),
    ("连接状态", ("連線狀態", "Connection", "接続状態")),
    ("网络适配器", ("網路卡", "Adapter", "アダプター")),
    ("DNS 模式", ("DNS 模式", "DNS Mode", "DNS モード")),
    ("主 DNS", ("主 DNS", "Primary DNS", "プライマリ DNS")),
    ("备 DNS", ("備 DNS", "Secondary DNS", "セカンダリ DNS")),
    ("检测中...", ("偵測中...", "Detecting...", "検出中...")),
    ("已连接", ("已連線", "Connected", "接続済み")),
    ("未连接", ("未連線", "Disconnected", "未接続")),
    ("检测异常", ("偵測異常", "Detection error", "検出エラー")),
    ("未知", ("未知", "Unknown", "不明")),
    ("无", ("無", "None", "なし")),
    ("自动 (DHCP)", ("自動 (DHCP)", "Automatic (DHCP)", "自動 (DHCP)")),
    ("自动", ("自動", "Auto", "自動")),
    ("自动分配", ("自動分配", "Auto-assigned", "自動割り当て")),
    ("手动指定", ("手動指定", "Manual", "手動指定")),
    ("未设置", ("未設定", "Not set", "未設定")),
    ("（空）", ("（空）", "(empty)", "（空）")),
    ("以太网", ("乙太網路", "Ethernet", "イーサネット")),
    ("WLAN 无线", ("WLAN 無線", "WLAN (Wi-Fi)", "WLAN（無線）")),
    ("无活跃连接", ("無使用中連線", "No active connection", "アクティブな接続なし")),
    ("解析异常", ("解析異常", "Parse error", "解析エラー")),
    ("默认网络接口", ("預設網路介面", "Default interface", "既定のインターフェース")),
    ("未知接口", ("未知介面", "Unknown interface", "不明なインターフェース")),
    ("以太网 / WLAN", ("乙太網路 / WLAN", "Ethernet / WLAN", "イーサネット / WLAN")),
    // —— DNS 列表 ——
    ("DNS 服务列表", ("DNS 服務清單", "DNS Server List", "DNS サーバー一覧")),
    (
        "DNS 服务列表（预设 {p} + 导入 {n}）",
        (
            "DNS 服務清單（預設 {p} + 匯入 {n}）",
            "DNS Server List (Presets {p} + Imported {n})",
            "DNS サーバー一覧（プリセット {p} + インポート {n}）",
        ),
    ),
    ("导入 Excel", ("匯入 Excel", "Import Excel", "Excel をインポート")),
    ("删除选中", ("刪除選取", "Delete Selected", "選択を削除")),
    ("删除选中 ({n})", ("刪除選取 ({n})", "Delete Selected ({n})", "選択を削除 ({n})")),
    ("清空导入", ("清空匯入", "Clear Imported", "インポートを消去")),
    ("谷歌 DNS", ("Google DNS", "Google DNS", "Google DNS")),
    ("阿里 DNS", ("阿里 DNS", "Alibaba DNS", "Alibaba DNS")),
    ("腾讯 DNS", ("騰訊 DNS", "Tencent DNS", "Tencent DNS")),
    ("百度 DNS", ("百度 DNS", "Baidu DNS", "Baidu DNS")),
    ("自定义 DNS", ("自訂 DNS", "Custom DNS", "カスタム DNS")),
    (
        "多个地址用逗号分隔",
        (
            "多個位址以逗號分隔",
            "Separate multiple addresses with commas",
            "複数のアドレスはカンマで区切り",
        ),
    ),
    ("主", ("主", "Pri", "主")),
    ("备", ("備", "Sec", "副")),
    ("主 {ip}", ("主 {ip}", "Pri {ip}", "主 {ip}")),
    ("备 {ip}", ("備 {ip}", "Sec {ip}", "副 {ip}")),
    ("主:{a} / 备:{b}", ("主:{a} / 備:{b}", "Pri:{a} / Sec:{b}", "主:{a} / 副:{b}")),
    ("空", ("空", "empty", "空")),
    ("异常", ("異常", "error", "異常")),
    ("超时", ("逾時", "timeout", "タイムアウト")),
    ("格式无效", ("格式無效", "Invalid", "無効な形式")),
    ("测速中...", ("測速中...", "Testing...", "測定中...")),
    // —— 主操作 ——
    ("一键切换到所选", ("一鍵切換到所選", "Switch to Selected", "選択に切り替え")),
    ("恢复自动获取 DNS", ("恢復自動取得 DNS", "Restore Auto DNS", "DNS を自動取得に戻す")),
    ("Ping 测速", ("Ping 測速", "Ping Test", "Ping 測定")),
    ("刷新 DNS 缓存", ("重新整理 DNS 快取", "Flush DNS Cache", "DNS キャッシュを更新")),
    ("执行结果", ("執行結果", "Results", "実行結果")),
    ("清空记录", ("清除記錄", "Clear Log", "ログを消去")),
    // —— 通用按钮 / 弹窗 ——
    ("确认", ("確認", "Confirm", "確認")),
    ("取消", ("取消", "Cancel", "キャンセル")),
    // —— 文件对话框 ——
    (
        "选择 DNS 列表表格文件（Excel / CSV）",
        (
            "選擇 DNS 清單表格檔案（Excel / CSV）",
            "Select DNS list file (Excel / CSV)",
            "DNS 一覧ファイルを選択（Excel / CSV）",
        ),
    ),
    ("Excel / CSV 表格", ("Excel / CSV 表格", "Excel / CSV tables", "Excel / CSV 表")),
    ("Excel 工作簿 (*.xlsx)", ("Excel 活頁簿 (*.xlsx)", "Excel workbook (*.xlsx)", "Excel ブック (*.xlsx)")),
    ("CSV 文件 (*.csv)", ("CSV 檔案 (*.csv)", "CSV file (*.csv)", "CSV ファイル (*.csv)")),
    ("所有文件", ("所有檔案", "All files", "すべてのファイル")),
    // —— 启动 / 日志 ——
    (
        "玖九 DNS 切换工具已就绪（当前为【{mode}】，点击右上角主题按钮可切换外观）。",
        (
            "玖九 DNS 切換工具已就緒（目前為【{mode}】，點擊右上角主題按鈕可切換外觀）。",
            "JoJiu DNS Switcher is ready (current theme: [{mode}]; use the theme menu at the top right to switch).",
            "JoJiu DNS 切替ツールの準備ができました（現在：【{mode}】、右上のテーマボタンで切り替え可能）。",
        ),
    ),
    (
        "玖九 DNS 切换工具已就绪（当前为{mode}主题，点击右上角开关可切换外观）。",
        (
            "玖九 DNS 切換工具已就緒（目前為{mode}主題，點擊右上角開關可切換外觀）。",
            "JoJiu DNS Switcher is ready ({mode} theme; use the switch at the top right to change appearance).",
            "JoJiu DNS 切替ツールの準備ができました（現在は{mode}テーマ。右上のスイッチで切り替えられます）。",
        ),
    ),
    (
        "当前处于管理员权限模式，可直接修改网卡 DNS 与刷新系统缓存。",
        (
            "目前處於管理員權限模式，可直接修改網卡 DNS 與重新整理系統快取。",
            "Running with administrator rights: you can change adapter DNS and flush the cache directly.",
            "管理者権限で実行中です。アダプターの DNS 変更とキャッシュ更新を直接実行できます。",
        ),
    ),
    (
        "当前为标准用户模式：Ping 测速与刷新缓存可直接执行；修改网卡 DNS 时按需请求一次管理员授权。",
        (
            "目前為標準使用者模式：Ping 測速與重新整理快取可直接執行；修改網卡 DNS 時按需請求一次管理員授權。",
            "Standard user mode: Ping test and cache flush run directly; changing adapter DNS asks for administrator approval once when needed.",
            "標準ユーザーモードです。Ping 測定とキャッシュ更新はそのまま実行でき、DNS 変更時のみ管理者承認を一度要求します。",
        ),
    ),
    ("已切换至【{mode}】。", ("已切換至【{mode}】。", "Switched to [{mode}].", "【{mode}】に切り替えました。")),
    ("已切换语言：{lang}。", ("已切換語言：{lang}。", "Language changed: {lang}.", "言語を切り替えました：{lang}。")),
    (
        "当前有任务正在执行，请稍候...",
        (
            "目前有任務正在執行，請稍候...",
            "A task is already running, please wait...",
            "実行中のタスクがあります。しばらくお待ちください...",
        ),
    ),
    ("已清空执行结果记录。", ("已清除執行結果記錄。", "Log cleared.", "実行ログを消去しました。")),
    (
        "当前未检测到活跃的网络连接（以太网或 WLAN）{d}。",
        (
            "目前未偵測到使用中的網路連線（乙太網路或 WLAN）{d}。",
            "No active network connection (Ethernet or WLAN) detected{d}.",
            "アクティブなネットワーク接続（イーサネットまたは WLAN）が見つかりません{d}。",
        ),
    ),
    (
        "未能完整读取网卡详情，当前显示为降级信息：{note}",
        (
            "未能完整讀取網卡詳情，目前顯示為降級資訊：{note}",
            "Could not read full adapter details; showing degraded info: {note}",
            "アダプター詳細を完全に取得できず、簡易情報を表示しています：{note}",
        ),
    ),
    (
        "网络状态已刷新：适配器【{a}】，DNS 模式【{m}】，主 DNS：{p} / 备 DNS：{s}。",
        (
            "網路狀態已更新：網卡【{a}】，DNS 模式【{m}】，主 DNS：{p} / 備 DNS：{s}。",
            "Network status refreshed: adapter [{a}], DNS mode [{m}], primary DNS: {p} / secondary DNS: {s}.",
            "ネットワーク状態を更新しました：アダプター【{a}】、DNS モード【{m}】、プライマリ DNS：{p} / セカンダリ DNS：{s}。",
        ),
    ),
    ("未选择有效的 DNS 方案。", ("未選擇有效的 DNS 方案。", "No valid DNS profile selected.", "有効な DNS プロファイルが選択されていません。")),
    (
        "当前没有处于连接状态的以太网或 WLAN 适配器。",
        (
            "目前沒有處於連線狀態的乙太網路或 WLAN 網卡。",
            "No connected Ethernet or WLAN adapter found.",
            "接続中のイーサネットまたは WLAN アダプターがありません。",
        ),
    ),
    ("未知原因", ("未知原因", "unknown reason", "不明な原因")),
    ("未知错误", ("未知錯誤", "unknown error", "不明なエラー")),
    (
        "无法读取当前网卡的详细信息，为避免误操作已中止（{note}）。请点击「刷新网络状态」后重试。",
        (
            "無法讀取目前網卡的詳細資訊，為避免誤操作已中止（{note}）。請點擊「重新整理網路狀態」後重試。",
            "Unable to read adapter details; aborted to avoid mistakes ({note}). Click \"Refresh\" and try again.",
            "アダプター詳細を取得できなかったため、誤操作防止のため中止しました（{note}）。「更新」を押して再試行してください。",
        ),
    ),
    (
        "无法写入提权交接文件（{e}），本次操作未执行。",
        (
            "無法寫入提權交接檔案（{e}），本次操作未執行。",
            "Cannot write the elevation hand-over file ({e}); the action was not performed.",
            "昇格用の引き継ぎファイルを書き込めません（{e}）。操作は実行されませんでした。",
        ),
    ),
    ("提权失败", ("提權失敗", "Elevation Failed", "昇格に失敗")),
    (
        "正在请求一次 UAC 管理员授权，请在系统弹窗中点击「是」...",
        (
            "正在請求一次 UAC 管理員授權，請在系統彈窗中點擊「是」...",
            "Requesting UAC administrator approval; please click \"Yes\" in the system prompt...",
            "UAC の管理者承認を要求しています。システムのダイアログで「はい」を押してください...",
        ),
    ),
    ("需要管理员权限", ("需要管理員權限", "Administrator Rights Required", "管理者権限が必要です")),
    (
        "修改网卡 DNS 需要管理员权限。\n切换管理员身份将会重启软件，是否继续？",
        (
            "修改網卡 DNS 需要管理員權限。\n切換管理員身分將會重新啟動軟體，是否繼續？",
            "Changing adapter DNS requires administrator rights.\nSwitching to administrator will restart the app. Continue?",
            "アダプターの DNS 変更には管理者権限が必要です。\n管理者に切り替えるとアプリが再起動します。続行しますか？",
        ),
    ),
    (
        "已取消管理员权限切换，本次操作未执行。",
        (
            "已取消管理員權限切換，本次操作未執行。",
            "Elevation cancelled; the action was not performed.",
            "管理者への切り替えをキャンセルしました。操作は実行されませんでした。",
        ),
    ),
    (
        "管理员权限请求已取消或未能启动，本次操作未执行。",
        (
            "管理員權限請求已取消或未能啟動，本次操作未執行。",
            "The elevation request was cancelled or failed to start; the action was not performed.",
            "管理者権限の要求がキャンセルされたか開始できませんでした。操作は実行されませんでした。",
        ),
    ),
    (
        "管理员进程启动超时，已恢复当前标准用户窗口，本次操作未执行。",
        (
            "管理員處理程序啟動逾時，已恢復目前標準使用者視窗，本次操作未執行。",
            "The administrator process timed out; the standard-user window was restored and the action was not performed.",
            "管理者プロセスの起動がタイムアウトしました。標準ユーザーのウィンドウを復元し、操作は実行されませんでした。",
        ),
    ),
    (
        "管理员授权已完成，正在继续执行「一键切换到所选」...",
        (
            "管理員授權已完成，正在繼續執行「一鍵切換到所選」...",
            "Administrator approval completed; continuing \"Switch to Selected\"...",
            "管理者承認が完了しました。「選択に切り替え」を続行します...",
        ),
    ),
    (
        "管理员授权已完成，正在继续执行「恢复自动获取DNS」...",
        (
            "管理員授權已完成，正在繼續執行「恢復自動取得DNS」...",
            "Administrator approval completed; continuing \"Restore Auto DNS\"...",
            "管理者承認が完了しました。「DNS を自動取得に戻す」を続行します...",
        ),
    ),
    (
        "已成功切换为管理员身份运行。",
        (
            "已成功切換為管理員身分執行。",
            "Now running as administrator.",
            "管理者として実行しています。",
        ),
    ),
    (
        "当前已经是以管理员身份运行，无需再次提权。",
        (
            "目前已經是以管理員身分執行，無需再次提權。",
            "Already running as administrator; no need to elevate again.",
            "すでに管理者として実行中のため、再度の昇格は不要です。",
        ),
    ),
    ("切换管理员身份", ("切換管理員身分", "Switch to Administrator", "管理者に切り替え")),
    (
        "切换管理员身份将会重启软件，是否确认继续？",
        (
            "切換管理員身分將會重新啟動軟體，是否確認繼續？",
            "Switching to administrator will restart the app. Continue?",
            "管理者に切り替えるとアプリが再起動します。続行しますか？",
        ),
    ),
    ("已取消切换管理员身份。", ("已取消切換管理員身分。", "Switching to administrator cancelled.", "管理者への切り替えをキャンセルしました。")),
    (
        "未能提升为管理员身份（可能已取消 UAC 提示）。",
        (
            "未能提升為管理員身分（可能已取消 UAC 提示）。",
            "Could not elevate to administrator (the UAC prompt may have been cancelled).",
            "管理者に昇格できませんでした（UAC がキャンセルされた可能性があります）。",
        ),
    ),
    ("正在刷新本机 DNS 缓存...", ("正在重新整理本機 DNS 快取...", "Flushing local DNS cache...", "ローカル DNS キャッシュを更新しています...")),
    ("刷新本机 DNS 缓存异常：{e}", ("重新整理本機 DNS 快取異常：{e}", "Error while flushing local DNS cache: {e}", "ローカル DNS キャッシュの更新中にエラー：{e}")),
    ("刷新 DNS 缓存完成", ("重新整理 DNS 快取完成", "DNS Cache Flushed", "DNS キャッシュの更新完了")),
    ("刷新 DNS 缓存失败", ("重新整理 DNS 快取失敗", "Flush DNS Cache Failed", "DNS キャッシュの更新に失敗")),
    ("已成功刷新本机 DNS 解析缓存。", ("已成功重新整理本機 DNS 解析快取。", "Local DNS resolver cache flushed successfully.", "ローカル DNS リゾルバーキャッシュを更新しました。")),
    (
        "刷新本机 DNS 缓存受系统安全策略限制（{d}），请先点击右上角「提升为管理员身份(一次)」后再试。",
        (
            "重新整理本機 DNS 快取受系統安全性原則限制（{d}），請先點擊右上角「提升為管理員身分(一次)」後再試。",
            "Flushing the DNS cache is restricted by system security policy ({d}). Click \"Run as Admin\" at the top right and try again.",
            "システムのセキュリティポリシーによりキャッシュ更新が制限されています（{d}）。右上の「管理者に昇格」を押してから再試行してください。",
        ),
    ),
    ("刷新本机 DNS 缓存失败：{d}", ("重新整理本機 DNS 快取失敗：{d}", "Failed to flush local DNS cache: {d}", "ローカル DNS キャッシュの更新に失敗：{d}")),
    ("参数校验未通过：{err}", ("參數驗證未通過：{err}", "Validation failed: {err}", "入力チェックに失敗：{err}")),
    ("DNS 参数提示", ("DNS 參數提示", "DNS Parameter Notice", "DNS パラメーターの確認")),
    ("切换中止：{err}", ("切換中止：{err}", "Switch aborted: {err}", "切り替えを中止：{err}")),
    ("DNS 切换中止", ("DNS 切換中止", "DNS Switch Aborted", "DNS 切り替えを中止")),
    ("正在切换到【{label}】...", ("正在切換到【{label}】...", "Switching to [{label}]...", "【{label}】に切り替えています...")),
    ("切换失败：{err}", ("切換失敗：{err}", "Switch failed: {err}", "切り替えに失敗：{err}")),
    ("切换成功 [{ad}] -> {label}：{msg}", ("切換成功 [{ad}] -> {label}：{msg}", "Switched [{ad}] -> {label}: {msg}", "切り替え成功 [{ad}] -> {label}：{msg}")),
    ("切换失败 [{ad}]：{msg}", ("切換失敗 [{ad}]：{msg}", "Switch failed [{ad}]: {msg}", "切り替え失敗 [{ad}]：{msg}")),
    ("切换过程中发生异常：{e}", ("切換過程中發生異常：{e}", "Exception during switch: {e}", "切り替え中に例外が発生：{e}")),
    ("DNS 切换完成", ("DNS 切換完成", "DNS Switched", "DNS 切り替え完了")),
    ("DNS 切换失败", ("DNS 切換失敗", "DNS Switch Failed", "DNS 切り替え失敗")),
    ("目标方案：{label}\n{msg}", ("目標方案：{label}\n{msg}", "Target profile: {label}\n{msg}", "対象プロファイル：{label}\n{msg}")),
    ("正在恢复自动获取 DNS（DHCP）...", ("正在恢復自動取得 DNS（DHCP）...", "Restoring automatic DNS (DHCP)...", "DNS の自動取得 (DHCP) に戻しています...")),
    ("恢复失败：{err}", ("恢復失敗：{err}", "Restore failed: {err}", "復元に失敗：{err}")),
    ("并已自动刷新 DNS 缓存", ("並已自動重新整理 DNS 快取", "and the DNS cache was flushed", "DNS キャッシュも更新しました")),
    ("（自动刷新 DNS 缓存提示：{m}）", ("（自動重新整理 DNS 快取提示：{m}）", "(auto flush DNS cache note: {m})", "（DNS キャッシュ自動更新の通知：{m}）")),
    ("已将【{ad}】切换回自动获取 DNS（DHCP）{f}。", ("已將【{ad}】切換回自動取得 DNS（DHCP）{f}。", "Adapter [{ad}] switched back to automatic DNS (DHCP) {f}.", "【{ad}】を DNS 自動取得 (DHCP) に戻しました。{f}")),
    ("恢复成功：{m}", ("恢復成功：{m}", "Restore succeeded: {m}", "復元成功：{m}")),
    ("恢复失败 [{ad}]：{msg}", ("恢復失敗 [{ad}]：{msg}", "Restore failed [{ad}]: {msg}", "復元失敗 [{ad}]：{msg}")),
    ("恢复过程中发生异常：{e}", ("恢復過程中發生異常：{e}", "Exception during restore: {e}", "復元中に例外が発生：{e}")),
    ("恢复自动获取 DNS 完成", ("恢復自動取得 DNS 完成", "Automatic DNS Restored", "DNS 自動取得への復元完了")),
    ("恢复自动获取 DNS 失败", ("恢復自動取得 DNS 失敗", "Restore Automatic DNS Failed", "DNS 自動取得への復元に失敗")),
    (
        "开始并发 Ping 全部 DNS（同时检测主 DNS 与备 DNS，共 {n} 组）...",
        (
            "開始併發 Ping 全部 DNS（同時偵測主 DNS 與備 DNS，共 {n} 組）...",
            "Starting concurrent ping of all DNS servers (primary and secondary, {n} sets)...",
            "全 DNS への並列 Ping を開始します（プライマリ／セカンダリ同時、{n} 組）...",
        ),
    ),
    (
        "并发 Ping 测速完成（耗时 {t}s） -> {r}",
        (
            "併發 Ping 測速完成（耗時 {t}s） -> {r}",
            "Concurrent ping finished (took {t}s) -> {r}",
            "並列 Ping 測定が完了しました（所要 {t}s） -> {r}",
        ),
    ),
    (
        "{label}[主{pi}→{pb}，备{si}→{sb}]",
        (
            "{label}[主{pi}→{pb}，備{si}→{sb}]",
            "{label}[pri {pi}→{pb}, sec {si}→{sb}]",
            "{label}[主{pi}→{pb}、副{si}→{sb}]",
        ),
    ),
    ("Ping 测速过程中发生异常：{e}", ("Ping 測速過程中發生異常：{e}", "Exception during ping test: {e}", "Ping 測定中に例外が発生：{e}")),
    // —— 导入 / 删除 ——
    ("导入失败：{err}", ("匯入失敗：{err}", "Import failed: {err}", "インポートに失敗：{err}")),
    ("导入 DNS 列表失败", ("匯入 DNS 清單失敗", "Import DNS List Failed", "DNS 一覧のインポートに失敗")),
    ("导入 DNS 列表完成", ("匯入 DNS 清單完成", "DNS List Imported", "DNS 一覧のインポート完了")),
    ("，跳过无效行 {n} 条", ("，跳過無效列 {n} 筆", ", skipped {n} invalid rows", "、無効な行 {n} 件をスキップ")),
    ("，更新重复项 {n} 条", ("，更新重複項 {n} 筆", ", updated {n} duplicates", "、重複 {n} 件を更新")),
    (
        "，更新重复项 {a} 条，跳过无效行 {b} 条",
        (
            "，更新重複項 {a} 筆，跳過無效列 {b} 筆",
            ", updated {a} duplicates, skipped {b} invalid rows",
            "、重複 {a} 件を更新、無効な行 {b} 件をスキップ",
        ),
    ),
    (
        "已从【{f}】导入 {n} 条 DNS 记录{u}{s}，并已自动排序。",
        (
            "已從【{f}】匯入 {n} 筆 DNS 記錄{u}{s}，並已自動排序。",
            "Imported {n} DNS records from [{f}]{u}{s}, sorted automatically.",
            "【{f}】から DNS レコードを {n} 件インポートしました{u}{s}。自動で並べ替えました。",
        ),
    ),
    ("删除 DNS 项", ("刪除 DNS 項", "Delete DNS Entry", "DNS 項目を削除")),
    (
        "确认删除导入的 DNS 项【{name}】（{ip}）吗？",
        (
            "確認刪除匯入的 DNS 項【{name}】（{ip}）嗎？",
            "Delete the imported DNS entry [{name}] ({ip})?",
            "インポートした DNS 項目【{name}】（{ip}）を削除しますか？",
        ),
    ),
    ("已删除 DNS 项：【{name}】。", ("已刪除 DNS 項：【{name}】。", "Deleted DNS entry: [{name}].", "DNS 項目【{name}】を削除しました。")),
    ("未选择要删除的项", ("未選擇要刪除的項", "Nothing Selected", "削除する項目が未選択です")),
    (
        "请先勾选导入项左侧的复选框（支持多选），或点击单个导入项右侧的 × 删除。",
        (
            "請先勾選匯入項左側的核取方塊（支援多選），或點擊單個匯入項右側的 × 刪除。",
            "Tick the checkboxes on the left of imported entries (multi-select supported), or click × on the right of a single entry.",
            "インポート項目の左のチェックボックスを選択（複数可）するか、項目右側の × をクリックしてください。",
        ),
    ),
    ("批量删除 DNS 项", ("批次刪除 DNS 項", "Delete Selected Entries", "DNS 項目を一括削除")),
    (
        "确认删除选中的 {n} 条导入 DNS 记录吗？",
        (
            "確認刪除選取的 {n} 筆匯入 DNS 記錄嗎？",
            "Delete the {n} selected imported DNS records?",
            "選択した {n} 件のインポート DNS レコードを削除しますか？",
        ),
    ),
    ("已批量删除 {n} 条导入的 DNS 记录。", ("已批次刪除 {n} 筆匯入的 DNS 記錄。", "Deleted {n} imported DNS records.", "インポートした DNS レコードを {n} 件削除しました。")),
    ("清空导入列表", ("清空匯入清單", "Clear Imported List", "インポート一覧を消去")),
    (
        "确认清空全部 {n} 条导入的 DNS 记录吗？（内置预设不会被删除）",
        (
            "確認清空全部 {n} 筆匯入的 DNS 記錄嗎？（內建預設不會被刪除）",
            "Clear all {n} imported DNS records? (Built-in presets are kept.)",
            "インポートした DNS レコード {n} 件をすべて消去しますか？（組み込みプリセットは削除されません）",
        ),
    ),
    ("已清空全部 {n} 条导入的 DNS 列表。", ("已清空全部 {n} 筆匯入的 DNS 清單。", "Cleared all {n} imported DNS records.", "インポートした DNS 一覧 {n} 件をすべて消去しました。")),
    // —— 自定义 DNS 输入校验 ——
    (
        "自定义 DNS 输入框为空，请输入有效的 IPv4 地址（例如：1.1.1.1,1.0.0.1）。",
        (
            "自訂 DNS 輸入框為空，請輸入有效的 IPv4 位址（例如：1.1.1.1,1.0.0.1）。",
            "The custom DNS box is empty. Enter valid IPv4 addresses (e.g. 1.1.1.1,1.0.0.1).",
            "カスタム DNS 欄が空です。有効な IPv4 アドレスを入力してください（例：1.1.1.1,1.0.0.1）。",
        ),
    ),
    ("未检测到有效的 IPv4 地址。", ("未偵測到有效的 IPv4 位址。", "No valid IPv4 address found.", "有効な IPv4 アドレスが見つかりません。")),
    (
        "最多支持填写主 DNS 与备 DNS 两个 IPv4 地址（用逗号分隔）。",
        (
            "最多支援填寫主 DNS 與備 DNS 兩個 IPv4 位址（以逗號分隔）。",
            "At most two IPv4 addresses (primary and secondary, comma-separated) are supported.",
            "指定できる IPv4 アドレスはプライマリとセカンダリの 2 つまでです（カンマ区切り）。",
        ),
    ),
    (
        "主 DNS 地址无效：{x}（请输入合法的 IPv4 地址）",
        (
            "主 DNS 位址無效：{x}（請輸入合法的 IPv4 位址）",
            "Invalid primary DNS address: {x} (enter a valid IPv4 address)",
            "プライマリ DNS アドレスが無効です：{x}（有効な IPv4 アドレスを入力してください）",
        ),
    ),
    ("主 DNS 地址无效：{x}（{y}）", ("主 DNS 位址無效：{x}（{y}）", "Invalid primary DNS address: {x} ({y})", "プライマリ DNS アドレスが無効です：{x}（{y}）")),
    (
        "备 DNS 地址无效：{x}（请输入合法的 IPv4 地址）",
        (
            "備 DNS 位址無效：{x}（請輸入合法的 IPv4 位址）",
            "Invalid secondary DNS address: {x} (enter a valid IPv4 address)",
            "セカンダリ DNS アドレスが無効です：{x}（有効な IPv4 アドレスを入力してください）",
        ),
    ),
    ("备 DNS 地址无效：{x}（{y}）", ("備 DNS 位址無效：{x}（{y}）", "Invalid secondary DNS address: {x} ({y})", "セカンダリ DNS アドレスが無効です：{x}（{y}）")),
    ("不是合法的 IPv4 地址", ("不是合法的 IPv4 位址", "not a valid IPv4 address", "有効な IPv4 アドレスではありません")),
    ("0.0.0.0 不能作为 DNS 服务器", ("0.0.0.0 不能作為 DNS 伺服器", "0.0.0.0 cannot be used as a DNS server", "0.0.0.0 は DNS サーバーとして使用できません")),
    ("广播地址不能作为 DNS 服务器", ("廣播位址不能作為 DNS 伺服器", "A broadcast address cannot be used as a DNS server", "ブロードキャストアドレスは DNS サーバーとして使用できません")),
    ("组播地址不能作为 DNS 服务器", ("多播位址不能作為 DNS 伺服器", "A multicast address cannot be used as a DNS server", "マルチキャストアドレスは DNS サーバーとして使用できません")),
    (
        "保留地址段（240.0.0.0/4）不能作为 DNS 服务器",
        (
            "保留位址段（240.0.0.0/4）不能作為 DNS 伺服器",
            "The reserved range (240.0.0.0/4) cannot be used as a DNS server",
            "予約済みアドレス範囲（240.0.0.0/4）は DNS サーバーとして使用できません",
        ),
    ),
    // —— 表格解析 ——
    ("未在 Excel 文件中找到工作表", ("未在 Excel 檔案中找到工作表", "No worksheet found in the Excel file", "Excel ファイルにワークシートが見つかりません")),
    (
        "暂不支持旧版 .xls 二进制格式，请在 Excel 中另存为 .xlsx 或 .csv 后再导入。",
        (
            "暫不支援舊版 .xls 二進位格式，請在 Excel 中另存為 .xlsx 或 .csv 後再匯入。",
            "The legacy binary .xls format is not supported. Save it as .xlsx or .csv in Excel and import again.",
            "旧形式の .xls には対応していません。Excel で .xlsx または .csv として保存してから再度インポートしてください。",
        ),
    ),
    (
        "不支持的文件格式：{ext}（请选择 .xlsx 或 .csv 文件）",
        (
            "不支援的檔案格式：{ext}（請選擇 .xlsx 或 .csv 檔案）",
            "Unsupported file format: {ext} (choose an .xlsx or .csv file)",
            "非対応のファイル形式：{ext}（.xlsx または .csv を選択してください）",
        ),
    ),
    (
        "文件不是有效的 .xlsx 工作簿（可能已损坏或实为旧版 .xls）。",
        (
            "檔案不是有效的 .xlsx 活頁簿（可能已損毀或實為舊版 .xls）。",
            "The file is not a valid .xlsx workbook (it may be corrupted or actually a legacy .xls).",
            "有効な .xlsx ブックではありません（破損しているか、旧形式の .xls の可能性があります）。",
        ),
    ),
    ("读取文件失败：{e}", ("讀取檔案失敗：{e}", "Failed to read file: {e}", "ファイルの読み込みに失敗：{e}")),
    ("表格内容为空，未找到可导入的 DNS 记录。", ("表格內容為空，未找到可匯入的 DNS 記錄。", "The table is empty; no importable DNS records found.", "表が空で、インポート可能な DNS レコードがありません。")),
    (
        "未在表格中识别到有效的 IPv4 DNS 记录，请确认列格式为：名称 | 主 DNS (IPv4) | 备 DNS (IPv4)。",
        (
            "未在表格中識別到有效的 IPv4 DNS 記錄，請確認欄位格式為：名稱 | 主 DNS (IPv4) | 備 DNS (IPv4)。",
            "No valid IPv4 DNS records recognized. Make sure the columns are: Name | Primary DNS (IPv4) | Secondary DNS (IPv4).",
            "有効な IPv4 DNS レコードを認識できません。列形式を「名前 | プライマリ DNS (IPv4) | セカンダリ DNS (IPv4)」にしてください。",
        ),
    ),
    // —— 底层命令 / 设置结果 ——
    ("命令执行超时（超过 {t} 秒）：{c}", ("命令執行逾時（超過 {t} 秒）：{c}", "Command timed out (over {t} s): {c}", "コマンドがタイムアウトしました（{t} 秒超）：{c}")),
    ("未找到系统命令：{c}", ("找不到系統命令：{c}", "System command not found: {c}", "システムコマンドが見つかりません：{c}")),
    ("命令执行异常：{e}", ("命令執行異常：{e}", "Command execution error: {e}", "コマンド実行エラー：{e}")),
    ("未能完整读取 Windows 适配器详情", ("未能完整讀取 Windows 網卡詳情", "Could not read full Windows adapter details", "Windows アダプター詳細を完全に取得できませんでした")),
    ("当前非 Windows 系统，无法修改 Windows 网卡 DNS。", ("目前非 Windows 系統，無法修改 Windows 網卡 DNS。", "Not a Windows system; cannot change Windows adapter DNS.", "Windows 以外のシステムのため、Windows アダプターの DNS は変更できません。")),
    ("已将【{a}】恢复为自动获取 DNS（DHCP）。", ("已將【{a}】恢復為自動取得 DNS（DHCP）。", "Adapter [{a}] restored to automatic DNS (DHCP).", "【{a}】を DNS 自動取得 (DHCP) に戻しました。")),
    ("恢复自动获取 DNS 失败：{e}", ("恢復自動取得 DNS 失敗：{e}", "Failed to restore automatic DNS: {e}", "DNS 自動取得への復元に失敗：{e}")),
    ("设置主 DNS ({p}) 失败：{e}", ("設定主 DNS ({p}) 失敗：{e}", "Failed to set primary DNS ({p}): {e}", "プライマリ DNS ({p}) の設定に失敗：{e}")),
    ("但添加备 DNS ({s}) 失败：{e}", ("但新增備 DNS ({s}) 失敗：{e}", "but adding secondary DNS ({s}) failed: {e}", "ただしセカンダリ DNS ({s}) の追加に失敗：{e}")),
    ("已自动刷新 DNS 缓存", ("已自動重新整理 DNS 快取", "DNS cache flushed automatically", "DNS キャッシュを自動更新しました")),
    ("自动刷新 DNS 缓存提示：{m}", ("自動重新整理 DNS 快取提示：{m}", "Auto flush DNS cache note: {m}", "DNS キャッシュ自動更新の通知：{m}")),
    (
        "已将【{a}】切换为手动 DNS —— 主：{p} / 备：{s}，{f}。",
        (
            "已將【{a}】切換為手動 DNS —— 主：{p} / 備：{s}，{f}。",
            "Adapter [{a}] set to manual DNS - primary: {p} / secondary: {s}; {f}.",
            "【{a}】を手動 DNS に設定しました —— プライマリ：{p} / セカンダリ：{s}、{f}。",
        ),
    ),
    ("关于软件", ("關於軟體", "About JoJiu DNS Switcher", "バージョン情報")),
    ("点击查看版本与版权信息", ("點擊查看版本與版權資訊", "Click to view version & copyright info", "クリックしてバージョンと著作権情報を表示")),
    (
        "产品名称：玖九 DNS 切换工具（JoJiu DNS Switcher）\n当前版本：v{v}（文件版本 {fv}）\n运行架构：Windows x64 原生轻量版\n版权信息：{c}",
        (
            "產品名稱：玖九 DNS 切換工具（JoJiu DNS Switcher）\n目前版本：v{v}（檔案版本 {fv}）\n執行架構：Windows x64 原生輕量版\n版權資訊：{c}",
            "Product: JoJiu DNS Switcher\nVersion: v{v} (File version {fv})\nRuntime: Windows x64 Native Lightweight\nCopyright: {c}",
            "製品名：JoJiu DNS 切替ツール（JoJiu DNS Switcher）\nバージョン：v{v}（ファイルバージョン {fv}）\nアーキテクチャ：Windows x64 ネイティブ軽量版\n著作権：{c}",
        ),
    ),
];

/// 零堆分配栈上解析 `{placeholder}` 模板（最多支持 8 个占位符）
fn split_template_key_stack(
    key: &'static str,
    lits: &mut [&'static str; 9],
    names: &mut [&'static str; 8],
) -> (usize, usize) {
    let mut n_count = 0usize;
    let mut literal_len = 0usize;
    let mut rest = key;

    while n_count < 8 {
        let Some(open_idx) = rest.find('{') else {
            break;
        };
        let Some(rel_close) = rest[open_idx + 1..].find('}') else {
            break;
        };
        let close_idx = open_idx + 1 + rel_close;
        let cand_name = &rest[open_idx + 1..close_idx];
        if !cand_name.is_empty()
            && cand_name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            let lit = &rest[..open_idx];
            literal_len += lit.len();
            lits[n_count] = lit;
            names[n_count] = cand_name;
            n_count += 1;
            rest = &rest[close_idx + 1..];
        } else {
            break;
        }
    }

    literal_len += rest.len();
    lits[n_count] = rest;
    (n_count, literal_len)
}

fn match_mid_segments<'a>(
    rem: &'a str,
    mid_lits: &[&str],
    out: &mut [&'a str; 8],
    depth: usize,
) -> bool {
    if mid_lits.is_empty() {
        out[depth] = rem;
        return true;
    }
    let sep = mid_lits[0];
    if sep.is_empty() {
        for (pos, _) in rem
            .char_indices()
            .chain(std::iter::once((rem.len(), '\0')))
        {
            out[depth] = &rem[..pos];
            if match_mid_segments(&rem[pos..], &mid_lits[1..], out, depth + 1) {
                return true;
            }
        }
        false
    } else {
        let mut search_from = 0usize;
        while let Some(rel) = rem[search_from..].find(sep) {
            let pos = search_from + rel;
            out[depth] = &rem[..pos];
            if match_mid_segments(&rem[pos + sep.len()..], &mid_lits[1..], out, depth + 1) {
                return true;
            }
            let step = rem[pos..].chars().next().map_or(1, |c| c.len_utf8());
            search_from = pos + step;
        }
        false
    }
}

fn match_template_stack<'a>(
    text: &'a str,
    literals: &[&str],
    captures: &mut [&'a str; 8],
) -> bool {
    let Some(k) = literals.len().checked_sub(1) else {
        return false;
    };
    if k == 0 {
        return false;
    }
    let prefix = literals[0];
    let suffix = literals[k];
    if text.len() < prefix.len() + suffix.len()
        || !text.starts_with(prefix)
        || !text.ends_with(suffix)
    {
        return false;
    }
    let rem = &text[prefix.len()..text.len() - suffix.len()];
    match_mid_segments(rem, &literals[1..k], captures, 0)
}

fn pick_row(row: TrRow, lang: Lang, fallback: &'static str) -> &'static str {
    match lang {
        Lang::ZhCn => fallback,
        Lang::ZhTw => row.0,
        Lang::En => row.1,
        Lang::Ja => row.2,
    }
}

fn format_template(tmpl: &str, args: &[(&str, &str)]) -> String {
    let mut out = tmpl.to_string();
    for &(k, v) in args {
        let mut token = String::with_capacity(k.len() + 2);
        token.push('{');
        token.push_str(k);
        token.push('}');
        out = out.replace(&token, v);
    }
    out
}

pub fn tr_args(key: &str, args: &[(&str, &str)], lang: Lang) -> String {
    if lang == Lang::ZhCn {
        return format_template(key, args);
    }
    for &(k_static, row) in ENTRIES {
        if k_static == key {
            let tmpl = pick_row(row, lang, k_static);
            return format_template(tmpl, args);
        }
    }
    format_template(key, args)
}

pub fn tr(text: &str, lang: Lang) -> String {
    if lang == Lang::ZhCn || text.is_empty() {
        return text.to_string();
    }

    for &(k_static, row) in ENTRIES {
        if k_static == text && !k_static.contains('{') {
            return pick_row(row, lang, k_static).to_string();
        }
    }

    let mut best_match: Option<(&'static str, TrRow, usize, [&'static str; 8], [&str; 8], usize)> =
        None;
    for &(key, row) in ENTRIES {
        if !key.contains('{') {
            continue;
        }
        let mut lits = [""; 9];
        let mut names = [""; 8];
        let (n_count, lit_len) = split_template_key_stack(key, &mut lits, &mut names);
        if n_count == 0 {
            continue;
        }
        if let Some((_, _, best_len, _, _, _)) = best_match {
            if lit_len <= best_len {
                continue;
            }
        }
        let mut caps = [""; 8];
        if match_template_stack(text, &lits[..=n_count], &mut caps) {
            best_match = Some((key, row, lit_len, names, caps, n_count));
        }
    }

    if let Some((key, row, _, names, caps, n_count)) = best_match {
        let mut out = pick_row(row, lang, key).to_string();
        for i in 0..n_count {
            let translated_val = tr(caps[i], lang);
            let mut token = String::with_capacity(names[i].len() + 2);
            token.push('{');
            token.push_str(names[i]);
            token.push('}');
            out = out.replace(&token, &translated_val);
        }
        return out;
    }

    if text.contains('；') {
        let sep = if lang == Lang::En { "; " } else { "；" };
        return text
            .split('；')
            .map(|p| tr(p, lang))
            .collect::<Vec<_>>()
            .join(sep);
    }

    if text.contains(" | ") {
        return text
            .split(" | ")
            .map(|p| tr(p, lang))
            .collect::<Vec<_>>()
            .join(" | ");
    }

    text.to_string()
}
