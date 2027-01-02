# 各平台的測試涵蓋

這份文件說明三個桌面平台的測試數量為什麼不同、Android 在模擬器上測試了什麼，以及每一條安全不變量在哪些平台上有自動化測試。資料取自 GitHub Actions 的日誌，逐一比對測試名稱；執行編號列在下面。

這裡只談自動化測試。除了註明的幾項，它們都使用模擬的剪貼簿，不能證明真實的剪貼簿可用；實機結果在 `docs/VERIFY.md` 與 README 的驗證狀態表。

## 數量

CI 執行編號 53341083402（commit `a13a7a0`，0.3.0），「Tests」步驟：

| 平台 | 執行 | 預設忽略 | 合計 |
| --- | --- | --- | --- |
| macOS | 693 | 18 | 711 |
| Linux | 689 | 27 | 716 |
| Windows | 649 | 20 | 669 |

三個平台合起來有 729 項不同的測試，661 項在每個平台都存在，其餘 68 項如下。

**沒有任何測試連到真正的 GitHub。** 查詢新版本的測試使用本機的假伺服器，它的位址只能由測試程式指定，不是使用者可以設定的選項。

## 沒有在三個平台都執行的測試

### 只在 macOS（5 項）

| 測試 | 原因 |
| --- | --- |
| `macos::tests::markers_win_over_text` | 測試 macOS 後端，其他平台不編譯這個模組 |
| `macos::tests::the_types_are_those_appkit_uses` | 同上。包含原本只比對文字型別的那一項 |
| `macos::tests::an_image_only_counts_without_a_text_or_a_file`、`macos::tests::a_converted_image_looks_the_same` | 同上 |
| `notify::macos::tests::invariant_s19_applescript_gets_the_texts_unchanged` | 執行 macOS 的 `osascript`，只讓它傳回參數，不顯示通知 |

### 只在 Linux（10 項）

| 測試 | 原因 |
| --- | --- |
| `a_text_whose_formats_stay_hidden_is_unchecked` | 只有 X11 會發生。在 CI 的「Real clipboard」步驟執行 |
| `a_password_stays_sensitive_after_its_program_has_ended` | GNOME 會在程式結束後保留它的文字。在 CI 的「Real clipboard」步驟與 `Desktops` 執行 |
| `login_1_without_any_extension` 到 `login_6_after_the_update`（6 項） | 更新 GNOME 擴充套件的過程，需要真正的 GNOME Shell。每一項是同一個測試用使用者的一次登入，在 CI 的 `Desktops` 以暫存的家目錄執行 |
| `linux::tests::a_text_goes_before_an_image_and_files_are_neither` | 依格式的名稱判斷，只有 Linux 的後端使用 |
| `notify::desktop::tests::a_notice_travels_over_the_session_bus` | 需要真正的 D-Bus。在 CI 的「Notifications」步驟執行 |

### 只在 Windows（8 項）

| 測試 | 原因 |
| --- | --- |
| `a_change_is_reported_before_what_was_asked_for_after_it` | 測試 Windows 後端如何等待其他程式複製完。在 CI 的「Real clipboard」步驟執行 |
| `a_program_that_copies_in_two_steps_is_not_disturbed` | 同上 |
| `invariant_s8_key_file_is_private_on_windows` | 檢查 Windows 的存取控制清單 |
| `line_breaks_become_those_of_windows_and_back` | 只有 Windows 後端轉換換行。在 CI 的「Real clipboard」步驟執行；轉換本身的 4 項測試在三個平台都執行 |
| `platform::windows::access::tests::the_system_and_administrators_are_no_other_people` | 檢查 Windows 的存取控制清單 |
| `platform::windows::tests::a_connection_to_the_previous_daemon_delays_the_next_one_only_briefly` | 測試 Windows 專用的程式碼：named pipe |
| `platform::windows::tests::invariant_s11_control_pipe_is_private` | 同上 |
| `platform::windows::tests::the_own_user_can_connect_and_nobody_can_take_the_name` | 同上 |

