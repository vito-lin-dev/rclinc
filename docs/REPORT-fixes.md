# rclinc 發佈前修正報告

日期：2026-12-26。分支：`fix/pre-release`，接在 `main` 的 `aea7850` 之後，是線性的歷史。

本報告只寫實際執行過並看到結果的事。沒有執行過的都列在第 9 節。執行編號都是 GitHub Actions 的 run ID。

## 1. 總覽

F0 到 F7 的內容全部完成，沒有卡住的項目。**寫這份報告時，最後的程式碼還沒有在 macOS 的 CI 上執行過**：GitHub 沒有分配到機器。推送這份報告會再觸發一次，合併之前請確認它在三個平台都通過。`main` 沒有變動。沒有推送標籤，沒有 force push，沒有建立 pull request 或 release。版本仍是 `0.1.0`，同步與配對的訊息格式、ALPN 與 `state` 的格式都沒有改變。

| 目標 | 是否達成 |
| --- | --- |
| 1. 配對失敗時，從訊息就能分辨原因與下一步 | 達成。三種情況、配對碼過期與 `--peer` 各有自己的訊息。三種搜尋結果以自動化測試確認，沒有在真實的區網上看過 |
| 2. 以配對碼加入的裝置可以自己取名 | 達成。`rclinc pair join <code> --name <name>` |
| 3. 有安全的方式重設身分；檔案不一致時拒絕啟動 | 達成。`rclinc reset` 在三個平台的 CI 上對真實的服務執行過；沒有在您的電腦上執行過 |
| 4. 日誌大小有上限，重複的訊息不會灌爆日誌 | 達成。三個平台的 CI 都從一份已滿的日誌開始過。沒有長時間執行過 |
| 5. `doctor` 指出公用 DNS 被擋；成員清單顯示位址 | 達成。被擋的情況以本機上沒有人聽的埠模擬，沒有在真的會阻擋的網路上執行過 |
| 6. 文件反映實機測試的結果，並修正已知的錯誤 | 達成 |

**更新後一定要重新啟動 daemon。** 程式與 daemon 之間的內部訊息多了欄位，舊的 daemon 與新的指令不能混用。這只影響同一台電腦；兩台電腦之間的協定沒有改變。`rclinc service install --replace` 會一起處理。

## 2. 里程碑狀態

「測試」是該平台的整組檢查。「建置」是 `build / binary` 的四個工作：Linux、Windows、macOS Intel、macOS Apple silicon。

| 里程碑 | 狀態 | 本機標籤 | commit | 執行編號 | 測試 Linux | 測試 Windows | 測試 macOS | 建置（Linux、Windows、Intel、Apple silicon） |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| F0 分支與基準 | 完成 | `f0-baseline` | `f847d08` | 51962513865 | 通過 | 通過 | 通過 | 通過、通過、通過、**被取消** |
| F1 配對的訊息與搜尋 | 完成 | `f1-pairing` | `1080305` | 51963247466 | 通過 | 通過 | **被取消** | 全部通過 |
| F2 加入時取名 | 完成 | `f2-name` | `a8b4cfc` | 51964162048 | 通過 | 通過 | 通過 | 通過、通過、通過、**被取消** |
| F3 重設身分與拒絕啟動 | 完成 | `f3-reset` | `664eed6` | 51964949720 | 通過 | **失敗** | **被取消** | 全部通過 |
| F4 日誌 | 完成 | `f4-log` | `7d4276f` | 51966292489 | 通過 | 通過 | 通過 | 通過、通過、通過、**被取消** |
| F5 診斷與位址 | 完成 | `f5-doctor` | `ead6515` | 51967161755 | 通過 | 通過 | 通過 | 通過、通過、通過、**被取消** |
| F6 文件與實測紀錄 | 完成 | `f6-docs` | `f047216` | 51968734838 | 通過 | 通過 | **被取消** | 通過、通過、通過、**被取消** |
| 審查後的修正 | 完成 | `f6-review` | `1e628bd` | 51972470819 | 通過 | 通過 | **被取消** | 通過、通過、通過、**被取消** |
| F7 報告 | 完成 | `f7-report` | 這份報告所在的 commit | 推送之後才會執行 | | | | |

