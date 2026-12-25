# 第一版查核紀錄

查核對象：`main` 的 `35b8df2b43803913f8626bba8ca8a79350fc1a75`（標籤 `m11-report`）。

結論只有四種：已做到、部分做到、未做到、無法判定。

## 基準

在 `main` 的最新 commit 上實際執行，時間為 2026-12-25 08:02 +0800。

| 項目 | 結果 |
| --- | --- |
| `scripts/check.sh` | 通過 |
| 測試總數 | 155 |
| 通過 | 152 |
| 失敗 | 0 |
| 忽略 | 3 |

## 開始前的狀態檢查（Q14）

| 檢查 | 結果 |
| --- | --- |
| 工作目錄沒有未提交的變更 | 成立，`git status --porcelain` 沒有輸出，也沒有 stash |
| `main` 上有 `m11-report` 標籤 | 成立，指向 `main` 的最新 commit |
| `scripts/check.sh` 在 `main` 的最新 commit 上通過 | 成立 |

規格檔放在專案目錄中，但由 `.git/info/exclude` 排除，不算未提交的變更。

## 查核結果

「證據」欄的檔案與函式指第一版 `m11-report` 的內容。「處理方式」欄是第二階段處理該項的 commit，都在 `phase-2` 分支上。下方的說明維持查核當時的內容，不反映之後的修正。

| 編號 | 疑點 | 結論 | 證據 | 處理方式 |
| --- | --- | --- | --- | --- |
| Q1 | Lamport counter 的溢位處理 | 部分做到 | `crates/rclinc-core/src/clock.rs` 的 `LamportClock::tick`、`observe`，`engine.rs` 的 `on_message`、`on_hello`，見下 | `f1680db`、`5008870` |
| Q2 | 收到遠端訊息時是否儲存 counter，儲存與送出的先後 | 部分做到 | `engine.rs` 的 `observe`、`finish`、`on_records`，`crates/rclinc-daemon/src/daemon.rs` 的 `Running::perform`，見下 | `f1680db`、`af354ac` |
| Q3 | 轉送的終止條件 | 已做到，測試不足 | `engine.rs` 的 `on_items`、`raise_clear_mark`、`after_membership_change`；測試 `a_chain_of_devices_converges`，見下 | `5f42a07`（只補測試） |
| Q4 | 被撤銷裝置的項目經轉送繼續散播 | 未做到 | `engine.rs` 的 `on_items` 以 `Membership::has_joined` 判斷來源，見下 | `a544206` |
| Q5 | 「預設設定連不上」與是否曾連到外部服務 | 部分做到 | `docs/REPORT.md` 第 1、9 節，`crates/rclinc-daemon/src/config.rs`，見下 | `6447c64`、`974b4ac`；第一版報告的敘述在 `docs/REPORT-phase2.md` 更正 |
| Q6 | `push` 把內容留在 shell 歷史與行程清單 | 未做到 | `crates/rclinc-daemon/src/cli.rs` 的 `Subcommands::Push` 只接受命令列參數；說明文字只提到 shell 歷史，沒有提到行程清單 | `096bcf9` |
| Q7 | S1 與 S2 共用一個測試 | 未做到 | `crates/rclinc-daemon/tests/invariants.rs` 的 `invariant_s1_s2_no_clipboard_text_on_disk_or_in_logs` | `f6ee21d` |
| Q8 | S6 如何證明沒有配置緩衝區 | 已做到 | `invariant_s6_oversized_lengths_are_refused_from_the_header_alone` 只把 4 位元組的標頭交給 `payload_length`；`invariant_s6_an_oversized_length_ends_the_connection` 只送出宣稱 4 GiB 的標頭、不送內容，仍收到錯誤碼 3 的關閉。`connection.rs` 的 `read_message` 先檢查長度才配置 | `1dd7eee`（只補測試） |
| Q9 | 測試中的 sleep | 部分做到 | 見下方清單 | `aaa778b` |
| Q10 | 函式庫 crate 不使用 `unwrap` 與 `expect` | 已做到 | `Cargo.toml` 的 `[workspace.lints.clippy]` 將 `unwrap_used`、`expect_used` 設為 `deny`；四個 crate 都有 `[lints] workspace = true`；`clippy.toml` 只對測試放行；`src` 下沒有對這兩個 lint 的 `allow` | 無需處理。在副本中對四個 crate 各放入一個 `unwrap` 與一個 `expect`，clippy 全部擋下，測試模組中的則放行 |
| Q11 | 整組測試是否穩定 | 未做到 | `docs/PROGRESS.md` 與 `docs/REPORT.md` 沒有整組重複執行的紀錄，只有個別測試的 | `03c0c81` 記錄了連續 10 次的結果 |
| Q12 | git 作者與署名行 | 已做到（只記錄） | 見下 | 無需處理 |
| Q13 | 相依套件是否為正式版，密碼學套件是否重複 | 已做到（只記錄） | `cargo metadata`、`cargo tree -d`，見下 | 無需處理 |
| Q14 | 工作目錄是否乾淨 | 已做到 | 見上方「開始前的狀態檢查」 | 無需處理 |

