# rclinc 第二階段報告

日期：2026-12-25。分支：`phase-2`，接在 `main` 的 `35b8df2`（標籤 `m11-report`）之後。

本報告只寫實際執行過並看到結果的事。沒有執行過的都列在第 9 節。

## 1. 總覽

P0 到 P8 全部完成，沒有卡住的項目。`main` 與第一版的標籤沒有變動，沒有推送，也沒有建立遠端。

| 階段目標 | 是否達成 |
| --- | --- |
| 1. 每個疑點都有結論與證據，不足的已補測試並修正 | 達成，見 `docs/AUDIT.md` |
| 2. 部分互連且有裝置被撤銷時仍然收斂，轉送訊息量有上界 | 達成。隨機情境的性質測試以 30 萬個案例執行過一次，全部收斂；平時每次執行 600 個 |
| 3. 以自動化測試證明只能經 relay 時仍可同步，`status` 顯示直連或 relay | 達成。relay 在測試行程內執行，只聽 loopback |
| 4. 驗收清單、自動啟動範本、CI 設定 | 檔案都已備妥；範本與 CI 沒有執行過 |

過程中另外發現並修正了三個規格沒有列出的缺陷：

- **當機的裝置很慢才能重新連線。** 裝置被強制結束後立刻重啟，對方仍保留舊連線，會把新連線當成重複而拒絕。以真實行程測試，8 組中有 3 組超過 34 秒才恢復。修正後 24 組中最慢的是 19.8 秒，其餘時間主要花在 mDNS 尋找對方。（`184bfb6`）
- **剛好有指令在執行時，daemon 會誤報「已在執行」而結束。**（`dedc110`）
- **日誌寫進檔案時夾帶終端機的顏色代碼。**（`9ecb1b9`）

## 2. 查核結果摘要

證據在 `docs/AUDIT.md`。

| 編號 | 結論 | 第一版的實際行為 | 後果 | 現在 |
| --- | --- | --- | --- | --- |
| Q1 counter 溢位 | 部分做到 | 不會溢位，但自訂上限 2^62，超過的訊息被拒絕；因時鐘用盡而丟棄的複製沒有計數 | 不符合 D29；時鐘用盡時，使用者看不出複製為什麼沒有同步 | 收到的值一律接受；用盡時複製被丟棄並計數，`clear` 回傳錯誤 |
| Q2 counter 的儲存 | 部分做到 | 先儲存再送出，已正確；但不會以成員紀錄的時間戳推進時鐘，重新命名後也沒有同步目錄 | 新項目的時間戳可能小於已收到的紀錄；斷電時可能退回舊的 `state` | 兩者都已修正，並有測試 |
| Q3 轉送的終止 | 已做到，測試不足 | | | 補上規格列出的全部測試 |
| Q4 被撤銷裝置的項目 | 未做到 | 項目留在所有歷史中；不知情的成員會繼續轉送新項目，其他人也會接受並寫入剪貼簿 | 被偷的裝置在撤銷之後仍可能注入要貼上的內容 | 撤銷後項目從所有歷史移除，不再接受或轉送 |
| Q5 連線路徑 | 部分做到 | 無法分辨直連與 relay；第一版報告的描述有誤，見下 | 看不出連線是否依賴 relay | `status` 與 `peers` 顯示路徑類型與往返時間 |
| Q6 `push` 的參數 | 未做到 | 只能用參數，內容留在 shell 歷史與行程清單 | 剪貼簿內容外洩到磁碟 | 預設讀標準輸入；參數用法附警告 |
| Q7 S1 與 S2 的測試 | 未做到 | 共用一個測試 | 失敗時看不出是哪一條 | 拆成兩個 |
| Q8 S6 的證明 | 已做到 | | | 另補一個直接觀察讀取端的測試 |
| Q9 測試中的 sleep | 部分做到 | 一個測試以 200 毫秒代替條件 | 機器忙碌時可能誤判 | 改成確定的順序，並有時間上限 |
| Q10 `unwrap` 與 `expect` | 已做到 | | | 確認 lint 在四個 crate 都會擋下違規 |
| Q11 測試是否穩定 | 未做到 | 沒有重複執行的紀錄 | 不知道是否穩定 | 連續 10 次通過，見第 4 節 |
| Q12 作者資訊 | 已做到 | | | 推送到公開的遠端之前，請確認願意公開 commit 中的信箱 |
| Q13 相依套件 | 已做到 | | | |
| Q14 工作目錄 | 已做到 | | | |

