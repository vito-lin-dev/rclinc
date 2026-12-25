# rclinc 第四階段報告

日期：2026-12-25。分支：`phase-4`，接在 `main` 的 `cdf7c3c` 之後。

本報告只寫實際執行過並看到結果的事。沒有執行過的都列在第 10 節。執行編號都是 GitHub Actions 的 run ID。

## 1. 總覽

R0 到 R7 的內容全部完成，沒有卡住的項目。**寫這份報告時，R6 有一項驗收條件還沒有結果：兩個 macOS 執行檔在 CI 上的建置。** GitHub 沒有分配到機器，工作被取消，一個步驟都沒有執行。推送這份報告會再觸發一次，結果請看 GitHub。

`main` 在這個階段開始之後沒有變動。沒有 force push，沒有推送標籤，沒有建立 pull request 或 release。

| 階段目標 | 是否達成 |
| --- | --- |
| 1. 每個平台都有不需要自己寫設定檔的安裝方式，一個指令設定登入時自動啟動，包含 Windows | 程式與說明都完成。`cargo install` 執行過；Homebrew 與下載檔要等第一次發佈，沒有人裝過。自動啟動在三個平台的 CI 上實際設定、替換並移除過，登出再登入沒有驗證過 |
| 2. 任何舊版的 `state` 檔都能正確轉換，遇到較新的格式時拒絕啟動 | 達成。以第一、二、三階段的程式實際寫出的檔案測試 |
| 3. 在終端機用可搜尋的選單挑出歷史中的一筆 | 達成。只在模擬終端機操作過 |
| 4. 裝置加入、被撤銷、配對失敗時收到桌面通知 | 達成，以自動化測試確認。沒有人看過真正顯示的通知。Windows 依規格不支援 |
| 5. 一個指令檢查常見的問題，並產生可以公開的診斷輸出 | 達成，以自動化測試確認。公開之前仍請看過一次 |

R5 推送之後，請一個子代理獨立審查了整個階段的程式碼。它找到 9 個問題，全部確認屬實並已修正：

- **`service install` 失敗時會留下一半的設定，而且之後移除不掉。** 發生在 Linux 上沒有圖形登入階段的環境，例如 `su` 之後。
- **`doctor --redact` 會從設定錯誤中洩漏 IP 位址、relay 主機與名稱。** 解析器的錯誤訊息會引用設定檔的內容。現在只顯示第幾行第幾欄。
- **Windows 上，移除服務之後 daemon 可能在幾秒後又被啟動。** 也可能在 `--replace` 之後留下兩個啟動程式。
- **Windows 上沒有辦法打包執行檔。** 換行字元不同，讀不到版本號。這會讓每一次發佈都失敗。推送 R6 之前就修正了。
- `service install --replace` 會先移除舊的服務，才發現新的裝不起來，而且沒有說明舊的已經不在。
- 服務指令沒有檢查目前的服務屬於哪一個資料目錄，可能停錯 daemon。
- Windows 上，從備份還原的私鑰檔會被 `doctor` 誤判為「別人可以讀取」，並建議撤銷裝置。
- `doctor` 顯示的是設定檔的內容，不是執行中的 daemon 實際使用的設定。
- `INSTALL.md` 的退回步驟沒有提醒時鐘會倒退。

## 2. 里程碑狀態

| 里程碑 | 狀態 | 本機標籤 | commit | 最後一次 CI | Linux | Windows | macOS | 備註 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| R0 分支與基準 | 完成 | `r0-baseline` | `4d953ba` | 51763031457 | 通過 | 通過 | 通過 | `main` 本身的 51762018480：Linux 與 Windows 通過，macOS **被取消**，沒有執行 |
| R1 版本與狀態檔 | 完成 | `r1-versions` | `0498388` | 51763831061 | 通過 | **失敗** | **被取消** | 測試的輔助函式讀取了被鎖住的檔案。修正在 R2 的第一個 commit |
| R2 自動啟動 | 完成 | `r2-service` | `bfaa28e` | 51766336362 | 通過 | 通過 | 通過 | 第一次（51765285501）Windows 失敗、macOS 被取消。涵蓋 R1 的全部內容 |
| R3 歷史選單 | 完成 | `r3-pick` | `f6a0c43` | 51767171769 | 通過 | 通過 | 通過 | |
| R4 桌面通知 | 完成 | `r4-notify` | `c0861c3` | 51767996773 | 通過 | 通過 | 通過 | |
| R5 診斷 | 完成 | `r5-doctor` | `61156e7` | 51770627989 | 通過 | 通過 | 通過 | 第一次（51768981643）Linux 通過，macOS 與 Windows 失敗，見第 8 節 |
| R6 安裝與發佈 | 完成 | `r6-release` | `e45f4e8` | 51771589287 | 通過 | 通過 | 通過 | 測試都通過。四個建置執行檔的工作中，macOS 的兩個**被取消**，見第 5 節 |
| R7 文件與報告 | 完成 | `r7-report` | 這份報告所在的 commit | 推送之後才會執行 | | | | 結果請看 GitHub |