- **被取消的不算通過。** 它們都在排隊滿 15 分鐘後結束，一個步驟都沒有執行：GitHub 沒有分配到 macOS 機器。F1 與 F3 的程式碼都包含在 F4 那次執行中，那次在 macOS 上通過。F6 只有文件，程式碼與 F5 完全相同。
- F3 在 Windows 上失敗，是真正的錯誤，見第 11 節。修正 `7d4276f` 與 F4 一起推送。
- F6 之後，請一個子代理獨立審查了 F1 到 F5 的全部程式碼。它找到 5 個較小的問題，全部確認屬實；修正在「審查後的修正」那一列，見第 11 節。
- 審查後的修正第一次推送（`57fd64d`，51970461711）時，Linux 與 Windows 的「Real service」步驟**失敗**，macOS 的測試**被取消**。那項測試仍然期待整份日誌被保留，它只在 CI 上執行，所以推送之前沒有發現。更正測試之後重新推送。
- F7 就是這份報告所在的 commit，推送之後才會執行，結果無法寫在這裡，請在 GitHub 上看這個分支最後一次的執行。

## 3. 「開發前必須確認」的結果

1. **配對碼過期時，`pair start` 原本顯示什麼。** 以 `aea7850` 的程式在隔離的目錄等滿五分鐘：`Error: the code is no longer valid`，結束代碼 1，沒有說明原因與下一步。新的程式也等滿五分鐘，結果見第 4 節。
2. **沒有開放配對時被要求配對，對方會不會出現事件或通知。** 不會。讀原始碼確認：只在 `gate.rs` 記一行 `DEBUG`。所以搜尋的重試不會打擾任何人。
3. **`identity.key` 與 `state` 不一致時，原本的行為。** 以 `aea7850` 的程式在暫存目錄實際執行：

   | 目錄的內容 | 原本 |
   | --- | --- |
   | 只有 `state` | 拒絕啟動，**但先寫入了一個新的 `identity.key`** |
   | 金鑰屬於另一台裝置 | 拒絕啟動，只寫入 `lock` |
   | 只有金鑰 | 正常啟動。這也是第一次啟動之後的正常狀態 |
   | 金鑰，加上 `state` 較新的備份 | **以空的狀態啟動** |

   第一、二、四種現在都會拒絕，而且不改動任何檔案。
4. **三個平台如何開啟日誌檔。** systemd 的文件說明 `append:` 以附加模式開啟；Windows 的 `FILE_APPEND_DATA` 一定寫在檔案結尾；`man launchd.plist` 沒有說明。因此 daemon 不自己開檔，而是複製到 `daemon.log.1` 之後清空原檔，並在 macOS 與 Linux 上把自己的寫入位置移回開頭。以附加與非附加兩種方式開啟都測試過。
5. **iroh 能不能查詢公用 DNS 的登記狀態。** iroh 1.7.0 沒有這種介面，只有日誌訊息。daemon 從 `Failed to publish to pkarr` 與 `Published endpoint info to pkarr` 得知結果。有一項測試使用真正的發佈程式與本機的伺服器，iroh 改變用詞時會失敗。
6. **能不能取得目前路徑的對方位址。** 可以。`Path::remote_addr()` 傳回 IP 與埠，或 relay 的網址。

## 4. 使用者看得到的變更

### 配對

**區網上沒有任何裝置。** 修改前：

```text
found no device with an open pairing window on the local network; run `rclinc pair start` there, or name the device with --peer
```

修改後：

```text
found no other device on the local network. Devices on different networks cannot see each other: run `rclinc id` on the member, then try again with `--peer <ID>`
```

**發現了，但連不上。** 修改前與上面同一句。修改後，兩台以上與一台：