### 在 macOS 與 Linux，不在 Windows（45 項）

| 測試 | 原因 |
| --- | --- |
| `extension::files::tests` 的 9 項 | 磁碟上的 GNOME 擴充套件：先使用哪一份、哪一份不得移除。使用暫存目錄；符號連結在 Windows 上需要特別的權限 |
| `extension::shell::tests` 的 8 項 | 判斷情況、啟用與登出。以 Unix socket 代替 D-Bus 的匯流排 |
| `gnome::tests::a_newer_copy_replaces_a_missed_write` | GNOME 後端只用於 Linux。測試以 Unix socket 代替 D-Bus 的匯流排，所以在 macOS 上也能執行，在 Windows 上不能 |
| `gnome::tests::a_silent_extension_degrades_the_backend_until_it_is_back` | 同上 |
| `gnome::tests::an_older_extension_still_takes_texts` | 同上 |
| `gnome::tests::images_are_checked_before_they_are_reported` | 同上 |
| `gnome::tests::changes_arrive_in_order_with_their_sensitivity` | 同上 |
| `gnome::tests::invariant_s10_calls_from_others_are_refused` | 同上 |
| `gnome::tests::invariant_s10_only_the_shell_passes_the_caller_check` | 同上 |
| `gnome::tests::invariant_s10_the_extension_offers_nothing_but_writing` | 同上 |
| `gnome::tests::invariant_s10_the_service_has_no_method_to_read_the_clipboard` | 同上 |
| `gnome::tests::invariant_s17_a_text_read_before_the_end_of_a_pause_is_dropped` | 同上 |
| `gnome::tests::invariant_s7_calls_with_unexpected_arguments_are_errors` | 同上 |
| `gnome::tests::invariant_s28_an_image_is_there_once_the_extension_says_so` | 同上 |
| `gnome::tests::the_extension_tells_its_version_in_its_description` | 同上 |
| `a_daemon_full_of_images_stays_small`、`image_source` | 量測記憶體的方法只適用於 Unix。後者是前者啟動的另一個行程 |
| `interrupting_pair_start_voids_the_code` | 以 `kill` 送出 `SIGINT` 模擬 Ctrl-C，Windows 沒有這種訊號 |
| `invariant_s8_key_file_is_private` | 檢查檔案權限 0600，Windows 沒有這種權限；Windows 有對應的另一項 |
| `notify::desktop::tests::invariant_s19_the_desktop_gets_names_as_plain_text` | Linux 的通知，以 Unix socket 代替 D-Bus 的匯流排，在 macOS 上也能執行 |
| `platform::unix::tests::a_directory_can_be_synced` | 測試 Unix 專用的程式碼 |
| `platform::unix::tests::a_socket_left_behind_is_replaced` | 同上 |
| `platform::unix::tests::invariant_s11_control_socket_is_private` | 同上 |
| `reports::tests::invariant_s17_a_text_that_arrives_late_is_not_reported` | GNOME 與 data-control 後端共用的程式，只在 Unix 上編譯 |
| `reports::tests::invariant_s28_what_our_image_has_replaced_is_not_reported` | 同上 |
| `worker::tests::a_failed_write_shows_in_the_status_until_one_succeeds` | `worker` 是 macOS 與 Linux 後端共用的執行緒，Windows 後端有自己的一套，不使用它 |
| `worker::tests::a_platform_that_does_not_open_is_an_error` | 同上 |
| `worker::tests::changes_are_reported_but_the_initial_content_is_not` | 同上 |
| `worker::tests::invariant_s17_a_change_during_the_last_check_is_not_reported_later` | 同上 |
| `worker::tests::settling_reports_first_and_does_not_wait_for_the_next_check` | 同上 |

由此可見 Windows 上的缺口：在 `rclinc pair start` 按 Ctrl-C 的行為，以及傳送圖片時 daemon 的記憶體用量，都沒有測試。