**更正第一版報告。** 第一版報告寫「用預設設定啟動的兩個 daemon 找得到對方，但連不上」。這不正確：當時只有監聽位址是預設值，relay 與 DNS 都是關閉的。所以那次觀察不能說明預設設定會不會連上。預設設定至今沒有實測過。

**第一版是否連過公用服務。** 自動化測試沒有。手動啟動的 daemon 沒有發現這樣的跡象，但只憑儲存庫的資料，結論是「無法判定」。

## 3. 里程碑狀態

| 里程碑 | 狀態 | 標籤 | 備註 |
| --- | --- | --- | --- |
| P0 分支與基準 | 完成 | `p0-baseline` | |
| P1 查核 | 完成 | `p1-audit` | 只動到 `docs/` |
| P2 時鐘與持久化 | 完成 | `p2-clock` | README 的復原步驟以真實執行檔在暫存目錄中執行過 |
| P3 轉送與撤銷項目 | 完成 | `p3-revoked-items` | |
| P4 連線路徑與 relay | 完成 | `p4-paths` | relay 測試通過 |
| P5 命令列與測試品質 | 完成 | `p5-cli-tests` | |
| P6 端到端測試 | 完成 | `p6-program-tests` | 多裝置的測試需要 multicast，預設忽略，見第 7 節 |
| P7 試用準備 | 完成 | `p7-trial` | 只產生檔案，沒有安裝或執行 |
| P8 報告 | 完成 | `p8-report` | |

## 4. 測試結果

在開發機（macOS，Apple Silicon）上，以 `scripts/check.sh` 執行：

| | 基準（`main`） | 現在 |
| --- | --- | --- |
| 總數 | 155 | 191 |
| 通過 | 152 | 187 |
| 失敗 | 0 | 0 |
| 忽略 | 3 | 4 |

被忽略的測試：

| 測試 | 忽略的原因 | 是否執行過 |
| --- | --- | --- |
| `a_written_text_is_reported_back` | 會覆蓋真實剪貼簿 | 沒有 |
| `devices_find_each_other_through_mdns` | 需要 multicast | 有，通過 |
| `a_code_is_enough_to_find_the_right_device` | 需要 multicast | 有，通過 |
| `three_devices_from_pairing_to_revocation` | 需要 multicast | 有，通過 |

後三個以 `scripts/check-multicast.sh` 執行，連續 10 次全部通過，結束後沒有殘留的 `rclinc` 行程。最後一個測試在修正第 1 節的重新連線缺陷之前，10 次中失敗 2 次。

**連續執行整組測試 10 次**，做了兩輪，都沒有失敗：

| 輪次 | commit | 次數 | 每次通過 | 失敗 | 忽略 | 每次秒數 |
| --- | --- | --- | --- | --- | --- | --- |
| 1，P5 | `096bcf9` | 10 | 183 | 0 | 3 | 45 到 61 |
| 2，最終的程式碼 | `30819cc` | 10 | 187 | 0 | 4 | 48 到 62 |

第二輪是因為 P6 改動了連線的程式碼。逐次結果在 `docs/PROGRESS.md`。

**2026-12-25 的更正：** 整組測試其實不穩定，上面兩輪沒有遇到。`invariant_s14_holds_for_arbitrary_counters` 使用隨機資料，單獨執行 60 次有 8 次失敗。它把成員冒用本機身分送來的項目誤認為本機產生的，錯在測試的判斷，不在引擎。這是首次在 GitHub 的 CI 上執行時發現的，之後已修正。

其他檢查：

- `scripts/cross-check.sh`（Linux 與 Windows 後端的編譯檢查）通過。
- `scripts/check-extension.sh`（GNOME 擴充套件的單元測試）11 項全部通過。
- 分支上 15 個動到程式碼的 commit，逐一取出後執行 `scripts/check.sh`，全部通過

## 5. 安全不變量

