# 各平台的測試涵蓋

這份文件說明三個平台的測試數量為什麼不同，以及每一條安全不變量在哪些平台上有自動化測試。資料取自 GitHub Actions 的日誌，逐一比對測試名稱；執行編號列在下面。

這裡只談自動化測試。除了註明的幾項，它們都使用模擬的剪貼簿，不能證明真實的剪貼簿可用；實機結果在 `docs/VERIFY.md` 與 README 的驗證狀態表。

## 數量

| 平台 | 執行 | 預設忽略 | 合計 |
| --- | --- | --- | --- |
| macOS | 189 | 4 | 193 |
| Linux | 187 | 4 | 191 |
| Windows | 171 | 4 | 175 |

三個平台合起來有 193 項不同的測試，175 項在每個平台都存在，其中 171 項執行、4 項預設忽略。其餘 18 項如下。macOS 比 Linux 多 2 項，Linux 比 Windows 多 16 項。

## 沒有在三個平台都執行的測試

### 只在 macOS（2 項）

| 測試 | 原因 |
| --- | --- |
| `macos::tests::markers_win_over_text` | 測試 macOS 後端，其他平台不編譯這個模組 |
| `macos::tests::the_text_type_is_the_one_appkit_uses` | 同上，並且用到 AppKit |

### 在 macOS 與 Linux，不在 Windows（16 項）

| 測試 | 原因 |
| --- | --- |
| `gnome::tests::a_newer_copy_replaces_a_missed_write` | GNOME 後端只用於 Linux。測試以 Unix socket 代替 D-Bus 的匯流排，所以在 macOS 上也能執行，在 Windows 上不能 |
| `gnome::tests::a_silent_extension_degrades_the_backend_until_it_is_back` | 同上 |
| `gnome::tests::changes_arrive_in_order_with_their_sensitivity` | 同上 |
| `gnome::tests::invariant_s7_calls_with_unexpected_arguments_are_errors` | 同上 |
| `gnome::tests::invariant_s10_calls_from_others_are_refused` | 同上 |
| `gnome::tests::invariant_s10_only_the_shell_passes_the_caller_check` | 同上 |
| `gnome::tests::invariant_s10_the_extension_offers_nothing_but_writing` | 同上 |
| `gnome::tests::invariant_s10_the_service_has_no_method_to_read_the_clipboard` | 同上 |
| `worker::tests::a_failed_write_shows_in_the_status_until_one_succeeds` | `worker` 是 macOS 與 Linux 後端共用的執行緒，Windows 後端有自己的一套，不使用它 |
| `worker::tests::a_platform_that_does_not_open_is_an_error` | 同上 |
| `worker::tests::changes_are_reported_but_the_initial_content_is_not` | 同上 |
| `platform::unix::tests::a_directory_can_be_synced` | 測試 Unix 專用的程式碼 |
| `platform::unix::tests::a_socket_left_behind_is_replaced` | 測試 Unix socket；Windows 使用 named pipe |
| `platform::unix::tests::invariant_s11_control_socket_is_private` | 檢查 Unix socket 的權限；Windows 使用 named pipe |
| `invariant_s8_key_file_is_private` | 檢查檔案權限 0600，Windows 沒有這種權限 |
| `interrupting_pair_start_voids_the_code` | 以 `kill` 送出 `SIGINT` 模擬 Ctrl-C，Windows 沒有這種訊號 |

由此可見 Windows 上的缺口：在 `rclinc pair start` 按 Ctrl-C 的行為沒有測試。

### 預設忽略的測試

| 測試 | 原因 | 在哪裡執行過 |
| --- | --- | --- |
| `a_written_text_is_reported_back`、`a_text_marked_by_another_program_is_sensitive`、`a_text_without_a_mark_is_not_sensitive` | 會覆蓋真實的剪貼簿 | 三個平台的 CI，每次推送都執行（「Real clipboard」步驟）。Linux 上是 Xvfb 裡的 X11 後端 |
| `a_text_whose_formats_stay_hidden_is_unchecked` | 同上，只有 X11 會發生 | Linux 的 CI |
| `a_wrong_address_can_be_corrected`、`a_wrong_address_does_not_keep_a_device_from_being_found` | 各要一分多鐘 | 開發機（macOS） |
| `devices_find_each_other_through_mdns`、`a_code_is_enough_to_find_the_right_device`、`three_devices_from_pairing_to_revocation` | 需要 multicast | 第二階段在開發機（macOS）以 `scripts/check-multicast.sh` 執行過。沒有在 Linux 與 Windows 上執行過 |

GNOME 與 data-control 後端沒有在任何 CI 上對真實的剪貼簿執行過。

另外，`scripts/check-extension.sh` 的 12 項 GNOME 擴充套件測試使用 Node.js，不在上面的數字內，在 Linux CI 上執行。

## 安全不變量

「有」表示這個平台上至少有一項自動化測試，而且在 CI 上通過。

| 編號 | 內容 | macOS | Linux | Windows | 說明 |
| --- | --- | --- | --- | --- | --- |
| S1 | 剪貼簿內容不寫入磁碟 | 有 | 有 | 有 | |
| S2 | 剪貼簿內容不寫入日誌 | 有 | 有 | 有 | |
| S3 | 成員檢查之前不處理訊息 | 有 | 有 | 有 | |
| S4 | 被撤銷的裝置不會再成為成員 | 有 | 有 | 有 | |
| S5 | 敏感內容不進歷史也不送出 | 有 | 有 | 有 | 由模擬後端直接指定「敏感」。各平台能不能認出標記，由上面的真實剪貼簿測試另外確認 |
| S6 | 超過上限的內容在讀取前就拒絕 | 有 | 有 | 有 | |
| S7 | 外部輸入不造成 panic | 有 | 有 | 有 | D-Bus 的部分只在 macOS 與 Linux 測試；Windows 不使用 D-Bus |
| S8 | 私鑰受到保護 | 有 | 有 | 有 | Unix 檢查檔案權限 0600；Windows 檢查存取控制清單只有目前的使用者 |
| S9 | 配對視窗與短碼 | 有 | 有 | 有 | |
| S10 | D-Bus 介面不能讀取剪貼簿 | 有 | 有 | 不適用 | 只用於 GNOME。以點對點連線測試，不是真實的 session bus |
| S11 | 控制通道只限同一個使用者 | 有 | 有 | 有 | Unix 檢查 socket 與目錄的權限；Windows 檢查 named pipe 的存取控制清單。都沒有以第二個帳號實測 |
| S12 | 竄改的成員紀錄整筆丟棄 | 有 | 有 | 有 | |
| S13 | 盡力把文字所在的記憶體歸零 | 沒有 | 沒有 | 沒有 | 規格指定以程式碼審查確認 |
| S14 | 時間戳不重複使用，先儲存再送出 | 有 | 有 | 有 | |
| S15 | 被撤銷裝置的項目消失而且不再接受 | 有 | 有 | 有 | |
| S16 | 暫停與同步方向不影響紀錄、撤銷與清除的處理和轉送 | 有 | 有 | 有 | |
| S17 | 暫停或 `receive-only` 時，本機剪貼簿的內容不進歷史也不送出 | 有 | 有 | 有 | 各後端交接時機的測試只在 macOS 與 Linux，Windows 後端沒有這類延遲讀取 |
