# rclinc 第三階段報告

日期：2026-12-25。分支：`phase-3`，接在 `main` 的 `e7d802b` 之後。

本報告只寫實際執行過並看到結果的事。沒有執行過的都列在第 9 節。執行編號都是 GitHub Actions 的 run ID。

## 1. 總覽

T0 到 T9 全部完成，沒有卡住的項目。**寫這份報告時，T8 與 T9 在 CI 的 macOS 上還沒有結果**：GitHub 沒有分配到機器。Linux 與 Windows 都通過，同一份程式碼在開發機（macOS）上通過所有檢查。專案擁有者指示先不等 macOS。

`main` 在開始時依指示推送到 `e7d802b`，開發期間沒有變動；合併由擁有者另外同意，在這份報告之後進行。沒有 force push，沒有推送標籤，沒有建立 pull request。

| 階段目標 | 是否達成 |
| --- | --- |
| 1. 相依套件的詳細日誌，除非明確開啟並看到警告，否則不會寫出 | 達成。`RCLINC_LOG` 怎麼設定都不能讓它們超過 `INFO`；`TRACE` 完全沒有辦法開啟 |
| 2. Windows 的控制通道與私鑰檔只有本人能存取，有自動化測試 | 達成。測試在 Windows CI 上讀回存取控制清單並通過。沒有以第二個帳號實測 |
| 3. 三個平台的真實剪貼簿後端在 CI 上執行，包含機密標記 | 達成。執行的是 macOS、Windows 與 X11 後端。GNOME 與 data-control 不在內，見第 3 節 |
| 4. 沒有 mDNS、DNS 與 relay 時仍可用位址配對與重新連線，多裝置的端到端測試預設執行 | 達成。`three_devices_need_nothing_but_addresses` 以三個真實行程執行，三個平台都通過 |
| 5. 取回歷史、暫停、單向同步、自架 relay、JSON 輸出 | 達成，以自動化測試確認。沒有在實機上使用過 |

過程中發現的缺陷：

- **錯誤的位址會讓正確的裝置一直連不上。** iroh 會記住用過的位址，最後一次使用後 60 秒才忘記，而且採用最先回應的一個。開發 T4 時由測試發現並修正：遇到別的裝置回應之後，先等 65 秒，下一次不帶這個位址。

CI 另外找到兩個問題，都已修正：

- **Windows 上，daemon 停止後立刻再啟動，可能因為 `Access is denied` 而失敗。** 上一個連線沒有完全關閉之前，管道的名稱仍被佔用。現在會重試，最多兩秒。
- **一項測試太早下指令**，見第 7 節。這是測試的缺陷，程式沒有問題。

推送 T4 之前，另外請一個子代理審查 T3 到 T8 的程式碼。它找到 7 個問題，都在推送前修正：

- **暫停期間複製的文字，可能在恢復的那一刻被送出（違反 S17）。** 有四種情況：X11 作為備援後端時完全沒有參與這個步驟；Wayland 與 GNOME 上，來源程式交出文字的速度很慢；讀取的同時又複製了一次；計時的暫停剛好在 daemon 啟動時結束。
- **位址上是別的程式時不會發現。** 原本只認得「另一台 iroh 裝置」，其他 QUIC 伺服器會讓正確的裝置一直連不上，也沒有警告。
- **IPv6 link-local 位址的網路介面會無聲地消失。** 現在直接拒絕這種位址並說明。
- **GNOME 上沒有寫入成功的文字，可能在暫停期間才出現在剪貼簿。**

這些修正都有測試。S17 的四項測試做過反向驗證：拿掉修正就會失敗。過程中也因此發現其中一項測試原本沒有作用，已經改寫。例外是「daemon 啟動時暫停剛好結束」，那個空檔只有幾毫秒，沒有專門的測試。

## 2. 里程碑狀態