| 編號 | 測試 | 結果 |
| --- | --- | --- |
| S1 | `invariant_s1_no_clipboard_text_on_disk` | 通過 |
| S2 | `invariant_s2_no_clipboard_text_in_logs` | 通過 |
| S3 | `invariant_s3_non_members_are_refused_before_any_message`、`invariant_s3_gate_admits_only_listed_devices` | 通過 |
| S4 | `invariant_s4_revoked_devices_never_become_members_again` | 通過 |
| S5 | `invariant_s5_sensitive_text_enters_no_history_and_is_not_sent` | 通過 |
| S6 | `invariant_s6_an_oversized_length_ends_the_connection`、`invariant_s6_no_buffer_is_made_for_an_oversized_length`、`invariant_s6_oversized_lengths_are_refused_from_the_header_alone`、`invariant_s6_lists_over_the_limit_are_refused` | 通過 |
| S7 | `invariant_s7_decoder_survives_arbitrary_bytes`、`invariant_s7_decoder_survives_damaged_messages`、`invariant_s7_pairing_survives_arbitrary_messages`、`invariant_s7_calls_with_unexpected_arguments_are_errors` | 通過 |
| S8 | `invariant_s8_key_file_is_private`、`invariant_s8_private_key_is_not_in_debug_output`、`invariant_s8_private_key_is_not_logged` | 通過 |
| S9 | `invariant_s9_closed_window_refuses_everything`、`invariant_s9_window_closes_after_five_minutes`、`invariant_s9_code_is_void_after_one_wrong_guess`、`invariant_s9_code_is_void_after_success`、`invariant_s9_nothing_is_accepted_without_a_window`、`invariant_s9_wrong_code_voids_the_right_one`、`invariant_s9_a_wrong_code_is_reported_and_voids_the_code` | 通過 |
| S10 | `invariant_s10_only_the_shell_passes_the_caller_check`、`invariant_s10_calls_from_others_are_refused`、`invariant_s10_the_service_has_no_method_to_read_the_clipboard`、`invariant_s10_the_extension_offers_nothing_but_writing` | 通過；以點對點 D-Bus 連線測試，沒有在真實的 session bus 上執行 |
| S11 | `invariant_s11_control_socket_is_private` | 通過；只涵蓋 Unix socket，Windows named pipe 的權限沒有驗證 |
| S12 | `invariant_s12_tampered_records_are_dropped_entirely` | 通過 |
| S13 | 沒有自動化測試，沿用第一版的程式碼審查 | 盡力而為 |
| S14 | `invariant_s14_the_clock_is_saved_before_anything_is_sent`、`invariant_s14_timestamps_are_not_reused_after_a_restart`、`invariant_s14_holds_for_arbitrary_counters` | 通過 |
| S15 | `invariant_s15_items_of_a_revoked_device_disappear_and_are_refused`、`invariant_s15_displaced_items_come_back`、`invariant_s15_members_converge_without_the_revoked_items` | 通過 |

## 6. 行為變更

使用者看得到的：

- 撤銷裝置後，它複製過的文字從所有成員的歷史消失。已經在剪貼簿裡的內容不受影響。
- 清除或撤銷使較舊的項目回到最上面時，不會寫入剪貼簿。
- `rclinc status` 逐一列出其他成員，並顯示 `online (direct, 1.2 ms)`、`online (relay, 85.0 ms)` 或 `offline`。`rclinc peers` 也一樣。
- `rclinc push` 不帶參數時讀取標準輸入。以前會顯示用法錯誤。
- 邏輯時鐘用盡時 daemon 繼續執行，`status` 的 `dropped` 會多出一項並指向 README 的復原步驟。平時不顯示。
- 當機或強制結束後重新啟動的裝置較快恢復連線。
- `rclinc daemon` 發現資料目錄被占用時，最多等兩秒才放棄。
- 日誌寫進檔案時不含顏色代碼。

協定層：撤銷之後，成員會在既有的連線上再送一次 `Hello`。沒有新的訊息種類，協定版本不變。依程式碼，第一版的裝置收到時會斷線再重連，重連後補齊；這個組合沒有實測。建議所有裝置一起更新。

## 7. 與本文件不同之處

完整理由在 `docs/DECISIONS.md`。

| 規格 | 實作 | 理由 |
| --- | --- | --- |
| 撤銷後「重新套用合併規則」 | 另外讓成員重新比對歷史 | 只移除項目不會收斂：被撤銷裝置的項目可能只在部分成員那裡擠掉了較舊的項目。性質測試很快就找到反例 |
| 重複連線一律保留 ID 較小者撥出的（第一版規格） | 只適用於 15 秒內的同時撥號；更晚的撥號取代舊連線 | 否則當機後重啟的裝置會被拒絕，直到對方的連線逾時 |
| relay 測試是整合測試 | 放在 `rclinc-net` 的 `src/relay_test.rs`，屬於單元測試 | 需要信任測試憑證並停用直連。把這些做成公開設定，等於在產品中提供略過檢查的方法 |
| 擴充第一版的三引擎測試 | 保留原測試，另寫 `revoked_items.rs`，涵蓋 3 到 5 個引擎、隨機連通拓撲與撤銷 | 原測試檢查的情境仍有價值 |
| P6 的測試通過 | 多裝置的測試預設忽略，以 `scripts/check-multicast.sh` 執行 | DNS 與 relay 都關閉時，獨立的行程只能靠 mDNS 找到對方，而 P7 要求需要 multicast 的測試維持關閉。單一裝置的端到端測試預設會執行 |
| `LimitLoadToSessionType` 以 `man launchd.plist` 為準 | 採用 Apple 技術文件 TN2083 | 這個版本的 man 頁面只有鍵名，沒有列出可用值 |