```text
found 2 other devices on the local network, but could not connect to any of them. A firewall may be in the way; see "Firewall" in the README
found 1 other device on the local network, but could not connect to it. A firewall may be in the way; see "Firewall" in the README
```

**連上了，但沒有開放配對。** 修改前與上面同一句。修改後，兩台以上、一台、另有一台連不上：

```text
connected to 2 devices on the local network, but none of them has an open pairing window. A code works only once and only for five minutes: run `rclinc pair start` on the member again and enter the new code
connected to 1 device on the local network, but it does not have an open pairing window. A code works only once and only for five minutes: run `rclinc pair start` on the member again and enter the new code
connected to 1 device on the local network, but it does not have an open pairing window (1 more could not be reached, perhaps because of a firewall). A code works only once and only for five minutes: run `rclinc pair start` on the member again and enter the new code
```

**指定 `--peer`，但對方沒有開放配對。** 修改前、修改後：

```text
that device has no open pairing window; run `rclinc pair start` there
that device has no open pairing window. A code works only once and only for five minutes: run `rclinc pair start` there again and enter the new code
```

**送出配對碼之後連線中斷。** 修改前、修改後：

```text
cannot reach that device
the connection ended too early; get a new code with `rclinc pair start`
```

**`pair start` 過期。** 結束代碼都是 1。修改前、修改後：

```text
Error: the code is no longer valid
Error: the code has expired; run `rclinc pair start` again to get a new one
```

**`pair start` 的說明**新增下面的文字。在終端機上另有就地更新的 `The code expires in 4:59`，結束時清除：

```text
If it is on another network, run this instead:

    rclinc pair join 123456 --peer <ID>
```

**`pair join` 沒有加 `--name`** 時，成功之後新增一行：

```text
The other members see this device as "device-<ID 的開頭>". Next time, `--name` chooses another name.
```

搜尋期間會每 3 秒重試連不上與沒有開放的裝置，總共仍是 30 秒。配對碼送出之後不會再試第二次。

### 拒絕啟動

修改前是 `the state file is inconsistent`、`the records do not include this device as a member`，或沒有訊息、直接以空的狀態啟動。修改後：

```text
Error: <目錄>/state is there, but identity.key, the key it belongs to, is missing. Nothing has been changed. Put back both files from the same backup, or run `rclinc reset` to start over with a new identity
Error: <目錄>/state belongs to another device than identity.key: its group does not contain this one. Nothing has been changed. Put back both files from the same backup, or run `rclinc reset` to start over with a new identity
Error: <目錄>/state is missing, but this device had one: <備份> is an old copy. It is too old to go on with. Nothing has been changed. Put back both files from the same backup, or run `rclinc reset` to start over with a new identity
```

`doctor` 對同樣的情況新增 `fail  key        the daemon will not start with it: <上面的原因>`。

無法讀取的 `state`，修改前：

```text
Error: <路徑> is not a state file of rclinc
Error: <路徑> is damaged
Error: <路徑> has the unknown format <N>
```

修改後，原因另起一行，分別是 `it is not a state file of rclinc`、`it is damaged` 與 `it has the unknown format <N>`：

```text
Error: cannot use <路徑>

Caused by:
    it is not a state file of rclinc
```

### `rclinc reset`（新指令）

```text
device     <ID> (<名稱>)
data       <目錄>

This deletes identity.key, state. The settings and the log stay.
The device gets a new id. It leaves its group and has to be paired again.

Type "reset" to go on: reset

This device has no identity any more and gets a new one with the next start.
The daemon is running again.

The old id was <ID>.
Unless it has been revoked already, run this on another member:

    rclinc revoke <ID>

To join the group again, run `rclinc pair start` on a member, then here:

    rclinc pair join <code> --name <name>
```

有備份檔時，`This deletes` 那一行也列出它們。其他情況的文字：