| 里程碑 | 狀態 | 本機標籤 | commit | 最後一次 CI | 備註 |
| --- | --- | --- | --- | --- | --- |
| T0 分支與基準 | 完成 | `t0-baseline` | `4195c4a` | 51739077656，通過 | 基準：macOS 189、Linux 187、Windows 171 項通過 |
| T1 日誌上限 | 完成 | `t1-log-limit` | `894d63b` | 51740975532，macOS 被取消 | Linux 與 Windows 通過。macOS 沒有分配到機器，一項都沒有執行。內容包含在 T2 的執行中，三個平台都通過 |
| T2 Windows 權限 | 完成 | `t2-windows-permissions` | `cdef6d8` | 51743110643，通過 | 推送得太早，見第 7 節 |
| T3 真實剪貼簿 | 完成 | `t3-real-clipboard` | `db40704` | 51746085977，通過 | 第一次（51744988874）在 Linux 失敗，見第 3 節 |
| T4 位址提示 | 完成 | `t4-addresses` | `1e5b818` | 51749022797，通過 | 第一次（51746942816）macOS 沒有分配到機器 |
| T5 取回歷史 | 完成 | `t5-copy` | `cced261` | 51752330171，通過 | 第一次（51750282943）在 macOS 失敗，見第 7 節 |
| T6 暫停與方向 | 完成 | `t6-pause` | `aa736df` | 51757769260，通過 | 第一次（51753145836）在 Windows 失敗，已修正；第二次（51755790761）macOS 沒有分配到機器 |
| T7 自架 relay | 完成 | `t7-relay` | `7e3992a` | 51758506520，通過 | |
| T8 JSON 輸出 | 完成，**macOS 尚無結果** | `t8-json` | `3246e63` | 51759143318，Linux 與 Windows 通過 | macOS 沒有分配到機器。重新觸發的 51761155022 在寫報告時仍在排隊 |
| T9 文件與報告 | 完成 | `t9-report` | 這份報告所在的 commit | 推送之後才會執行 | 結果請看 GitHub |

## 3. 真實剪貼簿測試的結果

執行編號 51746085977，`db40704`。之後每個里程碑的 CI 都會再執行一次。

| 平台 | 後端 | 狀態 | 執行的測試 | 結果 |
| --- | --- | --- | --- | --- |
| macOS | `macos` | `Good` | 寫入後讀回、有機密標記、沒有標記 | 3 項通過 |
| Windows | `windows` | `Good` | 同上 | 3 項通過 |
| Linux（Xvfb） | `x11` | `Good` | 同上，另加「來源不透露格式」 | 4 項通過 |

- 三個平台的 CI 機器都提供剪貼簿，沒有任何一項被略過。測試要求後端名稱正確而且狀態是 `Good`，否則失敗。
- 機密標記的文字由測試以系統 API 放入：macOS 用 `org.nspasteboard.ConcealedType`，Windows 用 `ExcludeClipboardContentFromMonitorProcessing`，X11 用 `x-kde-passwordManagerHint`。三個後端都回報為「敏感」，而且沒有讀取內容。
- **X11 上，來源程式若不透露格式，後端只能回報「無法判斷」，文字會被同步。** 也就是說，這種情況下密碼會被同步。`rclinc status` 的 `unchecked` 會計數。
- **沒有發現後端的缺陷。** 第一次執行（51744988874）時 Linux 有一項失敗，原因在測試環境：X server 在最後一個用戶端離線時會重新開始，緊接著的測試連不上。改以 `-noreset` 啟動 Xvfb 之後通過，測試本身沒有修改。
- 依規格不在 CI 上執行真實剪貼簿的有：GNOME 後端，CI 只以 Node.js 執行擴充套件的單元測試；data-control 後端，從來沒有執行過。

## 4. 測試結果

| 平台 | 基準（T0） | T8 | 增加 | T8 預設忽略 | 來源 |
| --- | --- | --- | --- | --- | --- |
| macOS | 189 | 235 | 46 | 8 | T8 在開發機上執行，**不是 CI**。CI 最後一次有結果的是 T7：全部通過 |
| Linux | 187 | 233 | 46 | 9 | CI 51759143318 |
| Windows | 171 | 217 | 46 | 8 | CI 51759143318 |

沒有失敗。數字是「Tests」步驟的結果，不含另外執行的真實剪貼簿測試與 12 項 GNOME 擴充套件測試。為什麼三個平台的數量不同，見 `docs/TEST-COVERAGE.md`。

被忽略的測試：

| 測試 | 忽略的原因 | 是否執行過 |
| --- | --- | --- |
| `a_written_text_is_reported_back`、`a_text_marked_by_another_program_is_sensitive`、`a_text_without_a_mark_is_not_sensitive`、`a_text_whose_formats_stay_hidden_is_unchecked`（只在 Linux） | 會覆蓋真實的剪貼簿 | 在 CI 上另外執行，見第 3 節。開發機上沒有 |
| `a_wrong_address_does_not_keep_a_device_from_being_found`、`a_wrong_address_can_be_corrected` | 各要一分多鐘，等 iroh 忘記位址 | 在開發機（macOS）上執行過，通過。CI 上沒有 |
| `devices_find_each_other_through_mdns`、`a_code_is_enough_to_find_the_right_device`、`three_devices_from_pairing_to_revocation` | 需要 multicast | 第二階段在開發機上執行過，本階段沒有 |