macOS 被取消的，都是 GitHub 沒有分配到機器，一個步驟都沒有執行，不算通過。第三階段最後的 T8（51761155022）與 `main` 也是這樣；它們的程式碼都包含在上表 macOS 通過的執行中。

## 3. 升級測試的結果

夾具都是由**舊版程式實際產生**的：從各自的 commit 建置，在各自的建置目錄，由 `scripts/make-state-fixture.sh` 操作。內容是兩個成員、一台被撤銷的裝置，以及清除過的歷史。

| 夾具 | 來源 | 格式 | 升級結果 |
| --- | --- | --- | --- |
| `phase-1` | `35b8df2`，第一版 | 1 | 成功，留下 `state.format-1.backup` |
| `phase-2` | `48d7e39` | 1 | 同上 |
| `phase-3-early` | `cced261`，第三階段中途，只存在於分支上 | 2 | 成功，留下 `state.format-2.backup` |
| `phase-3` | `cdf7c3c`，目前的 `main` | 3 | 不需要轉換，內容不變 |

- 每一份都確認了裝置 ID、名稱、成員、介紹人、撤銷紀錄與時鐘，並與舊版程式當時印出的成員清單比對。
- 升級到一半被中斷時，下一次啟動會完成它。
- 遇到比自己新的格式時拒絕啟動，目錄裡沒有任何檔案被改動，包含鎖定檔。
- 三個平台都執行並通過。
- **沒有在您的電腦上升級過**，也沒有測試過新舊版本互相同步。

## 4. 服務管理在 CI 上的實測結果

「Real service」步驟，執行編號 51771589287。測試使用暫存的資料目錄、沒有剪貼簿的設定，名稱含有空格與中文。

| 步驟 | macOS（launchd） | Linux（systemd） | Windows（登錄機碼 `Run`） |
| --- | --- | --- | --- |
| 設定，由系統啟動 daemon，daemon 有回應 | 通過 | 通過 | 通過 |
| 日誌寫入資料目錄 | 通過 | 通過 | 通過 |
| 重複設定會被拒絕，而且沒有改變 | 通過 | 通過 | 通過 |
| `--replace` | 通過 | 通過 | 通過 |
| 移除，daemon 停止，再次移除也沒有錯誤 | 通過 | 通過 | 通過 |
| 登出再登入後自動啟動 | **沒有驗證** | **沒有驗證** | **沒有驗證** |

- Linux 的 CI 機器沒有圖形桌面。`graphical-session.target` 不會啟動，所以只證明 systemd 接受這份設定並能立即啟動 daemon。
- Windows 上「由系統啟動」是指安裝當下啟動 `rclinc-background.exe`。登入時由機碼啟動沒有驗證過。
- 開發機上只執行過 `--dry-run`。它發現您手動設定的服務，沒有改變任何東西。

## 5. 測試結果

| 平台 | 基準（R0） | 最後 | 增加 | 預設忽略 | 來源 |
| --- | --- | --- | --- | --- | --- |
| macOS | 235（開發機） | 302 | 67 | 9 | CI 51771589287 |
| Linux | 233 | 299 | 66 | 11 | CI 51771589287 |
| Windows | 217 | 282 | 65 | 9 | CI 51771589287 |

沒有失敗。數字是「Tests」步驟的結果。基準的 macOS 取自開發機，因為 `main` 的 macOS 工作被取消了。各平台數量不同的原因見 `docs/TEST-COVERAGE.md`。

被忽略的測試：