### 預設忽略的測試

| 測試 | 原因 | 在哪裡執行過 |
| --- | --- | --- |
| `a_written_text_is_reported_back`、`a_text_marked_by_another_program_is_sensitive`、`a_text_without_a_mark_is_not_sensitive` | 會覆蓋真實的剪貼簿 | 三個平台的 CI，每次推送都執行（「Real clipboard」步驟）。Linux 上是 Xvfb 裡的 X11 後端，另外在 `Desktops` 的 Sway 與 GNOME 上執行 |
| `invariant_s28_our_own_image_is_not_reported_but_that_of_others_is`、`images_come_from_other_programs_and_reach_them`、`a_text_goes_before_an_image_and_files_are_neither`、`sensitive_and_large_images_are_not_read`、`images_of_many_megabytes_arrive_as_they_are` | 同上 | 同上，另有一台 Intel 的 Mac |
| `a_password_stays_sensitive_after_its_program_has_ended` | 同上，只在 Linux | Linux 的 CI，以及 `Desktops` 的 Sway 與 GNOME |
| `image_source` | 不是測試，而是 `a_daemon_full_of_images_stays_small` 的另一個行程 | macOS 與 Linux 的 CI，由那項測試啟動 |
| `invariant_s28_it_is_known_when_our_own_image_is_there` | 會覆蓋真實的剪貼簿 | 同第一列 |
| `images_pass_by_an_older_version_without_disturbing_it`、`images_go_to_and_from_an_older_version_that_knows_them` | 需要已發佈的舊版程式 | Linux 的 CI 與開發機（macOS），由 `scripts/interop.sh` 執行。開發機上，後者的舊版不使用剪貼簿 |
| `login_1_without_any_extension` 到 `login_6_after_the_update` | 會安裝、啟用與移除擴充套件 | `Desktops` 的 GNOME，由 `scripts/on-desktop.sh gnome-logins` 執行 |
| `a_text_whose_formats_stay_hidden_is_unchecked` | 同上，只有 X11 會發生 | Linux 的 CI |
| `a_program_that_copies_in_two_steps_is_not_disturbed`、`a_change_is_reported_before_what_was_asked_for_after_it`、`line_breaks_become_those_of_windows_and_back` | 同上，只在 Windows | Windows 的 CI，以及 Windows 11 ARM64 虛擬機（模擬執行 x64 版，不是實體電腦） |
| `the_service_starts_and_stops_the_daemon` | 會改變這台電腦登入時啟動的程式 | 三個平台的 CI，每次推送都執行（「Real service」步驟） |
| `notify::desktop::tests::a_notice_travels_over_the_session_bus` | 會取代桌面接收通知 | Linux 的 CI，在獨立的 D-Bus 上（「Notifications」步驟） |
| `a_wrong_address_can_be_corrected`、`a_wrong_address_does_not_keep_a_device_from_being_found` | 各要一分多鐘 | 開發機（macOS） |
| 圖形介面的 `the_interface_finds_other_devices_right_after_the_start` | 需要 multicast | 開發機（macOS），以 `scripts/check-multicast.sh` 執行。CI 的日誌也顯示 `ok`，但那裡只印出「skipped」就結束，沒有測試任何東西 |
| `devices_find_each_other_through_mdns`、`a_code_is_enough_to_find_the_right_device`、`three_devices_from_pairing_to_revocation` | 需要 multicast | 第二階段在開發機（macOS）以 `scripts/check-multicast.sh` 執行過。沒有在 Linux 與 Windows 上執行過 |

GNOME 與 data-control 後端在獨立的 workflow `.github/workflows/desktops.yml` 執行，每次推送都跑：真正的 GNOME Shell 46 與 Sway，兩者都沒有螢幕。擴充套件是安裝到 GNOME Shell 裡的那一份。沒有真人看過畫面，也沒有其他 Wayland 桌面。

### 圖形介面

