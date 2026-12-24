# rclinc 第一版開發報告

日期：2026-12-25。開發機：macOS 27.2.1（26B131），arm64，只有 Command Line Tools。

本報告只寫實際執行過並看到結果的事。沒執行過的都列在「未經執行驗證的部分」。

## 1. 總覽

M0 到 M11 全部完成，沒有卡住的項目。

在這台 Mac 上實際跑過的：

- 兩個由執行檔啟動的 daemon（`backend = "none"`）可以用短碼或手動 ID 配對，並以 `rclinc push` 同步文字。
- 沒有 DNS 與 relay 時，兩個 daemon 可以只靠 mDNS 找到對方。

還不能宣稱可用的：**五種真實剪貼簿後端與 GNOME 擴充套件都還沒有在真實環境執行過**，只通過編譯檢查與單元測試。目前證實的是同步、配對與成員管理，還不包括「按 Cmd+C 就會同步」。

在 Mac 上使用前要先知道一件事：這台 Mac 的防火牆是開的，未經允許的程式收不到從非 loopback 位址來的 UDP。用預設設定啟動的兩個 daemon 因此找得到對方，但連不上。第 9 節的步驟用 `network.bind` 綁在 loopback 來避開；要跨機器使用，必須在防火牆允許 `rclinc`。

## 2. 里程碑狀態

| 里程碑 | 狀態 | 標籤 | 備註 |
| --- | --- | --- | --- |
| M0 專案骨架 | 完成 | `m0-skeleton` | |
| M1 核心資料結構與歷史 | 完成 | `m1-core-history` | |
| M2 訊息格式與框架 | 完成 | `m2-messages` | |
| M3 成員與撤銷 | 完成 | `m3-membership` | |
| M4 同步引擎 | 完成 | `m4-engine` | |
| M5 網路層 | 完成 | `m5-network` | |
| M6 daemon 與命令列 | 完成 | `m6-daemon` | |
| M7 真實剪貼簿後端 | 完成 | `m7-clipboard-backends` | 後端未在真實剪貼簿上執行 |
| M8 區網查詢與離線啟動 | 完成 | `m8-discovery` | 多播測試在 M11 期間才實際執行，結果通過 |
| M9 一次性短碼配對 | 完成 | `m9-pairing` | |
| M10 GNOME 後端 | 完成 | `m10-gnome` | 擴充套件未載入過真實的 GNOME Shell |
| M11 文件與報告 | 完成 | `m11-report` | 另外修正實際操作時發現的兩個問題，見下 |

M11 期間以執行檔實際操作兩個 daemon，發現並處理了：

- 防火牆擋住連線時沒有辦法在同一台 Mac 上試用，因此新增 `network.bind` 設定。
- 配對時，新裝置會把引薦它的成員誤報成陌生裝置。已修正。手動配對時，若成員在 `rclinc join` 執行之前就先撥號，這則警告仍會出現，因為當時新裝置確實還不認識對方。

## 3. 測試結果

最後一次 `scripts/check.sh`：格式、clippy、測試全部通過。

| 項目 | 數量 |
| --- | --- |
| 測試總數 | 155 |
| 通過 | 152 |
| 失敗 | 0 |
| 忽略 | 3 |

被忽略的測試：

| 測試 | 原因 | 開啟方式 | 是否執行過 |
| --- | --- | --- | --- |
| `a_written_text_is_reported_back` | 會讀寫真實剪貼簿 | `RCLINC_REAL_CLIPBOARD=1` | 否，規格禁止 |
| `devices_find_each_other_through_mdns` | 需要可用的多播 | `RCLINC_MULTICAST=1` | 是，通過 |
| `a_code_is_enough_to_find_the_right_device` | 需要可用的多播 | `RCLINC_MULTICAST=1` | 是，通過 |

兩個多播測試另外重複執行 12 次，沒有失敗。它們只有 mDNS 公告走真實的網路介面，連線本身走 loopback。

其他檢查：

- `scripts/cross-check.sh`：`rclinc-clipboard` 對 Linux 與 Windows target 的編譯檢查與 clippy 通過。
- `scripts/check-extension.sh`：GNOME 擴充套件的 11 個單元測試通過。測試在 Node.js 執行，GNOME 的程式庫以替身代替。

## 4. 安全不變量對照表