### Q1：counter 溢位

已經成立的：

- 唯一的加法在 `LamportClock::tick`，到達上限時回傳 `ClockExhausted`，不會溢位。
- `clear` 在上限時回傳具名錯誤 `CommandError::ClockExhausted`；本機複製被丟棄並記錄事件，daemon 不會停止。

不符合 D29 的：

- 第一版自訂了絕對上限 2^62（`MAX_COUNTER`）。`Hello` 與 `ClearHistory` 的 counter 超過它時視為違反協定並斷線，項目與成員紀錄超過它時丟棄。D29 要求收到的值一律接受。
- 因 counter 用盡而丟棄的複製沒有計數，`Counters` 只有敏感、過大、無法判斷三項。
- 沒有「任意 counter 的遠端訊息不會讓引擎 panic」的性質測試。

### Q2：counter 的儲存

已經成立的：

- `observe` 在 counter 變大時設定 `state_changed`，`finish` 把 `SaveState` 放在動作清單的最前面。
- `Running::perform` 依序執行動作，儲存失敗時 daemon 停止，不會繼續送出。
- `DataDir::write_atomically` 在 `persist` 之前呼叫 `sync_all`。
- 重啟後時鐘不倒退有 `a_restarted_device_continues_its_clock`。

不足的：

- 收到的成員紀錄帶有 `LamportTs`，但 `on_records` 與 `adopt_group` 沒有以它推進時鐘，不符合第一版規格「收到任何帶時間戳的訊息時取較大值」。每個時間戳仍然唯一，但在收到紀錄之後的本機複製，其 `ts` 可能小於該紀錄。
- 重新命名之後沒有同步目錄。斷電時，新的 `state` 檔可能已落盤，但目錄仍指向舊檔。
- 「儲存排在任何送出之前」沒有測試。

### Q3：轉送

依程式碼，四條規則都已遵守：

- 項目只有在 `History::merge` 回報為新加入時才轉送；清除只在 `History::clear` 回傳 `true` 時；成員紀錄只在 `MembershipChange::changed` 時。
- 三者都排除來源連線。
- `ItemPush` 與 `HistoryItems` 走同一個 `on_items`。
- 歷史、清除標記、紀錄集合都是單調的，同一則訊息第二次到達時狀態不變，因此轉送必然終止。

沒有測試的：第二次到達不再送出（項目、清除、紀錄三種）、訊息量上界、「新成員的加入紀錄先於它的項目」。

### Q4：被撤銷裝置的項目

`on_items` 只要求來源曾經有效加入（`has_joined`），所以：

- 被撤銷裝置的項目仍留在每個成員的歷史。
- 還不知道撤銷的成員收到它的新項目並轉送後，已經知道撤銷的成員也會接受，並寫入剪貼簿。

另外，D27 使歷史不再是單調的：被撤銷裝置的項目可能已經把較舊的項目擠出某些成員的歷史，撤銷後這些成員會比其他成員少幾筆。只套用過濾並不足以收斂，P3 必須一併處理。

### Q5：連線路徑與外部服務

**當時的設定。** 第一版報告寫「用預設設定啟動的兩個 daemon 找得到對方，但連不上」，這句話不正確。

- 儲存庫的內容不足以還原當時的設定：commit `dbcb642` 與 `8a9a883`、`docs/PROGRESS.md`、`docs/DECISIONS.md` 都沒有記載。
- 開發機上未納入版控的 `target/demo.sh` 是當時使用的腳本。目前內容是 `backend = "none"`、`dns = false`、relay `disabled`、`bind = "127.0.0.1:0"`；其中 `bind` 是問題發生之後才加入的，因為這個設定在 `dbcb642` 才存在。執行當時操作的 agent 也確認，最初的設定就是少了 `bind` 的這一份。
- 因此當時只有監聽位址是預設值，**relay 與 DNS 都是關閉的**。relay 備援沒有機會發揮作用，這次觀察不能說明預設設定會不會連上。
- 連不上的原因也只是推論：同一台 Mac 上，送往自己區網位址的 UDP 沒有到達未簽章的程式，送往 loopback 的則有到達，而當時防火牆是開啟的。