沒有更改任何已定案的決策（D1 到 D31）或安全不變量。

## 8. 卡住的項目

無。

## 9. 未經執行驗證的部分

「驗證方法」指 `docs/VERIFY.md` 的部分。

| 部分 | 目前做到 | 驗證方法 |
| --- | --- | --- |
| macOS 後端 | 編譯，判斷邏輯有單元測試。系統會不會詢問剪貼簿權限，未知 | 第 1 部分 |
| 真實剪貼簿往返測試 | 已寫好，預設忽略 | 第 1 部分 |
| 兩台不同機器之間的連線 | 沒有執行。所有連線都在同一台機器的 loopback 上 | 第 2 部分 |
| 防火牆說明 | macOS 與 Windows 的部分依官方文件撰寫，沒有操作過。Linux 的指令沒有對照官方文件。macOS 對未簽章程式、重新編譯與 UDP 的處理，Apple 沒有說明，README 已註明 | 第 2 部分 |
| 跨網路、公用 DNS、公用 relay | 沒有執行。relay 只以行程內的測試 relay 驗證 | 第 3 部分 |
| 從 relay 轉為直連 | 沒有執行 | 第 3 部分 |
| X11 與 data-control 後端 | 編譯檢查 | 第 4 部分 |
| GNOME 後端與擴充套件 | 單元測試，D-Bus 以點對點連線測試 | 第 4 部分 |
| Windows 後端與控制通道的權限 | 編譯檢查 | 第 5 部分 |
| Linux 與 Windows 的完整執行檔與測試 | 沒有建置過 | 第 4、5 部分 |
| launchd 範本 | `plutil -lint` 通過，沒有載入 | 第 6 部分 |
| systemd 範本 | 沒有任何檢查，開發機沒有 systemd | 第 6 部分 |
| CI 設定 | 以開發機內建的 Ruby YAML 解析通過，沒有執行過。它也會是整組測試第一次在 Linux 與 Windows 上執行 | 推送到 GitHub 之後 |
| 長時間執行、睡眠後恢復 | 沒有執行 | 第 2 部分與日常使用 |

`docs/VERIFY.md` 第 1 部分的指令，除了涉及真實剪貼簿的以外，都以 `backend = "none"` 照順序執行過。

## 10. 新增或變更的相依套件

沒有新增直接相依的套件，也沒有升級版本。只啟用了兩個 feature：

| 套件 | 版本 | 授權 | 變更 | 用途 |
| --- | --- | --- | --- | --- |
| iroh | 1.7.0 | MIT OR Apache-2.0 | 在 dev-dependency 啟用 `test-utils` | 在測試中啟動 relay |
| tokio | 1.55.0 | MIT | 在 `rclinc-net` 啟用 `io-util` | 讓讀取端可以用模擬的串流測試 |

`test-utils` 使 `Cargo.lock` 多出約 30 個間接相依的套件，例如 `axum`、`rcgen`、`tokio-rustls-acme`。它們的授權都是 MIT、Apache-2.0 或 BSD-3-Clause，而且只用於測試：`cargo tree -e normal` 確認 `axum` 等 relay 伺服器的套件不在正式的執行檔中。

## 11. 建議的下一步

1. 依 `docs/VERIFY.md` 第 1 部分驗證 macOS 後端。時間最短，而且剪貼簿內容不離開這台 Mac。
2. 第 2 部分，兩台機器在同一區網。這是第一次真正的跨機器連線，請把防火牆的結果記下來，README 需要它。
3. 第 3 部分，確認跨網路能連線，並觀察路徑從 `relay` 變成 `direct`。
4. 在 Linux 與 Windows 上建置並執行 `scripts/check.sh` 的內容，再進行第 4、5 部分。推送到 GitHub 讓 CI 執行可以更早發現編譯問題；推送之前請先確認 commit 中的信箱可以公開。
5. 手動啟動穩定之後，再載入自動啟動的範本（第 6 部分）。
6. 之後可以考慮：Windows 的自動啟動範本、更換未經獨立稽核的 `spake2`，以及限制撤銷其他成員的權力。