圖形介面與 Android 的 app 是獨立的工作區，測試不在上面的數字內。三個平台的 CI 在每次推送都以 `scripts/check-gui.sh` 執行它們：電腦的圖形介面如下，app 的 42 項見「Android」。另有 2 項只在 CI 執行，1 項需要 multicast，只在開發機執行（見上表）：

| 測試 | 內容 |
| --- | --- |
| `tests/driver.rs`（14 項） | 以 Tauri 的模擬環境執行整個程式，只是沒有網頁。包含以假伺服器查詢新版本，以及「只在區域網路使用」時不查詢。其中 6 項使用真正的 `rclinc`：由圖形介面啟動 daemon、圖形介面失敗時不留下 daemon、把使用中的電腦連接到其他裝置（正常流程、錯誤的配對碼之後再試、途中結束程式），以及清除三台裝置的最近複製，其中一台離線 |
| `tests/security.rs`（7 項） | S20 到 S22 與 S29 中不需要視窗就能檢查的部分 |
| `tests/instance.rs` 與程式內的測試（10 項） | 第二次開啟時叫出原本的視窗、兩個版本不同時請原本的結束、由安裝程式結束開著的視窗、暫存位置的判斷、通知的文字、固定的下載網址 |
| `tests/window.rs`（5 項） | 自我測試不使用預設的資料目錄。另外 4 項預設忽略（「needs a screen」），Linux 上使用虛擬螢幕：在真正的視窗中顯示每個畫面的兩種語言，讀回文字比對；以兩個真正的程式測試相同版本、不同版本，以及第一個不回應的情況 |
| `the_switch_in_the_settings_changes_what_starts_at_login`、`the_switch_from_another_copy_keeps_this_device` | 會改變這台電腦登入時啟動的程式，只在三個平台的 CI 執行（「Real service」步驟） |

### Android

**沒有任何項目在實體手機上執行過。** 分成三層：

| 層 | 在哪裡執行 | 內容 |
| --- | --- | --- |
| Rust 的 42 項 | 三個桌面平台的 CI，每次推送 | `crates/rclinc-mobile`：剪貼簿的規則、傳送的結果、以兩個真正的節點執行整個 app（12 項），以及 manifest、備份規則與權限的靜態檢查（10 項）。系統的部分是替身 |
| Kotlin 的 9 項 | Linux 的 CI 與開發機 | `scripts/check-android.sh`：沒有 Android 也能執行的部分。同一個腳本還檢查 APK 的版本與合併後的 manifest |
| 模擬器的 27 組 | GitHub 的 Linux 機器，Android 14、15 與 17，每次推送 | `scripts/test-android.sh`，內容見下表。對方是同一台機器上的 `rclinc`，以位址連接 |

| 模擬器的測試 | 確認什麼 |
| --- | --- |
| `screens`、`layout` | 每個畫面在六種大小、兩種語言，以及最大的字時，沒有東西超出視窗 |
| `welcome`、`offline`、`early` | 第一次開啟；沒有網路時開啟；設定完成之前分享 |
| `pair`、`scan`、`camera` | 以位址與 QR code 配對；同意之前不連接；拒絕相機之後仍然可以配對。模擬器的相機拍不到真正的 QR code，所以圖片是直接交給讀取的程式 |
| `reconnect`、`metered` | 飛航模式之後恢復連線，並收到期間的文字；計費的網路不自動下載圖片 |
| `receive`、`stay`、`ignored`、`return` | 收到文字；保持連線，並把 Android 15 對其他服務的時間限制設為三秒；系統忽略背景寫入時改用通知；系統結束行程之後 |
| `share`、`button`、`tile`、`private` | 四種傳送的方式，以及標記為私密的內容 |
| `image`、`send_image`、`large_image` | 收送圖片，以及詢問過大的圖片 |
| `secure`、`backup`、`key`、`check` | 擷取不到畫面；備份不含金鑰；金鑰遺失；「檢查」頁的報告不含名稱與位址 |
| `local_network` | 區域網路的權限，只有 Android 17 會詢問 |
| `download` | 只能開啟下載的頁面 |