其他檢查：

- 每個里程碑推送之前，格式、clippy、`scripts/cross-check.sh` 的內容與整組測試都在開發機上通過。
- 自架 relay 的測試有反向驗證：拿掉「撥號時帶上 relay 網址」之後，兩項新測試都失敗。
- T8 之後，執行真實程式的三組測試（`cli`、`program`、`end_to_end`）連續 6 次，全部通過。
- `docs/VERIFY.md` 第 7 到 9 部分的主要指令，在開發機上以兩個 daemon 執行過，兩者都是 `backend = "none"`，只走 loopback。

## 5. 安全不變量

Linux 與 Windows 的結果取自 CI 51759143318，macOS 取自開發機。「—」表示這個平台沒有這項測試。S10 只與 GNOME 有關。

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

## 6. 行為變更

使用者看得到的：

- **`state` 檔的格式從 1 變成 3。** 舊的檔案仍然讀得到，第一次有變更時改寫；之後舊版的 rclinc 就讀不了。要能退回舊版，請先備份資料目錄。
- 相依套件的日誌預設最高到 `INFO`。以前 `RCLINC_LOG=debug` 看得到 iroh 的訊息，現在要另外設定 `RCLINC_LOG_DEPENDENCIES=debug`，daemon 會先印出警告。設成其他值時，每個指令都會以錯誤結束。
- Windows：控制通道以及 daemon 寫入的檔案，只有目前的使用者能存取。舊版建立的 `identity.key` 不會自動改權限。
- 新指令：`rclinc id --addr`、`rclinc peers set-addr`、`rclinc copy`、`rclinc pause`、`rclinc resume`。
- `join`、`peers add` 與 `pair join --peer` 接受 `<ID>@<IP>:<埠>`。
- `rclinc history` 每一筆前面多了編號。
- `rclinc status` 多了 `sync` 一行；暫停或 `receive-only` 時，`dropped` 會多出一項。`rclinc peers` 會顯示手動設定的位址。
- 新設定 `sync.direction`。
- `relay.mode = "custom"` 時，裝置會到設定的 relay 尋找其他成員，沒有 DNS 也連得上。網址只接受 `https`，設定有誤時 daemon 拒絕啟動並指出是哪一個。
- `status`、`peers`、`history`、`events` 支援 `--json`，欄位在 `docs/JSON.md`。
- 在設定的位址遇到別的裝置或程式時，`rclinc events` 會出現警告。
- **GNOME 擴充套件有更新。** 舊版可以繼續使用，但暫停結束的那一刻，正在讀取的文字仍可能被送出。更新方式在 `gnome-extension/README.md`。
- KDE、Sway、Hyprland 等桌面上，某個程式一直不交出文字時，不會再擋住之後的複製。

協定層：`rclinc/sync/1` 與 `rclinc/pair/1` 的訊息格式與 ALPN 都沒有變動。

## 7. 與本文件不同之處

| 規格 | 實際 | 理由 |
| --- | --- | --- |
| 最後一個 commit 在三個平台的 CI 都通過 | T8 與 T9 的 macOS 尚無結果 | GitHub 沒有分配到機器。擁有者指示先不等。結果出來後仍會讀取 |
| 三個平台的 CI 都通過才進下一個里程碑 | **T2 在 T1 的 macOS 通過之前就推送了** | 我的錯誤。等待 CI 的指令正常結束，我沒有讀內容就當成通過；實際上 macOS 的工作被取消。不能 force push，所以無法收回。T2 的執行包含 T1 的全部內容，三個平台都通過之後才推送 T3 |
| 里程碑依順序進行 | 等待 CI 時，先在本機寫後面的里程碑 | 節省時間。推送仍然依順序，一次一個 |
| 執行 `scripts/check.sh` 與 `scripts/cross-check.sh` | 平時以內容相同的腳本平行執行 | 縮短時間 |
| 每個里程碑結束時推送一次 | T3、T5 與 T6 因為測試失敗而再推送一次 | T3 見第 3 節，T6 見第 1 節。T5 第一次在 macOS 失敗（51750282943）：T4 的一項測試太早下指令，裝置還沒聽說新成員，程式正確地拒絕了。測試改為先等待。舊測試在本機高負載下 72 次失敗 1 次，新測試 144 次都通過。每次修正之後，後面的草稿都重新套用並重新檢查 |
| 每個里程碑結束時推送一次 | macOS 沒有分配到機器時，以空的 commit 再推送一次。標題是 `ci(repo): run the checks of … again` | GitHub 在排隊 15 分鐘後取消工作，一個步驟都沒有執行。這不是測試失敗，但也不能當成通過。`gh` 只能用來讀取，所以不能重跑。測試真的失敗時不會這樣處理 |
| 不 rebase | 等待期間寫的草稿，以 `cherry-pick` 接到修正之後，產生新的 commit | 草稿只在本機，不在 `phase-3` 上，也沒有推送過。`phase-3` 只往前增加，沒有改寫 |
| 規格沒有提到 GNOME 擴充套件的變動 | 擴充套件多呼叫一個 D-Bus 方法 `ClipboardChanging()` | S17 需要知道複製發生在恢復之前還是之後。它不帶任何內容，仍然沒有能讀取剪貼簿的方法。舊版的擴充套件可以繼續使用 |