```text
No daemon is running. Start it with `rclinc daemon`.
The old id is not known here. `rclinc peers` on another member shows it; revoke it
there with `rclinc revoke <ID>`.
There is nothing to reset: this device has no identity yet.
Error: cancelled; nothing has been changed
Error: nothing has been changed; confirm with --yes, or run this in a terminal
```

依序是：沒有以服務執行、金鑰已經遺失（這時 `device` 那一行是 `not known, because its key is missing`）、沒有身分、輸入了別的文字、沒有終端機也沒有 `--yes`。

`--dry-run` 另外列出每一步：停止服務的指令、`ask the daemon to stop, if one is still running`、`wait until it has ended`、每個檔案的 `remove <路徑>`、啟動服務的指令。

中途失敗時的訊息。有多個原因時，後面的列在 `Caused by:` 底下：

```text
nothing has been deleted
the daemon does not stop
the data directory is still in use; is the daemon stuck?
cannot delete <檔案>; deleted so far: <清單>. Run `rclinc reset` again to complete this
the identity has been deleted, but the service does not start again; try `rclinc service install --replace`
```

沒有刪除任何檔案時會重新啟動服務；連服務也啟動不了時，會加上 `the service has been stopped`；刪除失敗時加上的是 ``the service has been stopped; it starts again when `rclinc reset` is complete``。

### 日誌

`service status` 與 `service install`，修改前、修改後：

```text
log        <路徑>
log        <路徑> (up to 5 MiB, and as much in daemon.log.1)
```

`doctor` 的 `daemon` 建議，修改前、修改後：

```text
There is a service for it. `rclinc service status` shows where its log is.
There is a service for it. `rclinc service status` shows where its log is, which is limited to 5 MiB and one older file.
```

日誌內，相依套件的重複訊息原本每次都寫。現在同一行程式碼每分鐘最多 5 次，之後以一行代替：

```text
left out <N> more messages like the last ones of <模組>
```

### 診斷與位址

| 位置 | 修改前 | 修改後 |
| --- | --- | --- |
| `status`、`peers`，直連 | `online (direct, 11.0 ms)` | `online (direct, <IP>:<port>, 11.0 ms)` |
| `status`、`peers`，relay | `online (relay, 85.0 ms)` | `online (relay, <relay 的主機名稱>, 85.0 ms)` |
| `doctor` 的成員，直連 | `… is connected directly` | `… is connected directly, <IP>:<port>` |
| `doctor` 的成員，relay | `… is connected through a relay` | `… is connected through a relay, <relay 的主機名稱>` |
| `--json` | — | 每個成員多了 `path_address`；`doctor` 多了名為 `dns` 的檢查 |

`status` 在公用服務連不上時新增一行：

```text
public     NOT REACHABLE, so devices in other networks may not find this one; see `rclinc doctor`
```

`doctor` 新增檢查 `dns`。`ok` 的三種文字：

```text
the public DNS service is not used
this device is registered with the public DNS service
not known yet whether the public DNS service can be reached
```

`warn` 的文字與建議：

```text
this computer CANNOT REACH the public DNS service. Perhaps there is no internet connection, or a firewall or security software blocks it. Devices in the same local network still find each other, but those in other networks may not find this one
If your devices are always in the same local network, turn off `discovery.dns` and the relay in `config.toml`. Otherwise use a relay of your own, or tell where the others are with `rclinc peers set-addr`. On a computer of a company, ask its IT department first.
```

`doctor` 的 `network` 在 relay 沒有連上時，後面加上同樣的說明（從 `Perhaps` 開始），建議也換成上面這一則。它原本的建議是：

```text
Devices in other networks may not be reachable. Look at the internet connection, or whether something blocks the relay.
```

## 5. 測試結果

「Tests」步驟。基準是 `aea7850` 的 51775851131。最後的 Linux 與 Windows 是 51972470819；**macOS 是同一份程式碼（`1e628bd`）在開發機上的結果**，因為那次的 macOS 被取消。CI 上最後一次通過的 macOS 是 F5 的 51967161755，有 332 項，少了審查後新增的 4 項：