| 測試 | 忽略的原因 | 是否執行過 |
| --- | --- | --- |
| 真實剪貼簿的 4 項（其中 1 項只在 Linux） | 會覆蓋真實的剪貼簿 | 在 CI 上另外執行，每次都通過。開發機上沒有 |
| `the_service_starts_and_stops_the_daemon` | 會改變這台電腦登入時啟動的程式 | 在三個平台的 CI 上執行，通過。開發機上沒有 |
| `a_notice_travels_over_the_session_bus` | 會取代桌面接收通知 | 在 Linux 的 CI 上以獨立的 D-Bus 執行，通過 |
| `a_wrong_address_does_not_keep_a_device_from_being_found`、`a_wrong_address_can_be_corrected` | 各要一分多鐘 | 本階段沒有，第三階段在開發機上通過 |
| `devices_find_each_other_through_mdns`、`a_code_is_enough_to_find_the_right_device`、`three_devices_from_pairing_to_revocation` | 需要 multicast | 本階段沒有，第二階段在開發機上通過 |

建置執行檔，執行編號 51771589287。每一個都在自己的平台上執行 `rclinc --version`，並保存為產出物：

| 目標 | 機器 | 結果 |
| --- | --- | --- |
| `x86_64-unknown-linux-gnu` | `ubuntu-latest` | 通過 |
| `x86_64-pc-windows-msvc` | `windows-latest` | 通過 |
| `aarch64-apple-darwin` | `macos-latest` | **被取消** |
| `x86_64-apple-darwin` | `macos-15-intel` | **被取消** |

兩個 macOS 執行檔另外在開發機（Apple silicon）上以同一個腳本 `scripts/package.sh` 建置並打包，執行後都顯示 `rclinc 0.1.0`。Intel 的是透過 Rosetta 執行，沒有在真正的 Intel Mac 上試過。

其他檢查：

- 每次推送之前，格式、clippy、`scripts/cross-check.sh` 的內容與整組測試都在開發機上通過。
- `cargo install --path` 裝到專案內的暫存目錄，`rclinc --version` 顯示 `0.1.0`。之後刪除。
- `scripts/test-scripts.sh` 確認 `update-formula.sh` 只改 formula 的 `url` 與 `sha256` 兩行，沒有動到其他檔案。
- GNOME 擴充套件的 12 項單元測試通過。

## 6. 安全不變量

「Tests」步驟，執行編號 51771589287。「—」表示這個平台沒有這項測試。S10 只與 GNOME 有關。S18 與 S19 是本階段新增的。