模擬器不能證明：區域網路探索、背景寫入在某一款手機上是否有效、廠商的省電管理、真正的相機，以及行動網路。這些在 `docs/VERIFY.md` 的 Android 部分。

### 與舊版互通

`scripts/interop.sh` 建置一個已發佈的版本，讓它與目前的程式配對、互傳文字、清除與撤銷，兩個角色各一次。最後是兩台目前的版本加上一台舊版：圖片只在新版之間傳遞，文字到達每一台，沒有任何一台回報協定違規。對象是認得圖片的版本時，最後改為讓圖片在兩個版本之間雙向傳遞。CI 只在 Linux 上執行，對象是 `v0.1.1`、`v0.2.0` 與 `v0.2.1`。

### Homebrew 與介紹頁

- Homebrew formula 由 `scripts/test-formula.sh` 在 macOS 的 CI 測試，只在 formula 或它的腳本改變時執行。它照使用者的方式從 GitHub 加入 tap 並安裝正式版，另外以該 commit 的原始碼試裝一次。formula 沒有指向正式版時，前者顯示為 skipped。
- `scripts/check-site.py` 檢查 `site/`，由 `scripts/test-scripts.sh` 在 macOS 與 Linux 的 CI 執行，並確認它找得出 11 種錯誤。

### 安裝檔

安裝檔由 `scripts/test-package-gui.sh` 測試，只在 CI 執行：

| 安裝檔 | 做了什麼 |
| --- | --- |
| macOS（兩種架構） | 掛載映像檔、複製應用程式、檢查簽章的狀態、執行 `rclinc --version` 與自我測試 |
| Linux 的 `.deb` 與 AppImage | 安裝、執行 `rclinc --version` 與自我測試、移除 |
| Windows | 安裝、執行 `rclinc --version` 與自我測試、在服務與視窗執行時重新安裝、先移除舊版的更新、移除、依使用者的選擇刪除資料，以及不影響另一份 rclinc 的服務 |

這些測試都沒有看到真正的桌面：圖示、通知、系統的詢問視窗與安裝程式的畫面不在其中。