| 編號 | 測試 | 結果 |
| --- | --- | --- |
| S1 | `invariant_s1_s2_no_clipboard_text_on_disk_or_in_logs` | 通過 |
| S2 | 同上，同一個測試檢查磁碟與日誌 | 通過 |
| S3 | `invariant_s3_non_members_are_refused_before_any_message`、`invariant_s3_gate_admits_only_listed_devices` | 通過 |
| S4 | `invariant_s4_revoked_devices_never_become_members_again` | 通過 |
| S5 | `invariant_s5_sensitive_text_enters_no_history_and_is_not_sent` | 通過 |
| S6 | `invariant_s6_an_oversized_length_ends_the_connection`、`invariant_s6_oversized_lengths_are_refused_from_the_header_alone`、`invariant_s6_lists_over_the_limit_are_refused` | 通過 |
| S7 | `invariant_s7_decoder_survives_arbitrary_bytes`、`invariant_s7_decoder_survives_damaged_messages`、`invariant_s7_pairing_survives_arbitrary_messages`、`invariant_s7_calls_with_unexpected_arguments_are_errors` | 通過 |
| S8 | `invariant_s8_key_file_is_private`、`invariant_s8_private_key_is_not_in_debug_output`、`invariant_s8_private_key_is_not_logged` | 通過 |
| S9 | `invariant_s9_closed_window_refuses_everything`、`invariant_s9_window_closes_after_five_minutes`、`invariant_s9_code_is_void_after_one_wrong_guess`、`invariant_s9_code_is_void_after_success`、`invariant_s9_nothing_is_accepted_without_a_window`、`invariant_s9_wrong_code_voids_the_right_one`、`invariant_s9_a_wrong_code_is_reported_and_voids_the_code` | 通過 |
| S10 | `invariant_s10_only_the_shell_passes_the_caller_check`、`invariant_s10_calls_from_others_are_refused`、`invariant_s10_the_service_has_no_method_to_read_the_clipboard`、`invariant_s10_the_extension_offers_nothing_but_writing` | 通過；以點對點 D-Bus 連線測試，未在真實的 session bus 上執行 |
| S11 | `invariant_s11_control_socket_is_private` | 通過；只涵蓋 Unix socket，Windows named pipe 的權限未執行驗證 |
| S12 | `invariant_s12_tampered_records_are_dropped_entirely` | 通過 |
| S13 | 程式碼審查，見下 | 已審查，盡力而為 |

### S13 檢查清單

會歸零的：

- [x] 歷史項目的文字：型別 `ClipText`，所有複本共用一塊記憶體，最後一份釋放時歸零。
- [x] 送出的訊息：緩衝區一次配置到最終大小，不會因擴充而留下舊複本，用完歸零。
- [x] 收到的網路訊息與本機控制通道的內容：緩衝區用完歸零。

不會歸零的：

- [ ] 作業系統剪貼簿、剪貼簿程式庫、`NSString`、Windows 後端轉換 UTF-16 用的緩衝區。
- [ ] QUIC 與 D-Bus 程式庫內部的緩衝區。
- [ ] `rclinc push` 的命令列參數，以及 `rclinc history --show` 在終端機上的輸出。
- [ ] 已被作業系統寫入 swap 或休眠檔的記憶體。README 的安全性章節已說明。

## 5. 未經執行驗證的部分

| 部分 | 目前做到 | 驗證需要的環境 |
| --- | --- | --- |
| macOS 後端 | 在開發機上編譯，判斷邏輯有單元測試。「從其他 App 貼上」的系統詢問會不會出現、何時出現，未知 | 這台 Mac，由您手動啟動，見第 9 節 |
| X11 後端 | 編譯檢查 | Linux 的 X11 登入階段 |
| data-control 後端 | 編譯檢查 | KDE Plasma、Sway 或 Hyprland 的 Wayland 登入階段 |
| Windows 後端 | 編譯檢查 | Windows 10 或 11 |
| GNOME 後端與擴充套件 | 單元測試，D-Bus 服務以點對點連線測試 | GNOME Shell 46 的 Wayland 登入階段，依 `gnome-extension/README.md` |
| 真實剪貼簿往返測試 | 已寫好，預設忽略 | 各平台，`RCLINC_REAL_CLIPBOARD=1`，會覆蓋剪貼簿內容 |
| Linux 與 Windows 的完整執行檔 | 沒有建置過。交叉檢查只涵蓋 `rclinc-clipboard`，因為 iroh 需要目標平台的 C 編譯器 | 在各平台上執行 `cargo build --release` |
| Windows 控制通道的權限 | 編譯檢查 | Windows，加上第二個使用者帳號 |
| 兩台不同機器之間的連線 | 沒有執行。所有測試的連線都在同一台機器上 | 同一區網的兩台機器，防火牆允許 `rclinc` |
| 跨網路連線、公用 DNS、relay | 沒有執行，只測試設定值對應正確 | 兩個不同網路上的機器 |
| 長時間執行、睡眠後恢復 | 沒有執行 | 日常使用數天 |