| 平台 | 基準 | 最後 | 增加 | 預設忽略（基準、最後） |
| --- | --- | --- | --- | --- |
| macOS | 302 | 336 | 34 | 9、9 |
| Linux | 299 | 333 | 34 | 11、11 |
| Windows | 282 | 316 | 34 | 9、9 |

沒有失敗。各平台數量不同的原因見 `docs/TEST-COVERAGE.md`。

F1 到 F5 新增的測試，以及審查後新增的 4 項，都包含在內。預設忽略的測試與基準相同，沒有新增：

| 測試 | 忽略的原因 | 這次是否執行過 |
| --- | --- | --- |
| 真實剪貼簿的 4 項（其中 1 項只在 Linux） | 會覆蓋真實的剪貼簿 | 在 CI 上另外執行，通過。開發機上沒有 |
| `the_service_starts_and_stops_the_daemon` | 會改變這台電腦登入時啟動的程式 | 在三個平台的 CI 上另外執行，通過；這次加上了已滿的日誌與 `reset`。開發機上沒有 |
| `a_notice_travels_over_the_session_bus` | 會取代桌面接收通知 | 在 Linux 的 CI 上另外執行，通過 |
| `a_wrong_address_does_not_keep_a_device_from_being_found`、`a_wrong_address_can_be_corrected` | 各要一分多鐘 | F6 提交之後在開發機上執行，通過 |
| `devices_find_each_other_through_mdns`、`a_code_is_enough_to_find_the_right_device`、`three_devices_from_pairing_to_revocation` | 需要 multicast | **沒有。** 在開發機上會找到您正在使用的 rclinc |

每次推送之前，格式、clippy、跨平台檢查、整組測試、指令稿與 GNOME 擴充套件的測試都在開發機上通過。

## 6. 安全不變量

來源與第 5 節的表相同。「—」表示這個平台沒有這項測試。

**S23**，三種情況都拒絕啟動，並比對目錄的內容沒有改變：

| 編號 | 測試 | macOS | Linux | Windows |
| --- | --- | --- | --- | --- |
| S23 | `invariant_s23_a_key_whose_state_is_only_a_backup_is_refused` | 通過 | 通過 | 通過 |
|  | `invariant_s23_a_state_without_its_key_is_refused` | 通過 | 通過 | 通過 |
|  | `invariant_s23_the_state_of_another_device_is_refused` | 通過 | 通過 | 通過 |

第三種（只有金鑰，但留有備份）的行為由 F3 決定：備份能證明這台裝置有過 `state` 時拒絕啟動。唯一可能被改動的是日誌：daemon 啟動時若 `daemon.log` 已經超過 5 MiB，會先輪替，再檢查金鑰。

**既有不變量的延伸：**

| 編號 | 內容 | 測試 | macOS | Linux | Windows |
| --- | --- | --- | --- | --- | --- |
| S2 | 輪替後的兩份日誌 | `invariant_s2_neither_log_contains_texts_when_it_starts_over` | 通過 | 通過 | 通過 |
| S9 | 重試不會第二次送出配對碼 | `invariant_s9_a_search_never_enters_the_code_twice` | 通過 | 通過 | 通過 |
| S9 | 第一次猜錯就結束搜尋 | `invariant_s9_the_search_ends_with_the_first_wrong_guess` | 通過 | 通過 | 通過 |
| S18 | `reset` 的輸出也不含剪貼簿內容 | `invariant_s18_notices_and_reports_contain_no_clipboard_text` | 通過 | 通過 | 通過 |
| S19 | `--name` 指定的名稱仍然只是文字 | `invariant_s19_a_name_chosen_when_joining_stays_a_name` | 通過 | 通過 | 通過 |

**全部的不變量：**