| 編號 | 測試 | macOS | Linux | Windows |
| --- | --- | --- | --- | --- |
| S1 | `invariant_s1_no_clipboard_text_on_disk` | 通過 | 通過 | 通過 |
| S2 | `invariant_s2_no_clipboard_text_in_logs` | 通過 | 通過 | 通過 |
|  | `invariant_s2_no_setting_makes_libraries_dump_their_data` | 通過 | 通過 | 通過 |
| S3 | `invariant_s3_an_address_does_not_replace_the_key` | 通過 | 通過 | 通過 |
|  | `invariant_s3_gate_admits_only_listed_devices` | 通過 | 通過 | 通過 |
|  | `invariant_s3_non_members_are_refused_before_any_message` | 通過 | 通過 | 通過 |
| S4 | `invariant_s4_revoked_devices_never_become_members_again` | 通過 | 通過 | 通過 |
| S5 | `invariant_s5_sensitive_text_enters_no_history_and_is_not_sent` | 通過 | 通過 | 通過 |
| S6 | `invariant_s6_an_oversized_length_ends_the_connection` | 通過 | 通過 | 通過 |
|  | `invariant_s6_lists_over_the_limit_are_refused` | 通過 | 通過 | 通過 |
|  | `invariant_s6_no_buffer_is_made_for_an_oversized_length` | 通過 | 通過 | 通過 |
|  | `invariant_s6_oversized_lengths_are_refused_from_the_header_alone` | 通過 | 通過 | 通過 |
| S7 | `invariant_s7_calls_with_unexpected_arguments_are_errors` | 通過 | 通過 | — |
|  | `invariant_s7_decoder_survives_arbitrary_bytes` | 通過 | 通過 | 通過 |
|  | `invariant_s7_decoder_survives_damaged_messages` | 通過 | 通過 | 通過 |
|  | `invariant_s7_pairing_survives_arbitrary_messages` | 通過 | 通過 | 通過 |
| S8 | `invariant_s8_key_file_is_private` | 通過 | 通過 | — |
|  | `invariant_s8_key_file_is_private_on_windows` | — | — | 通過 |
|  | `invariant_s8_private_key_is_not_in_debug_output` | 通過 | 通過 | 通過 |
|  | `invariant_s8_private_key_is_not_logged` | 通過 | 通過 | 通過 |
| S9 | `invariant_s9_a_wrong_code_is_reported_and_voids_the_code` | 通過 | 通過 | 通過 |
|  | `invariant_s9_closed_window_refuses_everything` | 通過 | 通過 | 通過 |
|  | `invariant_s9_code_is_void_after_one_wrong_guess` | 通過 | 通過 | 通過 |
|  | `invariant_s9_code_is_void_after_success` | 通過 | 通過 | 通過 |
|  | `invariant_s9_nothing_is_accepted_without_a_window` | 通過 | 通過 | 通過 |
|  | `invariant_s9_window_closes_after_five_minutes` | 通過 | 通過 | 通過 |
|  | `invariant_s9_wrong_code_voids_the_right_one` | 通過 | 通過 | 通過 |
| S10 | `invariant_s10_calls_from_others_are_refused` | 通過 | 通過 | — |
|  | `invariant_s10_only_the_shell_passes_the_caller_check` | 通過 | 通過 | — |
|  | `invariant_s10_the_extension_offers_nothing_but_writing` | 通過 | 通過 | — |
|  | `invariant_s10_the_service_has_no_method_to_read_the_clipboard` | 通過 | 通過 | — |
| S11 | `invariant_s11_control_pipe_is_private` | — | — | 通過 |
|  | `invariant_s11_control_socket_is_private` | 通過 | 通過 | — |
| S12 | `invariant_s12_tampered_records_are_dropped_entirely` | 通過 | 通過 | 通過 |
| S13 | 沒有自動化測試，以程式碼審查確認，盡力而為 | — | — | — |
| S14 | `invariant_s14_holds_for_arbitrary_counters` | 通過 | 通過 | 通過 |
|  | `invariant_s14_the_clock_is_saved_before_anything_is_sent` | 通過 | 通過 | 通過 |
|  | `invariant_s14_timestamps_are_not_reused_after_a_restart` | 通過 | 通過 | 通過 |
| S15 | `invariant_s15_displaced_items_come_back` | 通過 | 通過 | 通過 |
|  | `invariant_s15_items_of_a_revoked_device_disappear_and_are_refused` | 通過 | 通過 | 通過 |
|  | `invariant_s15_members_converge_without_the_revoked_items` | 通過 | 通過 | 通過 |
| S16 | `invariant_s16_pause_and_direction_change_nothing_about_membership_and_clearing` | 通過 | 通過 | 通過 |
| S17 | `invariant_s17_a_change_during_the_last_check_is_not_reported_later` | 通過 | 通過 | — |
|  | `invariant_s17_a_fallback_settles_the_backend_behind_it` | 通過 | 通過 | 通過 |
|  | `invariant_s17_a_text_read_before_the_end_of_a_pause_is_dropped` | 通過 | 通過 | — |
|  | `invariant_s17_a_text_that_arrives_late_is_not_reported` | 通過 | 通過 | — |
|  | `invariant_s17_local_texts_stay_here_while_paused_or_receive_only` | 通過 | 通過 | 通過 |
|  | `invariant_s17_what_was_copied_during_a_pause_is_not_sent_after_it` | 通過 | 通過 | 通過 |
| S18 | `invariant_s18_notices_and_reports_contain_no_clipboard_text` | 通過 | 通過 | 通過 |
| S19 | `invariant_s19_a_name_stays_in_the_details` | 通過 | 通過 | 通過 |
|  | `invariant_s19_applescript_gets_the_texts_unchanged` | 通過 | — | — |
|  | `invariant_s19_names_are_only_arguments_of_the_script` | 通過 | 通過 | 通過 |
|  | `invariant_s19_terminal_output_has_no_control_characters` | 通過 | 通過 | 通過 |
|  | `invariant_s19_the_desktop_gets_names_as_plain_text` | 通過 | 通過 | — |
|  | `invariant_s19_the_menu_shows_no_control_characters` | 通過 | 通過 | 通過 |