沒有更改任何已定案的決策（D1 到 D41）或安全不變量。較小的選擇記在 `docs/DECISIONS.md`。

## 8. 卡住的項目

無。

## 9. 未經執行驗證的部分

「驗證方法」指 `docs/VERIFY.md` 的部分。

| 部分 | 目前做到 | 驗證方法 |
| --- | --- | --- |
| 位址提示、`copy`、`pause`、`sync.direction` | 自動化測試，包含真實行程，但只在 loopback 上，剪貼簿是模擬的 | 第 7、8、9 部分 |
| 自架 relay | 只以測試行程內的 relay 驗證，憑證檢查在測試中關閉 | 需要自己的 relay |
| 跨網路、公用 DNS、公用 relay、從 relay 轉為直連 | 沒有執行 | 第 3 部分 |
| 從舊版更新 | 讀取格式 1 與 2 的 `state` 有單元測試，沒有在您的機器上更新過 | 先備份資料目錄再更新 |
| Windows 的控制通道與私鑰檔 | 存取控制清單有測試。沒有以第二個帳號嘗試連線 | 第 5 部分 |
| 真實的密碼管理工具 | 測試以系統 API 放入同樣的標記。Windows 與 X11 沒有用真正的密碼管理工具試過 | 第 4、5 部分 |
| data-control 後端（KDE、Sway、Hyprland） | 只有編譯檢查，而且這次改過讀取的方式 | 第 4 部分 |
| GNOME 後端 | 在您的機器上用過第二階段的版本。這次改過的後端與擴充套件只有單元測試 | 第 4 部分 |
| 登出再登入、強制結束後的自動啟動 | 沒有執行 | 第 6 部分 |
| 睡眠與斷線後的恢復、長時間執行 | 沒有執行 | 第 2 部分與日常使用 |
| 暫停期間睡眠或更改系統時間 | 沒有執行 | 第 8 部分 |

## 10. 新增或變更的相依套件

| 套件 | 版本 | 授權 | 變更 | 用途 |
| --- | --- | --- | --- | --- |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | 成為直接相依。原本已在 `Cargo.lock` 中，但只有測試用到；現在正式的執行檔也包含它 | `--json` |
| windows-sys | 0.101 | MIT OR Apache-2.0 | 啟用 `Win32_Security`、`Win32_Security_Authorization`、`Win32_Storage_FileSystem`、`Win32_System_SystemServices`、`Win32_System_Threading` | 控制通道與私鑰檔的權限 |

`Cargo.lock` 沒有新增任何套件。CI 另外使用 `actions/setup-node@v7` 與 Ubuntu 的 `xvfb`。

## 11. 建議的下一步

1. 備份兩台的資料目錄，更新 `rclinc` 與 GNOME 擴充套件，重新啟動 daemon。兩台目前安裝的仍是舊版。
2. 依 `docs/VERIFY.md` 第 8、9 部分實測暫停與取回歷史。時間最短，也最接近日常使用。
3. 第 7 部分，只用位址提示。
4. 第 3 部分，跨網路。這是目前最大的未知：公用 DNS 與 relay 至今沒有實測過。
5. 之後可以考慮：Windows 的自動啟動範本；配對完成的瞬間，新裝置的 `events` 會出現一次「拒絕了非成員的連線」，對象其實是剛配對的成員，可以不顯示；以 `--json` 為基礎的狀態列小工具。