| 編號 | 測試 | macOS | Linux | Windows |
| --- | --- | --- | --- | --- |
| S1 | `invariant_s1_no_clipboard_text_on_disk` | 通過 | 通過 | 通過 |
| S2 | `invariant_s2_neither_log_contains_texts_when_it_starts_over` | 通過 | 通過 | 通過 |
|  | `invariant_s2_no_clipboard_text_in_logs` | 通過 | 通過 | 通過 |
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
| S9 | `invariant_s9_a_search_never_enters_the_code_twice` | 通過 | 通過 | 通過 |
|  | `invariant_s9_a_wrong_code_is_reported_and_voids_the_code` | 通過 | 通過 | 通過 |
|  | `invariant_s9_closed_window_refuses_everything` | 通過 | 通過 | 通過 |
|  | `invariant_s9_code_is_void_after_one_wrong_guess` | 通過 | 通過 | 通過 |
|  | `invariant_s9_code_is_void_after_success` | 通過 | 通過 | 通過 |
|  | `invariant_s9_nothing_is_accepted_without_a_window` | 通過 | 通過 | 通過 |
|  | `invariant_s9_the_search_ends_with_the_first_wrong_guess` | 通過 | 通過 | 通過 |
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
| S19 | `invariant_s19_a_name_chosen_when_joining_stays_a_name` | 通過 | 通過 | 通過 |
|  | `invariant_s19_a_name_stays_in_the_details` | 通過 | 通過 | 通過 |
|  | `invariant_s19_applescript_gets_the_texts_unchanged` | 通過 | — | — |
|  | `invariant_s19_names_are_only_arguments_of_the_script` | 通過 | 通過 | 通過 |
|  | `invariant_s19_terminal_output_has_no_control_characters` | 通過 | 通過 | 通過 |
|  | `invariant_s19_the_desktop_gets_names_as_plain_text` | 通過 | 通過 | — |
|  | `invariant_s19_the_menu_shows_no_control_characters` | 通過 | 通過 | 通過 |
| S23 | `invariant_s23_a_key_whose_state_is_only_a_backup_is_refused` | 通過 | 通過 | 通過 |
|  | `invariant_s23_a_state_without_its_key_is_refused` | 通過 | 通過 | 通過 |
|  | `invariant_s23_the_state_of_another_device_is_refused` | 通過 | 通過 | 通過 |

## 7. 與本文件不同之處

偏離工作規則：

- **F1 推送時，還沒有讀到 F0 的 CI 結果。** F0 只有文件。它在三個平台的測試後來都通過。
- **F3 沒有單獨在 Windows 上通過，F4 卻已經開始。** 讀到 F3 的失敗時 F4 已經提交，因此修正放在 F4 之後的 commit，兩者一起推送。`f4-log` 標籤打在這個修正上。

設計上的選擇，理由都在 `docs/DECISIONS.md`：

- 「同一來源」的重複訊息以同一行程式碼計算，不是同一個模組。否則五則不同的訊息會被當成重複。
- 只有金鑰而沒有 `state` 時，只有留下的備份包含這台裝置才拒絕。否則每一台新裝置都無法第一次啟動。
- `reset` 停止並重新啟動服務，不移除也不重新安裝它。
- 連不上 relay 仍由 `doctor` 的 `network` 回報，沒有放進新的 `dns`，以免同一件事警告兩次。
- 連續失敗三次才算公用 DNS 被擋；`status` 在 daemon 啟動 30 秒之後才回報缺少的 relay。

規格要求改變成員那一行的輸出，因此修改了三處既有測試的斷言：`cli.rs` 與 `doctor.rs` 的單元測試，以及 `tests/cli.rs`。F5 的 commit 訊息有說明。其他既有的斷言沒有改變，只有配合函式的新參數調整過呼叫方式。

## 8. 卡住的項目

無。

## 9. 未經執行驗證的部分