## 7. 行為變更

使用者看得到的：

- **`state` 檔在啟動時就會轉換**，不再等到第一次有變更。舊檔留在旁邊，檔名是 `state.format-<數字>.backup`。
- **遇到較新版本寫的 `state` 時拒絕啟動**，訊息會說明原因，不改動任何檔案。
- `rclinc --version` 多了兩行，顯示兩個協定的版本。
- 新指令 `rclinc service install`、`uninstall`、`status`，都支援 `--dry-run`。
- 手動設定過自動啟動的電腦要加上 `--replace`。**Linux 的日誌改寫到資料目錄的 `daemon.log`**，不再進 journal。
- Windows 多了一個執行檔 `rclinc-background.exe`，必須與 `rclinc.exe` 放在一起。
- 新指令 `rclinc pick`。
- **在終端機上，所有輸出的控制字元都換成看得見的符號**，包含 `history --show` 與裝置名稱。輸出到檔案或管線時維持原樣。
- **桌面通知預設開啟**（Linux、macOS）：有裝置加入、有裝置被移除、自己被移除、配對失敗。一分鐘最多 5 則，超過的合併成一則。以 `notify.enabled = false` 關閉。
- `rclinc status` 多了 `notify` 一行，`--json` 多了 `notifications`。
- 新指令 `rclinc doctor`，可以加 `--json`、`--redact` 或 `--notify`。任何一項是 `fail` 時結束代碼是 1。
- **GNOME 擴充套件有更新**，只多了一個版本標示，讓 `doctor` 能判斷是否相容。舊版可以繼續使用，`doctor` 會提醒。

協定層：`rclinc/sync/1` 與 `rclinc/pair/1` 的訊息格式與 ALPN 都沒有變動。控制通道多了 `Stop` 與 `Diagnose` 兩種請求，只影響同一台電腦上的指令與 daemon。

## 8. 與本文件不同之處

| 規格 | 實際 | 理由 |
| --- | --- | --- |
| 開始前檢查不成立時，寫進 `docs/BLOCKED.md` 並結束 | 第一次開始時 `main` 還沒有包含第三階段，依規定停止並在本機留下一個 commit（`2501099`）。您同意合併之後，從新的 `main` 重新建立 `phase-4` | 那個 commit 從未推送，內容也不再成立 |
| Linux 與 Windows 通過才做下一個里程碑 | **R1 在 Windows 失敗之後沒有單獨再推送，修正放在 R2 的第一個 commit** | 失敗在測試的輔助函式，不在程式。R2 的執行包含 R1 的全部內容，三個平台都通過 |
| 每個里程碑各自推送一次 | R2 與 R5 因為測試失敗而再推送一次 | R2：Windows 上的換行與路徑分隔字元。R5：一項測試假設成員的順序，但成員依隨機的 ID 排序，所以有一半的機率失敗 |
| 被取消的工作要重新觸發 | R1 與 R2 第一次、T8 與 `main` 被取消的 macOS 沒有重新觸發 | 後面的推送包含同樣的程式碼，而且在 macOS 通過。您也指示先不等 macOS |
| 里程碑依順序進行 | 等待 CI 時，先在本機寫後面的里程碑 | 節省時間。推送仍然依順序，一次一個 |
| 不 rebase | R6 的三個 commit 以 `cherry-pick` 移到 R5 的修正之後 | 它們只在本機，沒有推送過也沒有標籤。`phase-4` 只往前增加 |
| 執行 `scripts/check.sh` 與 `scripts/cross-check.sh` | 以內容相同的腳本平行執行 | 縮短時間 |
| `doctor` 的防火牆檢查 | 只在 macOS 說「關閉」時判定為關閉；所有成員都直接連線時顯示 `ok`；其他情況只轉述系統的回答 | 官方說明沒有寫查詢結果對未簽章程式的意義。Linux 與 Windows 沒有找到有文件的簡單查詢 |
| 通知顯示的來源 | macOS 上會顯示為「工序指令編寫程式」 | 沒有 app bundle 的程式，有文件的方法只有 `osascript` |

沒有更改任何已定案的決策（D1 到 D50）或安全不變量。較小的選擇記在 `docs/DECISIONS.md`。