另外，`scripts/check-extension.sh` 的 27 項 GNOME 擴充套件測試使用 Node.js，不在上面的數字內，在 Linux CI 上執行。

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
| S11 | 控制通道只限同一個使用者 | 有 | 有 | 有 | Unix 檢查 socket 與目錄的權限；Windows 檢查 named pipe 的存取控制清單。Windows 另外在虛擬機中以第二個帳號實測過，macOS 與 Linux 沒有。訂閱使用同一個通道，另有一項測試 |
| S12 | 竄改的成員紀錄整筆丟棄 | 有 | 有 | 有 | |
| S13 | 盡力把文字所在的記憶體歸零 | 沒有 | 沒有 | 沒有 | 規格指定以程式碼審查確認 |
| S14 | 時間戳不重複使用，先儲存再送出 | 有 | 有 | 有 | |
| S15 | 被撤銷裝置的項目消失而且不再接受 | 有 | 有 | 有 | |
| S16 | 暫停與同步方向不影響紀錄、撤銷與清除的處理和轉送 | 有 | 有 | 有 | |
| S17 | 暫停或 `receive-only` 時，本機剪貼簿的內容不進歷史也不送出 | 有 | 有 | 有 | 各後端交接時機的測試只在 macOS 與 Linux，Windows 後端沒有這類延遲讀取 |
| S18 | 通知、`doctor` 與 `service` 的輸出不含剪貼簿內容 | 有 | 有 | 有 | 通知由替身收集，圖形介面的通知也是，包含關於新版本與版本不同的通知。`service` 只執行 `status` 與 `--dry-run`。`reset` 也包含在內 |
| S19 | 其他裝置的字串不會被當成指令、腳本或終端機控制碼 | 有 | 有 | 有 | macOS 另外以真正的 AppleScript 確認參數原樣傳遞；Linux 通知的部分在 macOS 與 Linux 測試。圖形介面顯示的名稱與文字不含控制字元 |
| S20 | 圖形介面不解讀外來的文字 | 有 | 有 | 有 | 檢查網頁的原始碼與內容安全政策，並在真正的視窗中顯示含有標記的文字 |
| S21 | 圖形介面不保存剪貼簿內容 | 有 | 有 | 有 | 自我測試之後搜尋整個資料目錄與網頁元件的目錄。更新提醒的檔案只有時間與版本號，另有一項測試 |
| S22 | 網頁只能使用列出的指令 | 有 | 有 | 有 | 以 Tauri 的模擬環境確認其他指令被拒絕。移除、啟用擴充套件與登出都不能指定對象，另有一項測試 |
| S23 | 身分檔與狀態檔不一致時不啟動，也不改動檔案 | 有 | 有 | 有 | 三種情況各有測試，並比對整個目錄 |
| S24 | 查詢新版本的回應不受信任 | 有 | 有 | 有 | 以本機的假伺服器回傳惡意內容、過大的回應與重新導向 |
| S25 | 查詢新版本的請求不含可以識別的資料 | 有 | 有 | 有 | 逐行比對假伺服器收到的完整請求 |
| S26 | 圖片、縮圖與指紋不寫入磁碟或日誌 | 有 | 有 | 有 | 搜尋資料目錄與最詳細的日誌；圖形介面的目錄由自我測試之後搜尋。D-Bus 上的傳遞不經過檔案，以程式碼審查確認 |
| S27 | 其他裝置的圖片通過檢查之前不寫入，也不解開 | 有 | 有 | 有 | |
| S28 | 自己寫入的圖片不成為新項目 | 有 | 有 | 有 | 包含真正的剪貼簿：macOS、Windows、X11、Sway、GNOME；Android 在模擬器上把收到的圖片再傳送一次 |
| S29 | 圖形介面的網頁只收到縮圖 | 有 | 有 | 有 | 檢查控制通道的回應，以及網頁的指令 |
| S30 | 對第 1 版的連線送出相同的位元組，而且沒有圖片 | 有 | 有 | 有 | 與真正的 0.1.1 一起執行的部分只在 Linux |
| S31 | 第 2 版的裝置歷史相同 | 有 | 有 | 有 | 屬性測試，包含混合兩種版本的群組 |

### 只與 Android 有關的

「單元測試」在三個桌面平台上執行，系統的部分是替身。「模擬器」是 Android 14、15 與 17，不是實體手機。

| 編號 | 內容 | 單元測試 | 模擬器 | 說明 |
| --- | --- | --- | --- | --- |
| S32 | 金鑰以系統的 Keystore 加密，也不在備份中 | 有 | 有 | 靜態檢查備份的規則；在模擬器上嘗試備份，以及刪除 Keystore 中的金鑰 |
| S33 | 系統不擷取含有剪貼簿內容的畫面 | 有 | 有 | 單元測試只檢查程式碼；在模擬器上擷取畫面與最近使用的 app |
| S34 | 通知、日誌與傳送的結果不含複製的內容 | 有 | 有 | 在模擬器上每一種收送之後，以標記搜尋系統的日誌、通知與 app 的所有檔案 |
| S35 | 其他 app 只能使用三個入口，而且得不到任何東西 | 有 | 有 | 檢查原始的與 APK 中合併後的 manifest；在模擬器上由另一個 app 嘗試先前的與任意的圖片位址 |
| S36 | 掃描到的內容在使用者同意之前不會使用，位址也不保存 | 有 | 有 | 以兩個真正的節點配對後搜尋資料目錄，重新啟動後再確認一次 |
| S37 | 圖片不寫入儲存空間 | 沒有 | 有 | 收送圖片之後，以圖片中的標記搜尋 app 的所有檔案 |