- **`rclinc reset` 在您的電腦上。** 對真實的 launchd、systemd 與 Windows 登錄機碼，只在 CI 的虛擬機以 `--yes` 執行過。輸入 `reset` 確認的方式只在虛擬終端機、沒有服務的情況下執行過。
- **日誌輪替在 launchd 與 systemd 下長時間執行。** CI 上只有啟動時就已滿的一次輪替。執行中途的輪替只在自動化測試中，以直接啟動的程式發生過。
- **新訊息在真實的網路上是否出現在正確的時機。** 三種搜尋結果的測試以替身代替 mDNS，沒有以真實的防火牆與區網執行過。連 mDNS 一起擋下的防火牆，預期會顯示「沒有任何裝置」那一則。
- **審查後的修正在 macOS 的 CI 上。** 寫這份報告時只在這台 Mac 與 Linux、Windows 的 CI 上通過。對真實 launchd 服務的測試，最後一次通過是在 F5 的程式碼上。請看這個分支最後一次的執行。
- **真的被安全軟體阻擋時的 `dns` 警告。** 測試中是連線立刻被拒絕。安全軟體若讓連線一直等待，警告應該會比較晚出現。
- 內容實際經由公用 relay 傳送，以及畫面上公用 relay 主機名稱的樣子。
- Windows 的實機：全部。
- 倒數計時在真正的終端機程式中的樣子；只在 macOS 的虛擬終端機看過。
- 一台新版、一台 `aea7850` 互相同步。協定沒有改變，預期可以，但沒有執行過。
- `docs/VERIFY.md` 第 15 部分標為「未執行」的步驟。

## 10. 新增或變更的相依套件

沒有新的套件，也沒有版本改變。`rclinc-net` 現在直接使用工作區原本就有的 `tracing-subscriber`，用來讀取 iroh 的日誌事件。

## 11. 過程中另外發現的問題

已修正：

- **只有 `state` 時，舊版會先寫入新的 `identity.key` 才失敗。** 之後看起來就像金鑰屬於另一台裝置，原因更難判斷。
- **只有金鑰與備份時，舊版會以空的狀態啟動**，也就是悄悄離開群組。
- **Windows 上，資料目錄含有中文等字元時，`reset` 之後 daemon 沒有重新啟動。** `reg` 無法可靠地輸出這些字元，程式因此認不出自己的服務。只存在於 F3，由 CI 的真實服務測試發現。
- 配對碼送出之後連線中斷，原本顯示 `cannot reach that device`，會讓人以為可以用同一個配對碼再試一次。

由獨立審查找到，都只存在於這個分支，沒有在您的電腦上發生過。每一個都先寫出會失敗的測試，再修正：

- **更新前就很大的日誌會整份複製到 `daemon.log.1`。** 舊版沒有上限，檔案可能有好幾 GB。現在只保留最後 5 MiB。
- **`reset` 等待您確認時，daemon 若剛好第一次儲存 `state`，那個檔案會留下來**，之後 daemon 拒絕啟動。現在停止 daemon 之後會重新列出檔案。
- **對預設目錄執行 `reset`，可能停止一個手寫的、明明指定了別的目錄的服務。** 現在只要服務提到 `--data-dir` 而程式看不懂，就不會動它。
- **Windows 上，`reset` 可能啟動一個原本沒有在執行的 daemon。**
- **名稱不一致。** 配對在最後一刻中斷後再試一次時，`pair start` 會顯示第二次的名稱，而群組記得的是第一次的；另外，等待配對期間執行 `init` 的裝置，名稱可能被改掉。

沒有修正：

- **配對在最後一刻中斷，再以不同的 `--name` 重試時，群組保留第一次的名稱。** 新裝置自己的 `status` 會顯示第二次的名稱，也沒有提示。很少見；要改名就撤銷後以 `reset` 重新加入。
- **`status` 與 `peers` 現在會顯示其他裝置的 IP 位址，而它們沒有 `--redact`。** 要公開貼出時，請使用 `rclinc doctor --redact`。
- GitHub 上的 macOS 機器常常分配不到，排隊 15 分鐘就會取消。發佈時要預留時間。