## 9. 卡住的項目

無。

## 10. 未經執行驗證的部分

「驗證方法」指 `docs/VERIFY.md` 的部分，除非另外註明。

| 部分 | 目前做到 | 驗證方法 |
| --- | --- | --- |
| Homebrew formula | 只檢查過 Ruby 語法 | `docs/RELEASING.md` 第 4 節 |
| macOS 執行檔的 CI 建置 | 被取消，尚無結果。兩個都在開發機上建置並執行過，Intel 的透過 Rosetta | GitHub 上最後一次執行 |
| 發佈流程 | 建置的部分在每次推送時執行，Linux 與 Windows 通過。檢查標籤的腳本有測試。計算校驗碼與建立 release 從未執行 | `docs/RELEASING.md` |
| 預編譯檔在 macOS 上被攔截與放行 | 只依 Apple 的說明撰寫 | 第 10 部分 |
| 三個平台登出再登入後的自動啟動 | 沒有執行 | 第 11 部分 |
| Windows 的自動啟動 | CI 驗證了設定與移除。沒有在真實的桌面上確認沒有視窗、登入時會啟動 | 第 11 部分 |
| 由系統啟動的 daemon 使用真實的剪貼簿 | 新的指令沒有。手動設定的服務在您的兩台電腦上可以 | 第 11 部分 |
| 真實終端機中的歷史選單 | 只在 macOS 的模擬終端機操作過 | 第 12 部分 |
| `docs/LAUNCHERS.md` 的範例 | 只執行過 `jq` 的過濾式 | 第 12 部分 |
| 實際顯示的桌面通知 | Linux 經過真正的 D-Bus 送到替身。macOS 的腳本只編譯過 | 第 13 部分 |
| 在您的電腦上升級 | 以舊版產生的檔案測試 | 第 14 部分 |
| 新舊版本混用 | 協定沒有改變，但沒有測試 | 第 14 部分 |
| GNOME 擴充套件的版本標示 | 以替身與原始碼測試，沒有在 GNOME Shell 中執行 | 第 4 部分 |
| 第三階段留下的項目：跨網路、公用 relay、真正的密碼管理工具、data-control 後端 | 本階段沒有進展 | 第 3、4、5 部分 |

您提供的實測結果（macOS 27.2.1、Apple silicon、在本機編譯的未簽章執行檔，沒有出現防火牆或剪貼簿的詢問，可以與 Linux 雙向同步）已寫進 `INSTALL.md` 與 `VERIFY.md`，並註明兩點限制：不知道連線由哪一方撥出，也不能說明從網路下載的執行檔會怎麼樣。

## 11. 新增或變更的相依套件

| 套件 | 版本 | 授權 | 變更 | 用途 |
| --- | --- | --- | --- | --- |
| crossterm | 0.29.0 | MIT | 新增，只開啟 `events` 與 `windows` | `rclinc pick` 的畫面與按鍵 |
| unicode-width | 0.2.3 | MIT OR Apache-2.0 | 新增 | 中文與表情符號的寬度 |
| clap | 4.6 | MIT OR Apache-2.0 | 啟用 `string` | `--version` 顯示協定版本 |

`Cargo.lock` 因為 crossterm 另外多了 `crossterm_winapi`、`document-features`、`litrs`、`signal-hook` 與 `signal-hook-mio`。CI 另外使用 `actions/upload-artifact@v4`、`actions/download-artifact@v5`（只在發佈流程）與 Ubuntu 的 `dbus`。

## 12. 建議的下一步

1. 依 `docs/VERIFY.md` 第 14 部分備份並升級一台電腦，觀察一天，再升級另一台。
2. 在兩台電腦上依第 11 部分改用 `rclinc service install --replace`，並登出再登入一次。這是目前最重要的未知。
3. 第 13、12 部分：看一次真正的通知與選單，各只要幾分鐘。
4. 第 3 部分，跨網路。從第二階段留到現在，公用 DNS 與 relay 仍然沒有實測過。發佈之前值得先做，因為這是預設設定。
5. 接受後把 `phase-4` 合併進 `main`，依 `docs/RELEASING.md` 發佈 `0.1.0`。
6. 之後可以考慮：Windows 的桌面通知；Apple 簽章；以真正的 Windows 桌面驗證自動啟動。
