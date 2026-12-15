pub type TrRow = (&'static str, &'static str, &'static str);

pub static ENTRIES: &[(&str, TrRow)] = &[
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
    ("超时", ("逾時", "timeout", "時間切れ")),
    ("格式无效", ("格式無效", "Invalid", "無効な形式")),
    ("测速中...", ("測速中...", "Testing...", "測定中...")),
    // —— 主操作 ——
    ("一键切换到所选", ("一鍵切換到所選", "Switch to Selected", "選択に切り替え")),
    ("恢复自动获取 DNS", ("恢復自動取得 DNS", "Restore Auto DNS", "DNS を自動取得に戻す")),
    ("Ping 测速", ("Ping 測速", "Ping Test", "Ping 測定")),
    ("刷新 DNS 缓存", ("重新整理 DNS 快取", "Flush DNS Cache", "DNS キャッシュを更新")),
    ("执行结果", ("執行結果", "Results", "実行結果")),
    ("操作日志", ("操作日誌", "Activity Log", "操作ログ")),
    ("清空记录", ("清除記錄", "Clear Log", "ログを消去")),
    // —— 通用按钮 / 弹窗 ——
    ("确认", ("確認", "Confirm", "確認")),
    ("确定", ("確定", "OK", "OK")),
    ("取消", ("取消", "Cancel", "キャンセル")),
    ("标准用户", ("標準使用者", "Standard", "標準ユーザー")),
    ("管理员", ("管理員", "Admin", "管理者")),
    ("无 IPv6", ("無 IPv6", "No IPv6", "IPv6 なし")),
    ("复制", ("複製", "Copy", "コピー")),
    ("复制列表", ("複製清單", "Copy List", "一覧コピー")),
    ("复制此 DNS 地址", ("複製此 DNS 位址", "Copy this DNS entry", "この DNS をコピー")),
    ("自定义", ("自訂", "Custom", "カスタム")),
    ("服务名称", ("服務名稱", "Service", "サービス名")),
    ("国家/地区", ("國家/地區", "Region", "国・地域")),
    ("中国内地", ("中國內地", "Mainland China", "中国本土")),
    ("港澳台", ("港澳台", "HK / MO / TW", "香港・マカオ・台湾")),
    ("美国", ("美國", "United States", "アメリカ")),
    ("日本", ("日本", "Japan", "日本")),
    (
        "已复制【{name}】的 DNS 地址到剪贴板。",
        (
            "已複製【{name}】的 DNS 位址到剪貼簿。",
            "Copied DNS entry [{name}] to clipboard.",
            "【{name}】の DNS アドレスをクリップボードにコピーしました。",
        ),
    ),
    (
        "已复制当前地区全部 {n} 组公共 DNS 列表到剪贴板。",
        (
            "已複製目前地區全部 {n} 組公共 DNS 清單到剪貼簿。",
            "Copied all {n} public DNS entries for the current region to clipboard.",
            "現在の地域のパブリック DNS {n} 件をクリップボードにコピーしました。",
        ),
    ),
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
        "刷新本机 DNS 缓存受系统安全策略限制（{d}），请先点击右上角「提升为管理员」后再试。",
        (
            "重新整理本機 DNS 快取受系統安全性原則限制（{d}），請先點擊右上角「提升為管理員」後再試。",
            "Flushing the DNS cache is restricted by system security policy ({d}). Click \"Run as Admin\" at the top right and try again.",
            "システムのセキュリティポリシーによりキャッシュ更新が制限されています（{d}）。右上の「管理者に昇格」を押してから再試行してください。",
        ),
    ),
    (
        "所选网络适配器已断开或不可用，为避免误修改其他网卡已中止。请点击「刷新」后重试。",
        (
            "所選網路介面卡已中斷連線或無法使用，為避免誤修改其他網卡已中止。請點擊「重新整理」後重試。",
            "Selected adapter is disconnected or unavailable; aborted to avoid changing another adapter. Click \"Refresh\" and try again.",
            "選択されたアダプターが切断または利用不可のため、誤変更防止のため中止しました。「更新」を押して再試行してください。",
        ),
    ),
    (
        "系统网络重置失败（{s}），请确认已使用管理员身份运行后重试。",
        (
            "系統網路重設失敗（{s}），請確認已使用管理員身分執行後重試。",
            "System network reset failed ({s}). Please make sure you are running as administrator and try again.",
            "システムネットワークのリセットに失敗しました（{s}）。管理者権限で実行していることを確認して再試行してください。",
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
    (
        "文件不是有效的 .xlsx 工作簿（文件过小）。",
        (
            "檔案不是有效的 .xlsx 活頁簿（檔案過小）。",
            "The file is not a valid .xlsx workbook (file too small).",
            "有効な .xlsx ブックではありません（ファイルサイズが小さすぎます）。",
        ),
    ),
    (
        "文件不是有效的 .xlsx 工作簿（压缩目录为空）。",
        (
            "檔案不是有效的 .xlsx 活頁簿（壓縮目錄為空）。",
            "The file is not a valid .xlsx workbook (empty ZIP directory).",
            "有効な .xlsx ブックではありません（ZIP ディレクトリが空です）。",
        ),
    ),
    (
        "读取 Excel 内部组件失败（本地头损坏）。",
        (
            "讀取 Excel 內部元件失敗（本地標頭損毀）。",
            "Failed to read internal Excel component (corrupted local header).",
            "Excel 内部コンポーネントの読み込みに失敗しました（ローカルヘッダー破損）。",
        ),
    ),
    (
        "读取 Excel 内部数据越界。",
        (
            "讀取 Excel 內部資料越界。",
            "Excel internal data offset is out of bounds.",
            "Excel 内部データのオフセットが範囲外です。",
        ),
    ),
    (
        "Excel 内部工作表体积过大，已取消读取。",
        (
            "Excel 內部工作表體積過大，已取消讀取。",
            "Excel worksheet is too large; import cancelled.",
            "Excel ワークシートが大きすぎるため、読み込みを中止しました。",
        ),
    ),
    (
        "解压 Excel 工作表 XML 数据失败。",
        (
            "解壓 Excel 工作表 XML 資料失敗。",
            "Failed to decompress Excel worksheet XML data.",
            "Excel ワークシート XML データの展開に失敗しました。",
        ),
    ),
    (
        "不支持的 .xlsx 压缩算法（method={m}）。",
        (
            "不支援的 .xlsx 壓縮演算法（method={m}）。",
            "Unsupported .xlsx compression method (method={m}).",
            "非対応の .xlsx 圧縮方式です（method={m}）。",
        ),
    ),
    (
        "读取 Excel XML 文本失败：{e}",
        (
            "讀取 Excel XML 文字失敗：{e}",
            "Failed to read Excel XML text: {e}",
            "Excel XML テキストの読み込みに失敗：{e}",
        ),
    ),
    (
        "文件体积过大（超过 32MB），已取消读取。",
        (
            "檔案體積過大（超過 32MB），已取消讀取。",
            "File is too large (over 32 MB); import cancelled.",
            "ファイルサイズが大きすぎます（32MB 超）。読み込みを中止しました。",
        ),
    ),
    (
        "输入的 DNS 地址已存在于列表中，无需重复添加。",
        (
            "輸入的 DNS 位址已存在於清單中，無需重複新增。",
            "The entered DNS address already exists in the list.",
            "入力された DNS アドレスは既にリストに存在します。",
        ),
    ),
    (
        "备 DNS 地址无效：{s}",
        (
            "備 DNS 位址無效：{s}",
            "Invalid secondary DNS address: {s}",
            "セカンダリ DNS アドレスが無効です：{s}",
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
        "产品名称：玖九 DNS 切换工具\n当前版本：v{v}（文件版本 {fv}）\n运行架构：Windows x64 原生轻量版\n版权信息：{c}\n项目名称：{p}",
        (
            "產品名稱：玖九 DNS 切換工具\n目前版本：v{v}（檔案版本 {fv}）\n執行架構：Windows x64 原生輕量版\n版權資訊：{c}\n專案名稱：{p}",
            "Product: JoJiu DNS Switcher\nVersion: v{v} (File version {fv})\nRuntime: Windows x64 Native Lightweight\nCopyright: {c}\nProject: {p}",
            "製品名：JoJiu DNS 切替ツール\nバージョン：v{v}（ファイルバージョン {fv}）\nアーキテクチャ：Windows x64 ネイティブ軽量版\n著作権：{c}\nプロジェクト名：{p}",
        ),
    ),
    ("系统网络重置", ("系統網路重設", "Network Reset", "ネットワークリセット")),
    ("系统网络重置提示", ("系統網路重設提示", "System Network Reset", "システムネットワークリセット")),
    (
        "该功能需以管理员身份运行才可使用。\n切换管理员身份将会重启软件，是否继续？",
        (
            "該功能需以系統管理員身分執行才可使用。\n切換管理員身分將會重新啟動軟體，是否繼續？",
            "This feature requires Administrator privileges.\nSwitching to Administrator will restart the app. Continue?",
            "この機能は管理者権限で実行する必要があります。\n管理者権限に切り替えるとアプリが再起動されます。続行しますか？",
        ),
    ),
    (
        "该功能需以管理员身份运行才可使用。\n确认立即执行系统网络重置（清空代理残留、修复网络底层、清空 DNS 缓存）吗？",
        (
            "該功能需以系統管理員身分執行才可使用。\n確認立即執行系統網路重設（清空代理殘留、修復網路底層、清空 DNS 快取）嗎？",
            "This feature requires Administrator privileges.\nRun full network reset now (clear proxy leftovers, repair network stack, flush DNS cache)?",
            "この機能は管理者権限で実行する必要があります。\nシステムネットワークリセット（プロキシ残留削除・ネットワーク基盤修復・DNS キャッシュ削除）を実行しますか？",
        ),
    ),
    ("网络重置已执行，请重启系统", ("網路重設已執行，請重新啟動系統", "Network reset completed. Please restart your system.", "ネットワークリセットを実行しました。システムを再起動してください。")),
    ("系统网络重置完成", ("系統網路重設完成", "Network Reset Done", "ネットワークリセット完了")),
    ("一键切换最快 DNS", ("一鍵切換最快 DNS", "Switch Fastest DNS", "最速 DNS に切替")),
    ("一键优选", ("一鍵優選", "Auto Best", "最速切替")),
    ("测速", ("測速", "Speed Test", "速度計測")),
    ("同时设置 IPv6 DNS", ("同時設定 IPv6 DNS", "Also Set IPv6 DNS", "IPv6 DNS も同時設定")),
    (
        "切换 DNS 时一并写入该服务商的 IPv6 DNS（不开关网卡 IPv6 协议，仅防 IPv6 仍走运营商默认 DNS）",
        (
            "切換 DNS 時一併寫入該服務商的 IPv6 DNS（不開關網卡 IPv6 協定，僅防 IPv6 仍走電信商預設 DNS）",
            "Also write this provider's IPv6 DNS when switching (does not toggle the IPv6 protocol; prevents ISP IPv6 DNS leaks).",
            "DNS 切替時に IPv6 DNS も同時に設定します（IPv6 プロトコルの ON/OFF ではなく、プロバイダ既定 IPv6 DNS へのフォールバックを防ぎます）。",
        ),
    ),
    ("Win11 DoH 加密", ("Win11 DoH 加密", "Win11 DoH", "Win11 DoH 暗号化")),
    (
        "Windows 11 原生系统级加密 DNS 仅支持 DoH 模板（系统底层暂不支持原生 DoT）",
        (
            "Windows 11 原生系統級加密 DNS 僅支援 DoH 範本（系統底層暫不支援原生 DoT）",
            "Windows 11 native encrypted DNS supports DoH templates only (native DoT is not supported by Windows).",
            "Windows 11 のネイティブ暗号化 DNS は DoH のみ対応です（OS 標準では DoT 未対応）。",
        ),
    ),
    ("仅 Windows 11 支持系统级 DoH 模板配置", ("僅 Windows 11 支援系統級 DoH 範本設定", "System DoH templates require Windows 11", "システム DoH テンプレートは Windows 11 のみ対応")),
    ("默认", ("預設", "Default", "既定")),
    ("选择网卡", ("選擇網卡", "Select Adapter", "アダプター選択")),
    ("验证解析", ("驗證解析", "Resolve", "解決テスト")),
    ("输入域名如 google.com", ("輸入網域如 google.com", "Domain e.g. google.com", "ドメイン例: google.com")),
    ("正在执行系统网络重置（清空代理残留、修复网络底层、清空 DNS 缓存）...", ("正在執行系統網路重設（清空代理殘留、修復網路底層、清空 DNS 快取）...", "Running system network reset (proxy, stack, DNS cache)...", "システムネットワークリセットを実行中...")),
    ("正在通过 UDP 53 真实测速全部 DNS...", ("正在透過 UDP 53 真實測速全部 DNS...", "Testing all DNS via real UDP 53 queries...", "UDP 53 で全 DNS の実応答速度を計測中...")),
    ("正在通过 UDP 53 测速并自动选择最快 DNS...", ("正在透過 UDP 53 測速並自動選擇最快 DNS...", "Benchmarking DNS via UDP 53 to select the fastest...", "UDP 53 で計測し最速 DNS を自動選択中...")),
    ("未检测到可用的 DNS 服务器，无法自动切换。", ("未偵測到可用的 DNS 伺服器，無法自動切換。", "No reachable DNS server found for auto-switch.", "利用可能な DNS サーバーが見つからず自動切替できません。")),
    ("已自动选中最快 DNS", ("已自動選中最快 DNS", "Auto-selected fastest DNS", "最速 DNS を自動選択")),
    ("（无 A 记录）", ("（無 A 記錄）", "(No A record)", "（A レコードなし）")),
    ("系统默认", ("系統預設", "System Default", "システム既定")),
    ("本地连接", ("區域連線", "Local Area Connection", "ローカル エリア接続")),
    ("无线网络连接", ("無線網路連線", "Wireless Network Connection", "ワイヤレス ネットワーク接続")),
    ("无线局域网", ("無線區域網路", "WLAN", "ワイヤレス LAN")),
    (
        "已将【{a}】切换回自动获取 DNS（DHCP）{v6}，{f}。",
        (
            "已將【{a}】切換回自動取得 DNS（DHCP）{v6}，{f}。",
            "Adapter [{a}] restored to automatic DNS (DHCP){v6}; {f}.",
            "【{a}】を自動 DNS 取得（DHCP）に戻しました{v6}。{f}。",
        ),
    ),
    (
        "，IPv6 DNS 已恢复自动获取 (DHCP)",
        (
            "，IPv6 DNS 已恢復自動取得 (DHCP)",
            ", IPv6 DNS restored to DHCP",
            "、IPv6 DNS も自動取得 (DHCP) に復元",
        ),
    ),
    (
        "IPv6 DNS 已恢复自动获取 (DHCP)",
        (
            "IPv6 DNS 已恢復自動取得 (DHCP)",
            "IPv6 DNS restored to DHCP",
            "IPv6 DNS を自動取得 (DHCP) に復元しました",
        ),
    ),
    (
        "IPv6 DNS 已同步：{p} / {s}",
        (
            "IPv6 DNS 已同步：{p} / {s}",
            "IPv6 DNS applied: {p} / {s}",
            "IPv6 DNS を設定しました：{p} / {s}",
        ),
    ),
    (
        "设置 IPv6 主 DNS ({p}) 失败：{r}",
        (
            "設定 IPv6 主 DNS ({p}) 失敗：{r}",
            "Failed to set IPv6 primary DNS ({p}): {r}",
            "IPv6 プライマリ DNS ({p}) の設定に失敗しました：{r}",
        ),
    ),
    (
        "Win11 DoH 已启用 ({ip} -> {tpl})",
        (
            "Win11 DoH 已啟用 ({ip} -> {tpl})",
            "Win11 DoH enabled ({ip} -> {tpl})",
            "Win11 DoH を有効にしました ({ip} -> {tpl})",
        ),
    ),
    (
        "Win11 DoH 配置失败 ({ip})：{r}",
        (
            "Win11 DoH 設定失敗 ({ip})：{r}",
            "Win11 DoH configuration failed ({ip}): {r}",
            "Win11 DoH の設定に失敗しました ({ip})：{r}",
        ),
    ),
    (
        "提示：{ip} 暂无内置 DoH 模板，已跳过 Win11 DoH 加密规则。",
        (
            "提示：{ip} 暫無內建 DoH 範本，已略過 Win11 DoH 加密規則。",
            "Note: No built-in DoH template for {ip}; Win11 DoH encryption skipped.",
            "ヒント：{ip} の内蔵 DoH テンプレートがないため、Win11 DoH 暗号化をスキップしました。",
        ),
    ),
    (
        "管理员授权已完成，正在继续执行「系统网络重置」...",
        (
            "系統管理員授權已完成，正在繼續執行「系統網路重設」...",
            "Administrator authorization granted. Continuing System Network Reset...",
            "管理者認証が完了しました。「ネットワークリセット」を続行します...",
        ),
    ),
    (
        "已清空代理残留、修复网络底层协议栈并清空 DNS 缓存，请重启系统使全部更改生效。",
        (
            "已清空代理殘留、修復網路底層協定堆疊並清空 DNS 快取，請重新啟動系統使全部變更生效。",
            "Proxy leftovers cleared, network stack repaired, and DNS cache flushed. Please restart your system.",
            "プロキシ残留を削除し、ネットワーク基盤の修復と DNS キャッシュの消去を完了しました。システムを再起動してください。",
        ),
    ),
    (
        "网络重置已执行（部分子项提示：{s}），请重启系统使更改生效。",
        (
            "網路重設已執行（部分子項提示：{s}），請重新啟動系統使變更生效。",
            "Network reset executed (notes: {s}). Please restart your system.",
            "ネットワークリセットを実行しました（一部注記：{s}）。システムを再起動してください。",
        ),
    ),
    (
        "UDP 53 真实测速完成（耗时 {t}s） -> {s}",
        (
            "UDP 53 真實測速完成（耗時 {t}s） -> {s}",
            "UDP 53 speed test finished ({t}s) -> {s}",
            "UDP 53 速度計測が完了しました（所要 {t}s） -> {s}",
        ),
    ),
    (
        "已自动选中最快 DNS：【{l}】({ms}ms)，正在应用...",
        (
            "已自動選中最快 DNS：【{l}】({ms}ms)，正在套用...",
            "Auto-selected fastest DNS: [{l}] ({ms}ms). Applying...",
            "最速 DNS を自動選択しました：【{l}】({ms}ms)、適用中...",
        ),
    ),
    (
        "域名解析验证 [{d}]（DNS: {s}，耗时 {ms}ms）-> {ips}",
        (
            "網域解析驗證 [{d}]（DNS: {s}，耗時 {ms}ms）-> {ips}",
            "DNS lookup [{d}] (DNS: {s}, {ms}ms) -> {ips}",
            "ドメイン解決テスト [{d}]（DNS: {s}、{ms}ms）-> {ips}",
        ),
    ),
    (
        "域名解析验证 [{d}] 失败：{e}",
        (
            "網域解析驗證 [{d}] 失敗：{e}",
            "DNS lookup [{d}] failed: {e}",
            "ドメイン解決テスト [{d}] に失敗しました：{e}",
        ),
    ),
    (
        "请输入要验证解析的域名（例如：google.com）。",
        (
            "請輸入要驗證解析的網域（例如：google.com）。",
            "Please enter a domain to resolve (e.g. google.com).",
            "解決テストするドメインを入力してください（例：google.com）。",
        ),
    ),
    (
        "已切换目标网卡：【{a}】（IPv4: {ip}，主 DNS: {dns}）",
        (
            "已切換目標網卡：【{a}】（IPv4: {ip}，主 DNS: {dns}）",
            "Switched target adapter: [{a}] (IPv4: {ip}, Primary DNS: {dns})",
            "対象アダプターを切り替えました：【{a}】（IPv4: {ip}、プライマリ DNS: {dns}）",
        ),
    ),
    ("扩展功能与测速设置", ("擴充功能與測速設定", "Custom DNS & Speed Settings", "拡張設定・速度計測")),
    ("名称", ("名稱", "Name", "名称")),
    ("名称（如 Cloudflare）", ("名稱（如 Cloudflare）", "Name (e.g. Cloudflare)", "名称（例: Cloudflare）")),
    ("名称（可选）", ("名稱（可選）", "Name (opt)", "名称（任意）")),
    ("单条", ("單條", "Single", "単一")),
    ("批量", ("批次", "Batch", "一括")),
    ("定时自动测速选择优选", ("定時自動測速選擇優選", "Scheduled Auto-Best Speed Test", "定期自動計測・最速切替")),
    (
        "请输入有效的单条主 DNS（IPv4 地址）。",
        (
            "請輸入有效的單條主 DNS（IPv4 位址）。",
            "Please enter a valid primary DNS (IPv4 address).",
            "有効なプライマリ DNS（IPv4 アドレス）を入力してください。",
        ),
    ),
    (
        "批量框中未解析到有效的 IPv4 地址（多个 IP 请用；分隔）。",
        (
            "批次框中未解析到有效的 IPv4 位址（多個 IP 請用；分隔）。",
            "No valid IPv4 addresses found in batch input (separate with ;).",
            "一括欄から有効な IPv4 アドレスを取得できませんでした（; 区切りで入力）。",
        ),
    ),
    ("主 DNS（必填）", ("主 DNS（必填）", "Primary IPv4", "主 DNS（必須）")),
    ("备 DNS（可选）", ("備 DNS（可選）", "Secondary (opt)", "副 DNS（任意）")),
    ("添加 DNS", ("新增 DNS", "Add DNS", "DNS 追加")),
    ("添加多组 DNS", ("新增多組 DNS", "Add Custom DNS", "カスタム DNS 追加")),
    ("批量添加（用；分隔多个 IP）", ("批次新增（用；分隔多個 IP）", "Batch IPs (separate with ;)", "一括追加（; 区切りで複数 IP）")),
    ("DNS 解析诊断", ("DNS 解析診斷", "DNS Lookup", "DNS 解決診断")),
    ("域名查 A 记录，IP 测 53 端口连通性", ("網域查 A 記錄，IP 測 53 埠連通性", "Domain: A record · IP: port 53 check", "ドメインは A レコード、IP は 53 番ポートを検査")),
    (
        "定时择优：已选出最快 DNS【{l}】({ms}ms)，但当前为标准用户模式，需管理员权限才能自动切换（点击「提升为管理员」后定时择优将自动生效）。",
        (
            "定時擇優：已選出最快 DNS【{l}】({ms}ms)，但目前為標準使用者模式，需系統管理員權限才能自動切換（點擊「提升為管理員」後定時擇優將自動生效）。",
            "Auto-best: fastest DNS is [{l}] ({ms}ms), but switching requires Administrator. Click 'Run as Admin' to let the timer switch automatically.",
            "定期切替：最速 DNS は【{l}】({ms}ms) ですが、自動切替には管理者権限が必要です（「管理者に昇格」後に自動で有効になります）。",
        ),
    ),
    (
        "定时择优：当前已在使用最快 DNS【{l}】({ms}ms)，无需切换。",
        (
            "定時擇優：目前已在使用最快 DNS【{l}】({ms}ms)，無需切換。",
            "Auto-best: already using the fastest DNS [{l}] ({ms}ms). No switch needed.",
            "定期切替：既に最速 DNS【{l}】({ms}ms) を使用中のため、切替不要です。",
        ),
    ),
    ("多个域名或IP用逗号隔开", ("多個網域或IP用逗號隔開", "Domains or IPs (comma-separated)", "ドメイン/IP をカンマ区切り")),
    ("超时设置", ("逾時", "Timeout", "上限")),
    ("定时优选", ("定時優選", "Auto-Best", "定期切替")),
    ("秒", ("秒", "s", "秒")),
    ("成功", ("成功", "OK", "成功")),
    ("失败", ("失敗", "Fail", "失敗")),
    ("分", ("分", "m", "分")),
    ("测速超时", ("測速逾時", "Timeout", "タイムアウト")),
    ("毫秒", ("毫秒", "ms", "ms")),
    ("定时自动择优", ("定時自動擇優", "Auto-Best Timer", "定期最速切替")),
    ("每", ("每", "Every", "間隔")),
    ("分钟", ("分鐘", "min", "分")),
    ("下次测速", ("下次測速", "Next", "次回")),
    (
        "已批量手工添加 {n} 组 DNS（跳过重复或无效 {s} 组）。",
        (
            "已批次手工新增 {n} 組 DNS（略過重複或無效 {s} 組）。",
            "Batch added {n} custom DNS entries ({s} skipped as duplicate/invalid).",
            "{n} 件のカスタム DNS を一括追加しました（重複/無効 {s} 件をスキップ）。",
        ),
    ),
    (
        "UDP 53 可达 ({ip})",
        (
            "UDP 53 可達 ({ip})",
            "UDP 53 reachable ({ip})",
            "UDP 53 到達可能 ({ip})",
        ),
    ),
    (
        "IP {ip}:53 超时或不可达",
        (
            "IP {ip}:53 逾時或不可達",
            "IP {ip}:53 timed out or unreachable",
            "IP {ip}:53 タイムアウトまたは到達不可",
        ),
    ),
    (
        "请输入至少一个有效的 IPv4 地址（单组框或批量框）。",
        (
            "請輸入至少一個有效的 IPv4 位址（單組框或批次框）。",
            "Please enter at least one valid IPv4 address (single or batch input).",
            "有効な IPv4 アドレスを 1 つ以上入力してください（単一または一括欄）。",
        ),
    ),
    ("导出", ("匯出", "Export", "エクスポート")),
    ("清空", ("清空", "Clear", "クリア")),
    ("关闭", ("關閉", "Close", "閉じる")),
    ("导出执行结果日志", ("匯出執行結果日誌", "Export Execution Log", "実行ログをエクスポート")),
    ("文本文件 (*.txt)", ("文字檔案 (*.txt)", "Text Files (*.txt)", "テキスト ファイル (*.txt)")),
    ("所有文件 (*.*)", ("所有檔案 (*.*)", "All Files (*.*)", "すべてのファイル (*.*)")),
    (
        "已手工添加 DNS 项：【{n}】（主 {p} / 备 {s}）。",
        (
            "已手工新增 DNS 項：【{n}】（主 {p} / 備 {s}）。",
            "Added custom DNS: [{n}] (Primary {p} / Secondary {s}).",
            "カスタム DNS を追加しました：【{n}】（主 {p} / 副 {s}）。",
        ),
    ),
    (
        "列表中已存在相同的 DNS（主 {p} / 备 {s}），无需重复添加。",
        (
            "清單中已存在相同的 DNS（主 {p} / 備 {s}），無需重複新增。",
            "Duplicate DNS already exists ({p} / {s}).",
            "同じ DNS（主 {p} / 副 {s}）は既に一覧に存在します。",
        ),
    ),
    (
        "定时自动择优已触发：正在通过 UDP 53 测速并自动选择最快 DNS...",
        (
            "定時自動擇優已觸發：正在透過 UDP 53 測速並自動選擇最快 DNS...",
            "Auto-best timer triggered: benchmarking DNS via UDP 53...",
            "定期最速切替が開始されました：UDP 53 で速度計測中...",
        ),
    ),
    (
        "已导出执行结果日志到：{p}",
        (
            "已匯出執行結果日誌到：{p}",
            "Execution log exported to: {p}",
            "実行ログをエクスポートしました：{p}",
        ),
    ),
    (
        "导出执行结果日志失败：{e}",
        (
            "匯出執行結果日誌失敗：{e}",
            "Failed to export execution log: {e}",
            "実行ログのエクスポートに失敗しました：{e}",
        ),
    ),
    ("已开启", ("已開啟", "ON", "オン")),
    ("已关闭", ("已關閉", "OFF", "オフ")),
    ("网卡 IPv6：开启", ("網卡 IPv6：開啟", "Adapter IPv6: ON", "アダプター IPv6：オン")),
    ("网卡 IPv6：关闭", ("網卡 IPv6：關閉", "Adapter IPv6: OFF", "アダプター IPv6：オフ")),
    ("网卡 IPv6：已开启", ("網卡 IPv6：已開啟", "Adapter IPv6: ON", "アダプター IPv6：オン")),
    ("网卡 IPv6：已关闭", ("網卡 IPv6：已關閉", "Adapter IPv6: OFF", "アダプター IPv6：オフ")),
    ("未启用（开启后可用）", ("未啟用（開啟後可用）", "Disabled (enable first)", "無効（有効化が必要）")),
    ("未启用", ("未啟用", "Disabled", "無効")),
    (
        "定时择优需要管理员权限才能自动修改网卡 DNS，请先点击右上角「提升为管理员」后再启用。",
        (
            "定時擇優需要管理員權限才能自動修改網卡 DNS，請先點擊右上角「提升為管理員」後再啟用。",
            "Auto-Best timer requires Administrator rights to switch adapter DNS automatically. Please click 'Run as Admin' at the top right first.",
            "定期切替で DNS を自動変更するには管理者権限が必要です。右上の「管理者に昇格」をクリックしてから有効にしてください。",
        ),
    ),
    ("已开启网卡 IPv6", ("已開啟網卡 IPv6", "Adapter IPv6 Enabled", "アダプター IPv6 を有効化しました")),
    ("已关闭网卡 IPv6", ("已關閉網卡 IPv6", "Adapter IPv6 Disabled", "アダプター IPv6 を無効化しました")),
    ("开启网卡 IPv6 失败", ("開啟網卡 IPv6 失敗", "Failed to Enable Adapter IPv6", "アダプター IPv6 の有効化に失敗")),
    ("关闭网卡 IPv6 失败", ("關閉網卡 IPv6 失敗", "Failed to Disable Adapter IPv6", "アダプター IPv6 の無効化に失敗")),
    ("导入列表", ("匯入清單", "Import List", "リスト読込")),
];