## 6. 與規格不同之處

完整理由在 `docs/DECISIONS.md`。

| 規格 | 實作 | 理由 |
| --- | --- | --- |
| iroh 1.6.0 | 1.7.0 | 目前的正式版 |
| mDNS 屬於 iroh | 另用 `iroh-mdns-address-lookup` | iroh 1.x 已把它移出 |
| 平台相關程式碼只在 `rclinc-clipboard`，未提控制通道 | 控制通道與結束訊號也放在 `rclinc-clipboard::platform` | 遵守 daemon 內不得有條件編譯的規定，也能做交叉檢查 |
| daemon 內不得有平台條件編譯 | `tests/invariants.rs` 有一處 `#[cfg(unix)]` | 檢查檔案權限的 API 在 Windows 不存在；只在測試，不在程式本身 |
| 只廣播本機新增的項目 | 收到的新項目、清除與成員紀錄也轉送給其他成員 | 否則只透過第三台相連的兩台裝置，要到重新連線才會一致 |
| 缺少的歷史以一則 `HistoryItems` 補齊 | 需要時分成多則 | 10 筆各 1 MiB 放不進 2 MiB 的訊息 |
| 防回圈只比對歷史最上面那筆 | 另外記住尚未回報的寫入 | 連續收到兩筆時，第一筆的回報會被誤認為本機複製 |
| 擴充套件呼叫 daemon 的介面只有剪貼簿變更 | 多一個不帶資料的 `ExtensionReady` | 鎖定螢幕時擴充套件會被卸載，解鎖後要補寫漏掉的文字 |
| 沒有監聽位址的設定 | 新增 `network.bind` | 防火牆需要固定的埠；也讓同一台 Mac 上的試用不受防火牆影響 |
| 每條不變量各有測試名稱 | S1 與 S2 共用一個測試 | 兩者檢查同一次完整同步流程 |

沒有更改任何「已定案的決策」或安全不變量。

## 7. 卡住的項目

無。

## 8. 相依套件

直接相依的套件如下。間接相依的完整版本鎖定在 `Cargo.lock`。

| 套件 | 版本 | 授權 | 用途 |
| --- | --- | --- | --- |
| anyhow | 1.0.105 | MIT OR Apache-2.0 | 執行檔的錯誤處理 |
| arboard | 3.7.0 | MIT OR Apache-2.0 | Linux 剪貼簿讀寫 |
| clap | 4.6.10 | MIT OR Apache-2.0 | 命令列 |
| directories | 6.0.0 | MIT OR Apache-2.0 | 預設資料目錄 |
| ed25519-dalek | 3.0.0 | BSD-3-Clause | 成員紀錄簽章 |
| hmac | 0.13.0 | MIT OR Apache-2.0 | 配對的金鑰確認 |
| interprocess | 2.4.11 | 0BSD OR Apache-2.0 | Windows named pipe |
| iroh | 1.7.0 | MIT OR Apache-2.0 | 裝置間連線 |
| iroh-mdns-address-lookup | 0.6.1 | MIT OR Apache-2.0 | 區網查詢 |
| objc2 | 0.6.5 | MIT | macOS API |
| objc2-app-kit | 0.3.2 | Zlib OR Apache-2.0 OR MIT | `NSPasteboard` |
| objc2-foundation | 0.3.2 | MIT | macOS 字串與陣列 |
| postcard | 1.2.0 | MIT OR Apache-2.0 | 序列化 |
| proptest | 1.12.0 | MIT OR Apache-2.0 | 性質測試，僅開發用 |
| rand_core | 0.6.4 | MIT OR Apache-2.0 | 配對用的亂數 |
| serde | 1.0.230 | MIT OR Apache-2.0 | 序列化 |
| sha2 | 0.11.3 | MIT OR Apache-2.0 | 內容雜湊 |
| spake2 | 0.4.0 | MIT OR Apache-2.0 | 短碼配對的 PAKE，**未經獨立稽核** |
| tempfile | 3.27.0 | MIT OR Apache-2.0 | 安全地寫入檔案 |
| thiserror | 2.0.24 | MIT OR Apache-2.0 | 錯誤型別 |
| tokio | 1.55.0 | MIT | 非同步執行環境 |
| tokio-stream | 0.1.19 | MIT | 事件串流 |
| toml | 1.2.3 | MIT OR Apache-2.0 | 設定檔 |
| tracing | 0.1.45 | MIT | 日誌 |
| tracing-subscriber | 0.3.24 | MIT | 日誌輸出 |
| widestring | 1.2.1 | MIT OR Apache-2.0 | Windows 字串 |
| windows-sys | 0.101.0 | MIT OR Apache-2.0 | Windows API |
| wl-clipboard-rs | 0.9.5 | MIT OR Apache-2.0 | Wayland 剪貼簿 |
| x11rb | 0.13.2 | MIT OR Apache-2.0 | X11 剪貼簿 |
| zbus | 6.8.0 | MIT | GNOME 後端的 D-Bus |
| zeroize | 1.9.2 | Apache-2.0 OR MIT | 記憶體歸零 |