**是否曾連到公用 relay 或公用 DNS。**

- 自動化測試：沒有。啟動 endpoint 的測試都使用 `NetConfig::loopback`，或明確設定 `dns: false` 與 `RelayChoice::Disabled`（`tests/local_network.rs`）。`an_unreachable_relay_does_not_delay_the_start` 使用 `https://127.0.0.1:9`。`config.rs` 的單元測試只檢查設定值的對應，不啟動預設設定的連線。
- 手動啟動的 daemon：儲存庫的內容無法證明。`target/demo.sh` 與報告第 9 節的步驟都關閉了 relay 與 DNS，沒有發現任何以預設設定啟動的跡象。僅就儲存庫的資料而言，結論是「無法判定」。
- 附帶一點：沒有綁定 loopback 時，iroh 會啟用連接埠對映，可能向區網的路由器詢問。這不是外部服務，但第一版沒有寫明。

**設定檔不存在時的預設值。** 依 `config.rs` 的 `Default` 實作：

| 設定 | 預設值 |
| --- | --- |
| `relay.mode` | `default`，即 number 0 的公用 relay |
| `discovery.dns` | `true` |
| `discovery.mdns` | `true` |

### Q9：測試程式碼中的 sleep

| 位置 | 用途 | 判定 |
| --- | --- | --- |
| `crates/rclinc-net/src/pairing.rs`，`the_search_skips_devices_without_a_window` | 等 200 毫秒，假定錯的裝置那時已經被拒絕 | 不符合，以時間代替條件 |
| `crates/rclinc-clipboard/src/gnome.rs`，測試中每 10 毫秒查詢健康狀態 | 有 10 秒上限的輪詢 | 符合 |
| `crates/rclinc-daemon/tests/support/mod.rs`，`eventually` 的 20 毫秒 `interval` | 有 30 秒上限的輪詢 | 符合 |

其餘的 `sleep` 都在產品程式碼中：重新連線的退避、X11 與 Windows 剪貼簿的短暫重試、`pair start` 的狀態查詢、尋找 GNOME 擴充套件、接受控制連線失敗後的暫停。

另外，下列測試的等待沒有上限，失敗時會停住而不是失敗：`rclinc-net` 的 `the_search_skips_devices_without_a_window`。

### Q12：作者資訊

- `main` 的 36 個 commit 只有一組作者，提交者與作者相同，取自開發機既有的 git 設定。
- 依規則，文件不得放入真實的個人資料，所以這裡不列姓名與信箱。可用 `git log main --format='%an <%ae>' | sort -u` 查看。**推送到公開的遠端之前，請確認願意公開這個信箱。**
- 查核時，36 個 commit 全部帶有 `Co-Authored-By` 行，沒有其他自動加上的署名行。這些行後來依專案擁有者的要求從歷史中移除，所以 commit hash 全部改變；文件中引用的 hash 已經更新。

### Q13：相依套件

- 沒有任何直接或間接相依使用預先發布的版本。`toml 1.2.3+spec-1.1.0` 的 `+` 之後是建置資訊，不是預先發布的標記。
- 版本號小於 1.0 的直接相依：`hmac`、`iroh-mdns-address-lookup`、`objc2`、`objc2-app-kit`、`objc2-foundation`、`rand_core`、`sha2`、`spake2`、`tokio-stream`、`tracing`、`tracing-subscriber`、`windows-sys`、`wl-clipboard-rs`、`x11rb`。

與密碼學有關、同時存在兩個版本的套件：

| 套件 | 版本 | 較舊版本的來源 |
| --- | --- | --- |
| `curve25519-dalek` | 4.1.3、5.1.0 | `spake2` |
| `sha2` | 0.10.9、0.11.3 | `spake2` |
| `hmac` | 0.12.1、0.13.0 | `hkdf`，由 `spake2` 使用 |
| `digest`、`block-buffer`、`crypto-common` | 0.10 系列、0.11 系列 | 同上 |
| `rand_core` | 0.6.4、0.10.1 | `spake2` 與本專案的配對程式碼 |
| `getrandom` | 0.2.17、0.4.4 | `rand_core 0.6` |
| `fiat-crypto` | 0.2.9、0.3.0 | `curve25519-dalek` |

兩個版本各自獨立編譯，型別不相通，不會混用。要消除重複，得等 `spake2` 發布使用新版的正式版。