## 9. 手動驗收步驟

在專案目錄執行。需要三個終端機分頁。兩個 daemon 都用 `backend = "none"`，不會碰到剪貼簿；連線只走 loopback，也不連到外部服務。

### 準備（終端機 1）

```bash
cargo build
```

```bash
mkdir -p target/demo/a target/demo/b
```

```bash
printf '[clipboard]\nbackend = "none"\n[discovery]\ndns = false\n[relay]\nmode = "disabled"\n[network]\nbind = "127.0.0.1:0"\n' | tee target/demo/a/config.toml > target/demo/b/config.toml
```

```bash
target/debug/rclinc --data-dir target/demo/a init --name demo-a
```

### 啟動兩個 daemon

終端機 1，會停在前景：

```bash
target/debug/rclinc --data-dir target/demo/a daemon
```

終端機 2，會停在前景：

```bash
target/debug/rclinc --data-dir target/demo/b daemon
```

### 手動配對並同步（終端機 3）

```bash
target/debug/rclinc --data-dir target/demo/a peers add "$(target/debug/rclinc --data-dir target/demo/b id)" --name demo-b
```

```bash
target/debug/rclinc --data-dir target/demo/b join "$(target/debug/rclinc --data-dir target/demo/a id)"
```

等幾秒後，應顯示 `2 members, 1 of them connected`：

```bash
target/debug/rclinc --data-dir target/demo/b status
```

```bash
target/debug/rclinc --data-dir target/demo/a push "hello from a"
```

應列出 `hello from a`：

```bash
target/debug/rclinc --data-dir target/demo/b history --show
```

在終端機 1 與 2 按 Ctrl-C 結束，再刪除示範資料：

```bash
rm -r target/demo
```

### 驗證 macOS 剪貼簿（選擇性，會讀寫您的剪貼簿）

這一段沒有執行過。做法是重複上面的步驟，但在啟動 daemon 之前，讓 `a` 改用真實剪貼簿：

```bash
sed -i '' 's/"none"/"macos"/' target/demo/a/config.toml
```

1. 在任何程式複製一段文字，`b` 的 `history --show` 應列出它。
2. 對 `b` 執行 `push "from b"`，在任何程式貼上，應得到 `from b`。
3. 從密碼管理器複製一組密碼，`b` 的歷史不應改變，`a` 的 `status` 裡 `dropped` 應加一。

## 10. 建議的下一步

1. 在這台 Mac 上驗證 macOS 後端。
2. 在防火牆允許 `rclinc`，用兩台機器在同一區網試一次。
3. 在 Windows 與 Linux 機器上建置並驗證各自的後端。
4. 安裝 GNOME 擴充套件，依其 README 的 12 項步驟測試。
5. 測試跨網路連線。
6. 以上確認後再建立遠端 repository，並在 CI 上對三個平台執行 `scripts/check.sh`。
7. 加入開機自動啟動。目前 daemon 要手動在前景執行。
8. 追蹤 `spake2` 的稽核狀況。
