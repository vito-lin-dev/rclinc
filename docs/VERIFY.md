# 驗收清單

這份清單給專案擁有者使用，內容是開發過程中無法執行、需要真實環境才能確認的項目。**標為「預期」的內容都是依程式碼推定的；已經在真實環境看過的，列在[目前的實測結果](#目前的實測結果)**；其中 `status`、`history`、`peers` 的輸出格式，以及第 1、7、8、9、15 部分中註明的指令，以 `backend = "none"` 的隔離設定實際執行過。

各部分互相獨立，建議從第 1 部分開始。已經在使用 rclinc 的電腦，先做[第 14 部分](#14-從舊版升級)。

| 部分 | 需要的環境 | 會不會離開本機 |
| --- | --- | --- |
| [1. macOS 後端](#1-macos-後端) | 這台 Mac | 剪貼簿內容不會；mDNS 會在區網廣播裝置 ID |
| [2. 同一區網的兩台機器](#2-同一區網的兩台機器) | 兩台機器 | 只在區網內 |
| [3. 跨網路](#3-跨網路) | 兩個不同網路上的機器 | 會用到 iroh 的公用 DNS 與 relay |
| [4. Linux](#4-linux) | GNOME 46，另加一個其他桌面 | 只在本機 |
| [5. Windows](#5-windows) | Windows 10 或 11，兩個使用者帳號 | 只在本機 |
| [6. 自動啟動](#6-自動啟動) | 改為第 11 部分 | |
| [7. 只用位址提示的私有網路](#7-只用位址提示的私有網路) | 兩台機器 | 只在區網內 |
| [8. 暫停與同步方向](#8-暫停與同步方向) | 兩台已配對的機器 | 依您的設定 |
| [9. 從歷史取回](#9-從歷史取回) | 兩台已配對的機器 | 依您的設定 |
| [10. 各種安裝方式](#10-各種安裝方式) | 任何一台 | 從 GitHub 與 crates.io 下載 |
| [11. 以 `service install` 自動啟動](#11-以-service-install-自動啟動) | macOS、Linux、Windows | 依您的設定 |
| [12. 歷史選單](#12-歷史選單) | 一台，最好另有一台已配對 | 依您的設定 |
| [13. 桌面通知](#13-桌面通知) | macOS 或 Linux 桌面，兩台裝置 | 依您的設定 |
| [14. 從舊版升級](#14-從舊版升級) | 已經在使用 rclinc 的電腦 | 依您的設定 |
| [15. 發佈前修正的實測](#15-發佈前修正的實測) | 兩台機器，最好能換網路 | 依您的設定 |
| [16. 從安裝檔開始使用圖形介面](#16-從安裝檔開始使用圖形介面) | 三個平台，最好是沒有裝過 rclinc 的電腦 | 依您的設定 |
| [17. 圖形介面的通知](#17-圖形介面的通知) | 兩台已配對的裝置 | 依您的設定 |
| [18. 兩種語言](#18-兩種語言) | 一台 | 不會 |
| [19. 把使用中的電腦連接到其他裝置](#19-把使用中的電腦連接到其他裝置) | 兩台，最好三台 | 依您的設定 |
| [20. 0.1.1 的更新提醒與相容](#20-011-的更新提醒與相容) | 兩台，一台留在 0.1.0 | 會連到 `api.github.com` |
| [21. 圖片同步](#21-圖片同步) | 兩台，一台先留在 0.1.1 | 依您的設定；圖片只到您自己的裝置 |
| [22. Android](#22-android)：從「[前十分鐘](#前十分鐘)」開始 | 一支手機與一台電腦 | 依您的設定 |

## 目前的實測結果

### 2026-12-27：從 Releases 下載候選版 `v0.1.0-rc.1`

由專案擁有者執行，檔案由 `Release` 流程從 `b04dcd7` 建置。**不包含之後加入的「把這台連接到我的其他裝置」**，那要做[第 19 部分](#19-把使用中的電腦連接到其他裝置)。

| 項目 | 結果 |
| --- | --- |
| 校驗碼 | 九個檔案都是 `OK` |
| Ubuntu，GNOME 46，`.deb` | 以 `sudo apt install --reinstall` 更新成功。版本號與已安裝的相同，所以需要 `--reinstall`。執行 `rclinc service install --replace` 之後，`service status` 的 `program` 是 `/usr/bin/rclinc` |
| macOS 27.2.1（Apple silicon），`.dmg` | 第一次開啟被擋下，放行後可以使用。背景服務執行 `/Applications/rclinc.app/Contents/MacOS/rclinc` |
| Intel 的 Mac、AppImage、命令列的壓縮檔、Homebrew | 沒有測 |
| 實體的 Windows 電腦 | 沒有測，短期內也不會有 |

macOS 的警告原文是 `"rclinc.app" Not Opened`，以及 `Apple could not verify "rclinc.app" is free of malware that may harm your Mac or compromise your privacy.`（[截圖](images/macos-not-opened.png)）。從 Applications 開啟時有 **Move to Trash** 與 **Done** 兩個按鈕；在磁碟映像檔裡直接開啟時只有 **Done**。

過程中遇到三個問題，安裝說明已經寫進避免的方法：

1. 放行之前在終端機執行應用程式裡的 `rclinc`，只顯示 `Killed: 9`。之後 Applications 裡的應用程式不見了，最可能是在警告中按了 Move to Trash，沒有確認。
2. 沒有拖到 Applications，直接在磁碟映像檔的視窗裡開啟。
3. 舊版還在執行時就安裝新版，看到的仍然是舊版的視窗。

### 2026-12-27：更新 macOS 與 Linux

同一台 macOS 27.2.1（Apple silicon）與 GNOME 的 Linux，在同一個區網，從 `aea7850` 更新到 `c9da3b9`，都以 `cargo install --rev` 安裝。這個 commit 的 CI 在 Linux 與 Windows 通過；**macOS 的測試排不到機器，沒有執行**，由專案擁有者決定略過。Linux 上的步驟由專案擁有者操作。

| 項目 | 結果 |
| --- | --- |
| 停止服務、備份資料目錄、重新啟動 | 兩台都成功 |
| 安裝新版，再執行 `rclinc service install --replace` | 兩台都成功。身分、群組與成員不變，不需要重新配對 |
| `rclinc doctor` | 兩台全部是 `ok`。Mac 剛啟動時 `network` 有一次 `relay NOT CONNECTED` 的 `warn`，幾秒後消失 |
| 新版 Mac 與舊版 Linux 同步 | 成功，兩個方向都以真實剪貼簿複製 |
| 兩台都是新版，Linux 到 Mac | 成功，以 `rclinc push` 送出。反方向沒有測 |
| GNOME 擴充套件 | 兩個版本之間沒有變更，沒有更新；`doctor` 顯示相符 |

配對訊息、過期、`--name` 與 `reset` 只以這台 Mac 上的測試裝置測過，見[第 15 部分](#15-發佈前修正的實測)。它們使用暫存資料目錄與 `backend = "none"`，以 mDNS 在區網上找到彼此，並自成一個群組。

### 2026-12-27：Windows 虛擬機

**這是虛擬機，不是實體 Windows 電腦。** Mac（Apple silicon）上的 UTM 執行 Windows 11 專業版 26H2（ARM64），以模擬方式執行 x64 的 release 版，版本是 `0d18c75`。另一台裝置是同一台 Mac 上的隔離 daemon，使用獨立的資料目錄，`backend = "none"`，所以 Mac 端的文字以 `rclinc push` 送出、以 `rclinc history --show` 查看，沒有經過 Mac 的剪貼簿。兩邊都關閉 mDNS、公用 DNS 與 relay。

UTM 的剪貼簿共享由 VM 內的 `SPICE VDAgent` 服務負責。系統事件紀錄顯示，它在 2026-12-26 22:59 安裝，23:03 停用；第一次桌面剪貼簿測試是 23:52，所以先前的測試都不受影響。這次測試前再確認過：服務是停用的，rclinc 沒有執行時，在 Mac 複製的文字沒有出現在 VM，反方向也沒有。

| 項目 | 結果 |
| --- | --- |
| rclinc 執行時其他程式能不能複製（`scripts/windows/clipboard-contention.ps1`，各 30 次） | 修正前（`aea7850`，debug 版）：`Set-Clipboard` 失敗 25 次，.NET 失敗 18 次。修正後：都是 0 次，與沒有 rclinc 時相同 |
| `Set-Clipboard` 與 .NET 複製各 20 次 | 全部成功，每一筆都進入歷史並送到 Mac |
| 敏感內容計數 | Windows 定義的三種標記各複製一次，`sensitive` 各加一（修正前會加二），歷史中沒有那些文字。以測試程式標記，不是真正的密碼管理工具 |
| Windows 到 Mac，多行文字 | `\r\n` 變成 `\n`，單獨的 `\r`、中文、emoji 與 Tab 不變。Windows 自己的剪貼簿沒有被改動 |
| Mac 到 Windows，多行文字 | `\n` 在剪貼簿上是 `\r\n`，原本就是 `\r\n` 的沒有變成 `\r\r\n` |
| Mac 送出的文字本身含有 `\r\n` | 沒有回圈：兩邊各只有一筆，剪貼簿沒有再被寫入。在 Windows 把同樣的內容再複製一次，仍是同一筆 |
| 記事本 | Ctrl+V 貼上多行文字，再以 Ctrl+C 複製，仍是同一筆；加上一行之後是新的一筆，存檔的換行是 `\r\n` |
| 超過 1 MiB | 沒有同步，`too large` 加一 |
| 配對與連線 | 以配對碼加 `--peer <ID>@<IP>:<埠>` 成功，`direct`，約 2 到 14 毫秒 |
| 重新開機後自動啟動 | 成功。`rclinc service install` 之後重新開機，VM 自動登入，daemon 在開機約 20 秒後啟動並自己連回 Mac，兩個方向都能同步 |

2026-12-26 在同一台 VM 上以修正前的版本 `aea7850` 測過，之後沒有重做：第二個一般帳號無法使用 daemon 的控制通道，也讀不到 `identity.key`。

**公用網路會擋連入。** VM 的網路被 Windows 歸類為公用網路。Mac 主動連 Windows 會失敗，由 Windows 主動連 Mac 則成功。見 README 的「Firewall」。

沒有測到：實體 Windows 電腦、原生 ARM64 版、x64 的 Windows、不同網路之間、經由 relay、mDNS、允許連入之後由對方撥入、瀏覽器與 Office、真正的密碼管理工具、Win+V 與 `exclude_from_history`、需要輸入密碼的登入、登出再登入。

### 2026-12-26

由專案擁有者提供。一台 macOS 27.2.1（Apple silicon）與一台 GNOME Shell 46.0 的 Linux，兩台都以 `cargo install --rev aea7850` 安裝，也就是發佈前修正**之前**的版本。

| 項目 | 結果 |
| --- | --- |
| 跨網路配對與雙向同步 | 成功。兩台在不同的家用網路，對外 IP 不同；以 `--peer <ID>` 配對，路徑是 `direct`，延遲約 35 到 100 毫秒 |
| 換網路後恢復 | 成功。Mac 換到另一個 Wi-Fi 之後，不需要重新配對 |
| 沒有外網的區網 | 成功。兩台連到沒有對外網路的手機熱點，可以雙向同步 |
| 只用配對碼的區網配對 | 成功。兩台在同一個熱點，不加 `--peer` |
| 機密內容過濾 | 成功。兩台的 `dropped` 各自記錄到 3 筆 `sensitive`，另一台的歷史沒有那些內容。沒有記錄使用的密碼管理工具 |
| 暫停與恢復 | 成功。暫停期間複製的文字，恢復後另一台沒有收到。兩個方向都測過 |
| 歷史選單 `rclinc pick` | 成功。兩台都可以選取並貼出 |
| 桌面通知 `rclinc doctor --notify` | 兩台都看得到 |
| 撤銷後以新身分重新加入 | 成功。當時是手動刪除檔案，不是用 `rclinc reset` |
| `rclinc service install --replace` | 兩台都成功。登出再登入之後 daemon 自動啟動，`rclinc doctor` 全部是 `ok`，可以同步 |
| 睡眠後恢復 | 成功。Mac 睡眠約五分鐘，喚醒後補上期間在 Linux 複製的文字 |
| GNOME 擴充套件的版本檢查 | 成功。更新前 `doctor` 顯示 `warn`，更新並重新登入後顯示 `ok` |

沒有通過或沒有測到：

- **內容實際經由 relay 傳送：沒有觀察到。** 每一次都成功建立直連。
- **Windows：仍然沒有實體電腦的結果。** 在一台公司管理的電腦上嘗試時，Symantec Endpoint Protection 切斷了對 `dns.iroh.link` 的連線，並顯示 `[SID: 29565] URL Reputation: Webpulse Bad Reputation Domain Request` 的警告。測試在配對之前停止，沒有同步過任何內容。

### 2026-12-25

一台 macOS 27.2.1（Apple silicon）與一台 GNOME Shell 46.0 的 Linux，在同一個區網，使用預設設定。

| 項目 | 結果 |
| --- | --- |
| 在 Linux 上編譯並安裝執行檔 | 成功。`scripts/check.sh` 沒有在 Linux 上執行 |
| 以六位數配對碼配對，靠 mDNS 找到對方 | 成功 |
| 連線方式 | `direct`，4.6 到 9.7 毫秒 |
| Linux 複製，Mac 貼上 | 成功 |
| Mac 複製，Linux 貼上 | 成功。在 GNOME 的終端機要按 Ctrl+Shift+V |
| macOS 後端 | `macos (ok)` |
| GNOME 後端與擴充套件 | `gnome (ok)` |
| launchd 設定 | 載入成功，daemon 正常執行 |
| systemd 設定 | 啟用成功，`active`，後端仍是 `gnome (ok)` |
| macOS 過濾機密內容 | 成功。以第 1 部分第 10 步的測試文字，`sensitive` 加一，兩台的歷史都沒有那段文字。沒有用真正的密碼管理工具試過 |
| GNOME 過濾機密內容 | 專案擁有者回報通過。沒有記錄使用的密碼管理工具與輸出 |
| GNOME 鎖定螢幕 | 出現一次 `degraded`，錯誤是找不到擴充套件的 D-Bus 物件；之後恢復為 `gnome (ok)`。與 GNOME 在鎖定時停用擴充套件的行為相符，但沒有確認當時螢幕是否鎖定 |

過程中發現：

- **在 Linux 從 SSH 或文字主控台啟動時，剪貼簿是 `none (ok)`。** 那裡沒有圖形桌面的環境變數。要從桌面上的終端機或以 systemd 設定啟動。
- **macOS 的區域網路權限。** 由 launchd 啟動時，頭兩秒出現 4 行 `error sending mDNS: No route to host`，之後沒有再出現。「系統設定 → 隱私權與安全性 → 區域網路」中的 `rclinc` 事後確認是開啟的。依 [Apple 的說明](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy)，從終端機執行的程式自動獲准，launchd agent 則需要允許。警告是不是因此而來，沒有進一步確認。
- **新舊版本不能混用控制指令。** 執行中的 daemon 是第一版、指令是第二階段時，`rclinc status` 會回報 `the daemon did not answer properly`。更新後要重新啟動 daemon。

專案擁有者另外回報（macOS 27.2.1、Apple silicon、在本機編譯且沒有簽章的執行檔）：手動啟動與由 launchd 啟動時，都沒有出現防火牆或剪貼簿的詢問，重新編譯並更換執行檔之後也沒有；這台 Mac 與同一個區網的 Linux 可以雙向同步。**這不能說明兩件事：連線是由哪一方撥出的，以及從網路下載的執行檔會怎麼樣。**

macOS 與 GNOME 的兩次都還沒有實測：強制結束後的自動重啟、經由 relay 傳送、X11、其他 Wayland 桌面、Windows（後來在虛擬機測過，見上面）、第 1 部分的隔離測試、第 7 部分、第 10 部分中 `cargo install` 以外的方式，以及第 8、9、11 到 14 部分中上面沒有列出的步驟。發佈前的修正（第 15 部分）後來在一台 Mac 上以測試裝置試過，還沒有在兩台機器之間試過。

## 失敗時要收集的資訊

每一部分都一樣，把下列輸出存下來：

```bash
rclinc doctor --redact
```

```bash
rclinc status
```

```bash
rclinc events
```

`doctor` 會指出常見的問題與處理方式。只有它的輸出經過遮蔽，仍請先看過再公開。

再以較詳細的日誌重新啟動 daemon，重現一次問題：

```bash
RCLINC_LOG=info,rclinc_net=debug,rclinc_daemon=debug rclinc daemon 2> rclinc-debug.log
```

若問題在連線，還需要 iroh 的訊息。只設定 `RCLINC_LOG=debug` 看不到它們，必須另外設定 `RCLINC_LOG_DEPENDENCIES=debug`。量很大：

```bash
RCLINC_LOG=debug RCLINC_LOG_DEPENDENCIES=debug rclinc daemon 2> rclinc-debug.log
```

這時 daemon 一啟動就會警告：這份日誌含有其他套件的除錯訊息，分享之前要先檢查。

- 日誌與 `events` 不含剪貼簿文字，但含有裝置 ID、裝置名稱與 IP 位址。公開貼出之前請先遮蔽。
- **不要**附上 `history --show` 的輸出，也不要附上資料目錄裡的 `identity.key`。
- 使用 `--data-dir` 啟動的 daemon，上面的指令也要加上同樣的 `--data-dir`。

---

## 1. macOS 後端

**開始之前，先確認剪貼簿裡沒有密碼或其他私人內容。** 過程會讀取並覆蓋剪貼簿。

做法是在這台 Mac 上啟動兩個 daemon：`a` 使用真實剪貼簿，`b` 沒有剪貼簿，只用來看對方收到什麼。兩者之間只走 loopback，DNS 與 relay 都關閉，所以剪貼簿內容不會離開這台 Mac。

### 前置條件

- 在專案目錄執行，三個終端機分頁。
- 其他 `rclinc` daemon 都已停止。

### 步驟

1. 先把剪貼簿換成無害的內容，再建置：

   ```bash
   printf 'before the start' | pbcopy
   ```

   ```bash
   cargo build --release
   ```

2. 準備兩個資料目錄：

   ```bash
   mkdir -p target/verify/a target/verify/b
   ```

   ```bash
   printf '[clipboard]\nbackend = "macos"\n[discovery]\ndns = false\n[relay]\nmode = "disabled"\n[network]\nbind = "127.0.0.1:0"\n' > target/verify/a/config.toml
   ```

   ```bash
   sed 's/"macos"/"none"/' target/verify/a/config.toml > target/verify/b/config.toml
   ```

   確認 `b` 的設定是 `backend = "none"`，兩份都有 `dns = false`、`mode = "disabled"` 與 `127.0.0.1:0`：

   ```bash
   cat target/verify/a/config.toml target/verify/b/config.toml
   ```

   ```bash
   target/release/rclinc --data-dir target/verify/a init --name mac-a
   ```

3. 終端機 1，會停在前景：

   ```bash
   target/release/rclinc --data-dir target/verify/a daemon
   ```

   預期：出現 `daemon started`。macOS 可能詢問是否允許讀取剪貼簿，或是否允許連入連線。**請記下有沒有詢問、何時出現、完整的文字**；第一項請選擇允許。

4. 終端機 2，會停在前景：

   ```bash
   target/release/rclinc --data-dir target/verify/b daemon
   ```

5. 之後都在終端機 3。查看狀態：

   ```bash
   target/release/rclinc --data-dir target/verify/a status
   ```

   預期：`clipboard  macos (ok)`、`history    0 entries`。啟動前就在剪貼簿裡的內容不會被分享。若顯示 `degraded`，請記下括號內的原因。

6. 配對：

   ```bash
   target/release/rclinc --data-dir target/verify/a peers add "$(target/release/rclinc --data-dir target/verify/b id)" --name mac-b
   ```

   ```bash
   target/release/rclinc --data-dir target/verify/b join "$(target/release/rclinc --data-dir target/verify/a id)"
   ```

   等 10 秒再查看：

   ```bash
   target/release/rclinc --data-dir target/verify/a status
   ```

   預期有這兩行，毫秒數會不同：

   ```text
   group      2 members, 1 of them connected
   member     mac-b  online (direct, 192.0.2.7:7420, 0.4 ms)
   ```

7. 複製會同步出去。macOS 後端每半秒檢查一次，所以等兩秒：

   ```bash
   printf 'verify: copied' | pbcopy; sleep 2; target/release/rclinc --data-dir target/verify/b history --show
   ```

   預期：第一筆的下一行是 `verify: copied`。再從一個一般的 App（例如「文字編輯」）複製一段文字，用同樣的 `history --show` 確認。

8. 收到的文字會寫進剪貼簿：

   ```bash
   printf 'verify: received' | target/release/rclinc --data-dir target/verify/b push; sleep 2; pbpaste; echo
   ```

   預期：`verify: received`。

9. 沒有回圈：

   ```bash
   target/release/rclinc --data-dir target/verify/a history --show
   ```

   預期：`verify: received` 只出現一次，而且來源是 `mac-b`。

10. 標為機密的內容不會分享。這個指令模仿密碼管理工具，在剪貼簿放入帶有 `org.nspasteboard.ConcealedType` 標記的文字：

    ```bash
    osascript -l JavaScript -e 'ObjC.import("AppKit"); const p = $.NSPasteboard.generalPasteboard; p.clearContents; p.setStringForType("verify: secret", "public.utf8-plain-text"); p.setStringForType("", "org.nspasteboard.ConcealedType"); "done"'; sleep 2; target/release/rclinc --data-dir target/verify/a status
    ```

    預期：`dropped    1 sensitive, 0 too large`，而且 `b` 的歷史沒有這段文字。用下面的指令檢查，預期為 `0`。它只比對整行相同的內容，因為複製這些指令時，指令本身也會進入歷史：

    ```bash
    target/release/rclinc --data-dir target/verify/b history --show | grep -cxE '[[:space:]]*verify: secret[[:space:]]*'
    ```

    若您使用密碼管理工具，再用一組**不重要的**密碼試一次。

11. 清除：

    ```bash
    target/release/rclinc --data-dir target/verify/a clear; sleep 1; target/release/rclinc --data-dir target/verify/b history
    ```

    預期：沒有任何輸出。`pbpaste` 仍然是最後的內容；清除歷史不會動剪貼簿。

12. 在終端機 1 與 2 按 Ctrl-C。預期出現 `daemon stopped`。然後執行自動化的真實剪貼簿測試，它會覆蓋剪貼簿：

    ```bash
    RCLINC_REAL_CLIPBOARD=1 cargo test -p rclinc-clipboard --test real_clipboard -- --ignored
    ```

    預期：`1 passed`。

13. 刪除測試資料：

    ```bash
    rm -r target/verify
    ```

### 失敗時另外收集

- 「系統設定 → 隱私權與安全性 → 從其他 App 貼上」裡有沒有 `rclinc` 或終端機，以及它的設定。
- macOS 版本：`sw_vers`。

---

## 2. 同一區網的兩台機器

### 前置條件

- 兩台機器在同一個區網，而且路由器沒有隔離無線裝置（訪客網路通常會隔離）。
- 兩台都建置好 `rclinc`，並放在 `PATH` 中。
- 剪貼簿會真的同步，先確認裡面沒有私人內容。
- 為了讓這一部分只留在區網內，兩台都在資料目錄（位置見 README）建立 `config.toml`：

  ```toml
  [discovery]
  dns = false

  [relay]
  mode = "disabled"

  [network]
  bind = "0.0.0.0:7420"
  ```

### 步驟

1. 第一台：

   ```bash
   rclinc init --name first
   ```

2. 兩台各自在一個終端機執行，會停在前景：

   ```bash
   rclinc daemon
   ```

   若系統詢問是否允許連入連線，請允許，並記下詢問的文字。

3. 第一台，在另一個終端機：

   ```bash
   rclinc pair start
   ```

   預期：顯示 `rclinc pair join <六位數>` 並等待。

4. 第二台，五分鐘內輸入畫面上的六位數：

   ```bash
   rclinc pair join 123456
   ```

   預期：第二台顯示 `paired, joining the group through …`，第一台顯示 `added …` 並結束。

5. 10 秒內，在兩台各自查看：

   ```bash
   rclinc status
   ```

   預期：`2 members, 1 of them connected`，而且對方那一行是 `online (direct, <IP>:<port>, … ms)`。這裡關閉了 relay，所以不應該出現 `relay`。

6. 在每一台複製一段文字，到另一台貼上。

7. 恢復連線：把第二台的網路關掉一分鐘再打開。預期：第二台重新出現 `online`。退避的間隔最長 60 秒，所以可能要等一分多鐘。

8. 睡眠：讓第二台睡眠五分鐘再喚醒。預期同上，而且第一台在這段期間複製的文字會補到第二台。

### 防火牆

第 4 步找不到對方，或配對後一直是 `offline` 時，依序嘗試，並記下哪一步改變了結果：

1. 依 README 的「Firewall」一節，在兩台都允許 `rclinc`。
2. 重新啟動兩台的 daemon，再看 `status`。
3. 若是 macOS，重新執行 `cargo build --release` 並更換執行檔，確認先前的允許是否仍然有效。

開發時在這台 Mac 上觀察到：防火牆開啟時，送往本機區網位址的 UDP 封包到不了未簽章的程式，送往 loopback 的則可以。原因沒有查證，Apple 的文件也沒有說明。**請把這裡的結果記下來**，README 的防火牆一節需要它。

### 失敗時另外收集

- 防火牆的狀態，以及 `rclinc` 有沒有列在其中。
- 兩台各自的 `rclinc peers`。
- 兩台的作業系統與版本。

---

## 3. 跨網路

### 前置條件

- 兩台機器在**不同**的網路，例如一台用家裡的網路，另一台用手機熱點。不要用 VPN 把兩者連在一起。
- 刪除第 2 部分的 `config.toml`，使用預設設定。這會啟用 iroh 的公用 DNS 與 relay：它們看不到內容，但會知道裝置的 ID 與 IP 位址。
- 沿用第 2 部分的配對，或依下面的步驟重新配對。

### 步驟

1. 兩台都重新啟動 `rclinc daemon`。

2. 尚未配對時，第一台執行 `rclinc id` 與 `rclinc pair start`，第二台執行下面的指令。不同網路之間沒有 mDNS，所以要指定 ID：

   ```bash
   rclinc pair join 123456 --peer <第一台的 ID>
   ```

   預期：`paired, joining the group through …`。

3. 剛連上時立刻查看一次，一分鐘後再看一次：

   ```bash
   rclinc status
   ```

   預期：先是 `online (relay, <relay 的主機名稱>, … ms)`，稍後變成 `online (direct, <IP>:<port>, … ms)`。有些網路組合無法直接連線，會一直是 `relay`，這不是錯誤。**請記下兩次的結果與兩端的網路種類。**

4. 在每一台複製一段文字，到另一台貼上。`relay` 與 `direct` 的時候各試一次。

5. 把其中一台換到另一個網路。預期：不需要重新配對，一到兩分鐘內重新連線。

### 失敗時另外收集

- 兩端的網路種類，以及是否有 VPN。
- `RCLINC_LOG=debug RCLINC_LOG_DEPENDENCIES=debug` 的日誌，連線建立前後各一分鐘。

---

## 4. Linux

### 前置條件

- 先在 Linux 上完整建置與測試一次。這在開發過程中沒有做過：

  ```bash
  cargo build --release && scripts/check.sh
  ```

  預期：全部通過。
- 剪貼簿沒有私人內容。
- 只驗證後端時，可以沿用第 1 部分的兩個資料目錄，把 `backend = "macos"` 換成下面各節的名稱，`pbcopy`、`pbpaste` 換成桌面上的複製與貼上。

### GNOME（Wayland）

1. 執行擴充套件的測試，需要 Node.js 22.15 以上：

   ```bash
   scripts/check-extension.sh
   ```

2. 依 [gnome-extension/README.md](../gnome-extension/README.md) 安裝，再逐項完成其中的 12 項手動測試。
3. `rclinc status` 預期為 `clipboard  gnome (ok)`。

### 其他桌面

| 環境 | 預期的後端 |
| --- | --- |
| KDE Plasma、Sway、Hyprland（Wayland） | `data-control` |
| 任何桌面的 X11 登入階段 | `x11` |

每個環境都以預設的 `backend = "auto"` 啟動，並確認：

1. `rclinc status` 顯示上表的後端與 `(ok)`。
2. 複製的文字出現在 `rclinc history --show`。
3. 在另一台裝置執行 `rclinc push`，這一台可以貼上，歷史中只有一筆。
4. 從 KeePassXC 複製密碼，`dropped` 的 `sensitive` 加一，歷史不變。在 X11 上若改為 `unchecked` 加一，請記下來。
5. 用滑鼠選取文字而不複製，歷史不變。
6. 停止 daemon 後，先前收到的文字會從剪貼簿消失。這是已知行為。

### 控制通道

其他使用者不能連到您的 daemon。daemon 執行時，以預設的資料目錄檢查：

```bash
stat -c '%a %U %n' ~/.local/share/rclinc/identity.key ~/.local/share/rclinc/run ~/.local/share/rclinc/run/control.sock
```

預期：依序是 `600`、`700`、`600`，擁有者都是您。

### 失敗時另外收集

- `echo "$XDG_CURRENT_DESKTOP $XDG_SESSION_TYPE $WAYLAND_DISPLAY $DISPLAY"`
- GNOME：`gnome-shell --version`、`gnome-extensions info rclinc@localhost`，以及 `journalctl --user -b -o cat /usr/bin/gnome-shell` 中提到 `rclinc` 的行。

---

## 5. Windows

以下指令都在 PowerShell 中執行。

### 前置條件

- 安裝 Rust 與 Visual Studio 的 C++ 建置工具。
- 剪貼簿沒有私人內容。
- 公司管理的電腦：先取得 IT 部門同意。安全軟體可能會切斷對公用 DNS 與 relay 的連線並發出警告，見[目前的實測結果](#目前的實測結果)。

**在虛擬機中測試時，先關閉虛擬機軟體的剪貼簿共享**，否則文字可能是由虛擬機軟體帶過去的，同步的結果不可信：

1. 在虛擬機軟體的設定中，關閉主機與虛擬機之間的剪貼簿共享，兩個方向都要，然後重新啟動虛擬機。
2. **在啟動 rclinc 之前**，於主機複製一段文字，到虛擬機的記事本按 Ctrl+V。預期：貼不出那段文字。反方向也試一次。
3. 貼得出來，就代表共享還開著，不要繼續測試。

### 後端

1. 建置與測試。CI 每次都執行，也在虛擬機中做過（2026-12-26，`aea7850`），沒有在實體電腦上做過：

   ```powershell
   cargo build --release; cargo test --workspace
   ```

   預期：全部通過。
2. 終端機 1，會停在前景：

   ```powershell
   .\target\release\rclinc.exe init --name windows; .\target\release\rclinc.exe daemon
   ```

3. 終端機 2：

   ```powershell
   .\target\release\rclinc.exe status
   ```

   預期：`clipboard  windows (ok)`。
4. 複製與歷史：

   ```powershell
   Set-Clipboard "verify: copied"; Start-Sleep 1; .\target\release\rclinc.exe history --show
   ```

   預期：第一筆是 `verify: copied`。再從瀏覽器與 Office 各複製一段多行文字，在另一台貼上，確認換行正確。
5. 從另一台已配對的裝置送出含有兩種換行的文字：

   ```bash
   printf 'verify: a\r\nb\nc' | rclinc push
   ```

   預期：在 Windows 執行 `Get-Clipboard` 顯示三行，貼到記事本也是三行；兩台的歷史中都只有一筆。
6. 從密碼管理工具複製一組不重要的密碼。預期：`dropped` 的 `sensitive` 加一，歷史不變。
7. 按 Win+V。預期：收到的文字預設會出現在 Windows 的剪貼簿歷史中。在 `config.toml` 的 `[windows]` 設定 `exclude_from_history = true` 並重新啟動後，新收到的文字不再出現。

### 其他程式能不能正常複製

先停止 rclinc。這支腳本會覆蓋剪貼簿，自己啟動使用暫存資料目錄的 daemon，結束時關閉：

```powershell
.\scripts\windows\clipboard-contention.ps1 .\target\release\rclinc.exe
```

預期：失敗次數都是 0，標記的文字算一次，不在歷史中。PowerShell 不允許執行腳本時，在前面加上 `powershell -ExecutionPolicy Bypass -File`。

### 公用網路

`Get-NetConnectionProfile` 的 `NetworkCategory` 是 `Public` 時，Windows 預設會擋住連入的封包，README 中只限 `Private` 的防火牆規則也不適用。這時只有 Windows 主動連到對方才能直連；兩台 Windows 都在公用網路時，彼此無法直連。自己家裡的網路可以在「設定 → 網路和網際網路」的網路內容改為「私人網路」，別人的網路請保持公用。

### 控制通道的權限

第三階段開始有兩項自動化測試，每次都在 Windows CI 上執行：`invariant_s11_control_pipe_is_private` 讀回 named pipe 的存取控制清單，`invariant_s8_key_file_is_private_on_windows` 讀回 `identity.key` 的，兩者都只能有目前的使用者。下面是以第二個帳號實測的步驟，自動化測試沒有涵蓋。

1. 您的 daemon 執行時，在同一台電腦以**另一個非管理員帳號**登入，用您的資料目錄執行（換成您的使用者名稱）：

   ```powershell
   C:\path\to\rclinc.exe --data-dir C:\Users\<您>\AppData\Local\rclinc\data status
   ```

   預期：失敗。**若顯示了您的裝置名稱與成員，就是安全問題，請停止使用並記下完整輸出。**
2. 直接檢查具名管道。以您的帳號列出：

   ```powershell
   Get-ChildItem \\.\pipe\ | Where-Object Name -like 'rclinc-*' | Select-Object Name
   ```

   再以另一個帳號嘗試開啟，換成上面看到的名稱：

   ```powershell
   $p = New-Object System.IO.Pipes.NamedPipeClientStream('.', 'rclinc-<名稱>', 'InOut'); $p.Connect(2000)
   ```

   預期：拒絕存取的錯誤。沒有錯誤代表權限不對。

### 失敗時另外收集

- `winver` 顯示的版本。
- `Get-Acl` 對資料目錄與 `identity.key` 的輸出。

---

## 6. 自動啟動

手動填寫範本的步驟已經由 `rclinc service install` 取代，見[第 11 部分](#11-以-service-install-自動啟動)。

---

第 7 到 9 部分是第三階段的新功能。所有裝置都要先更新到同一版，並重新啟動 daemon。新版會改寫 `state` 檔的格式，之後舊版就讀不了它；要能退回舊版，請先停止 daemon 並備份資料目錄。

這三部分的指令在開發機上以兩個 daemon 執行過，兩者都是 `backend = "none"`，只走 loopback。**還沒有在兩台機器之間、也沒有以真實剪貼簿執行過。**

## 7. 只用位址提示的私有網路

確認關閉 mDNS、DNS 與 relay 之後，只靠手動給的位址也能配對與同步。

### 前置條件

- 兩台機器互相連得到，而且 IP 位址不會變動，例如在路由器上設為固定。
- 兩台的防火牆都允許 UDP 7420，見 README 的「Firewall」。
- 這一部分從尚未配對開始。已經配對的裝置請用另一個資料目錄，下面每個 `rclinc` 都加上 `--data-dir <目錄>`，並先停止原本的 daemon。
- 剪貼簿會真的同步，先確認裡面沒有私人內容。
- 兩台的資料目錄都有這份 `config.toml`：

  ```toml
  [discovery]
  mdns = false
  dns = false

  [relay]
  mode = "disabled"

  [network]
  bind = "0.0.0.0:7420"
  ```

### 步驟

1. 第一台：

   ```bash
   rclinc init --name first
   ```

2. 兩台各自在一個終端機執行，會停在前景：

   ```bash
   rclinc daemon
   ```

3. 第一台，列出它的位址：

   ```bash
   rclinc id --addr
   ```

   預期：每個位址一行，格式是 `<ID>@<IP>:7420`。選第二台連得到的那一行。

4. 第一台：

   ```bash
   rclinc pair start
   ```

5. 第二台，先**不給位址**，確認真的沒有其他方式找得到對方：

   ```bash
   rclinc pair join 123456 --peer <第一台的 ID>
   ```

   預期：約 10 秒內失敗，`cannot reach that device`。短碼仍然有效。若成功了，表示設定沒有生效，請停下來檢查 `config.toml`。

6. 第二台，加上第 3 步選的位址：

   ```bash
   rclinc pair join 123456 --peer <第一台的 ID>@<IP>:7420
   ```

   預期：`paired, joining the group through …`。

7. 第二台：

   ```bash
   rclinc peers
   ```

   預期：第一台那一行是 `online (direct, <IP>:<port>, … ms)`，結尾是 `set address <IP>:7420`。

8. 在每一台複製一段文字，到另一台貼上。

9. 重新啟動第二台的 daemon。預期：一分鐘內重新 `online`，不需要再輸入位址。

10. 輸入錯誤的位址，換成區網中沒有使用的 IP，再重新啟動第二台的 daemon：

    ```bash
    rclinc peers set-addr <第一台的 ID> <沒有使用的 IP>:7420
    ```

    預期：第一台變成 `offline`。

11. 改回正確的位址。預期：一到兩分鐘內重新 `online`，不需要重新啟動。

### 失敗時另外收集

- 兩台各自的 `rclinc id --addr` 與 `rclinc peers`。
- `rclinc events` 中有沒有 `another device answered instead of …` 的警告。

---

## 8. 暫停與同步方向

確認暫停與單向同步只影響文字，而且恢復之後不會補送或突然改寫剪貼簿。

### 前置條件

- 兩台已配對，`rclinc status` 都顯示對方 `online`，剪貼簿後端都是 `(ok)`。
- 使用 GNOME 的裝置也要更新擴充套件，見 [gnome-extension/README.md](../gnome-extension/README.md)。舊版仍可使用，但第 5 步可能失敗。
- 剪貼簿會真的同步，先確認裡面沒有私人內容。

### 步驟

1. 第二台：

   ```bash
   rclinc pause --for 30m
   ```

   ```bash
   rclinc status
   ```

   預期：`sync       both directions, PAUSED for another 0h 30m`。

2. 第一台複製 `verify: from first`。第二台貼上。

   預期：第二台貼出來的**不是**這段文字，但 `rclinc history --show` 的第一筆是它。

3. 第二台複製 `verify: from second`。

   預期：第一台的歷史沒有這段文字。第二台 `status` 的 `dropped` 那一行多出 `1 while paused or receive-only`。

4. 重新啟動第二台的 daemon。預期：`status` 仍然顯示 `PAUSED`。

5. 第二台：

   ```bash
   rclinc resume
   ```

   預期：剪貼簿沒有改變，第一台也**沒有**收到第 3 步的文字。

6. 在兩台各複製一段新的文字。預期：都會同步。

7. 第二台執行 `rclinc pause --for 90s`，等兩分鐘，不要執行 `resume`。預期：自動恢復，新複製的文字會同步。

8. 第二台的 `config.toml` 加上下面的設定，重新啟動 daemon：

   ```toml
   [sync]
   direction = "receive-only"
   ```

   預期：`status` 顯示 `sync       receive-only`。第一台複製的文字到得了第二台，反過來不行。

9. 改成 `send-only` 並重新啟動。預期：方向相反。第二台的歷史仍然會出現第一台複製的文字，只是不寫入剪貼簿。

10. 暫停時清除仍然有效。第二台執行 `rclinc pause`，第一台執行：

    ```bash
    rclinc clear
    ```

    預期：第二台的 `rclinc history` 沒有內容。

11. 第二台執行 `rclinc resume`，移除 `[sync]` 設定並重新啟動。

### 失敗時另外收集

- 兩台各自的 `rclinc status`，以及 `config.toml` 的 `[sync]` 部分。
- 發生的時間，與最近一次 `pause` 或 `resume` 相差多久。

---

## 9. 從歷史取回

確認較舊的文字可以重新放進剪貼簿，而且指令不會印出內容。

### 前置條件

- 與第 8 部分相同，沒有暫停，方向是 `both`。

### 步驟

1. 第一台依序複製 `verify: one`、`verify: two`、`verify: three`，每次間隔兩秒。

2. 第二台：

   ```bash
   rclinc history
   ```

   預期：三筆，編號 1 是最新的。每一行有編號、時間戳、來源裝置、長度與八位數的雜湊，沒有文字內容。

3. 第二台，取回最舊的一筆：

   ```bash
   rclinc copy 3
   ```

   預期：只印出 `copied 11 bytes` 與雜湊。

4. 在**兩台**各貼上一次。預期：都是 `verify: one`。

5. 再看一次 `rclinc history --show`。預期：仍然是三筆，`verify: one` 成為編號 1，來源是第二台。

6. 以雜湊取回，換成 `verify: two` 那一行的雜湊：

   ```bash
   rclinc copy --hash <雜湊>
   ```

   預期：兩台都貼出 `verify: two`。

7. 取回不存在的編號：

   ```bash
   rclinc copy 9
   ```

   預期：`Error: the history has only 3 entries`，剪貼簿不變。

8. 在第一台複製任何其他文字，再到第二台執行 `rclinc copy 1`。預期：第二台的剪貼簿是那段文字，歷史沒有增加。

### 失敗時另外收集

- 兩台各自的 `rclinc history`，**不要**加 `--show`。
- 兩台的剪貼簿後端與狀態。

---

第 10 到 14 部分是第四階段的新功能。**都還沒有在實機上執行過**；自動化測試做到哪裡，寫在各部分開頭。

**已經在使用 rclinc 的電腦，請先做第 14 部分（從舊版升級），再做其他部分。**

## 10. 各種安裝方式

確認 [INSTALL.md](INSTALL.md) 的每一種方式都裝得起來。

**目前的狀態：** `cargo install` 在 macOS 與 Linux 上用過。候選版 `v0.1.0-rc.1`（`b04dcd7`）的 `.dmg` 與 `.deb` 由擁有者下載、安裝並使用過，見[結果](#2026-12-27從-releases-下載候選版-v010-rc1)。下面第 4 到 6 步的命令列壓縮檔沒有人下載試過，CI 只建置它們並執行 `rclinc --version`。Homebrew 的 tap 還沒有建立，第 3 步做不到。

### 前置條件

- 標有「發佈後」的步驟使用 [Releases 頁面](https://github.com/vito-lin-dev/rclinc/releases)的檔案，候選版也可以。
- 每種方式裝完只需要確認版本，不必設定群組。同一台電腦試多種方式時，先移除前一種，並以 `command -v rclinc` 確認執行的是哪一個。

### 步驟

1. 從本機的原始碼，三個平台都一樣，在專案目錄執行：

   ```bash
   cargo install --locked --path crates/rclinc-daemon
   ```

   ```bash
   rclinc --version
   ```

   預期：第一行是 `rclinc 0.1.0`，接著是兩個協定的版本。

2. 直接從 GitHub：

   ```bash
   cargo install --locked --force --git https://github.com/vito-lin-dev/rclinc.git rclinc-daemon
   ```

   預期：同上。

3. （發佈後）macOS，Homebrew：

   ```bash
   brew tap vito-lin-dev/rclinc https://github.com/vito-lin-dev/rclinc
   ```

   ```bash
   brew install vito-lin-dev/rclinc/rclinc
   ```

   ```bash
   brew test rclinc
   ```

   預期：開始編譯，完成後 `rclinc --version` 同上，`brew test` 通過。這台電腦已經有以其他方式安裝的 rclinc 時，先以 `command -v rclinc` 確認執行的是哪一個。失敗時請保留完整輸出。 接著執行 `rclinc service install --dry-run`，預期 `ProgramArguments` 的路徑是 `…/opt/rclinc/bin/rclinc`，而不是帶有版本號的 `…/Cellar/rclinc/…`。

4. （發佈後）macOS，以瀏覽器下載符合您處理器的 `.tar.gz`，解壓縮後在終端機執行裡面的 `rclinc --version`。

   **請記下有沒有被擋下、完整的訊息，以及依 INSTALL.md「Downloads on macOS」的步驟能不能放行。** 圖形介面的 `.dmg` 依相同的步驟放行過；壓縮檔裡的程式沒有人試過。

5. （發佈後）Windows，下載並解壓縮 `.zip`，在 PowerShell 執行 `.\rclinc.exe --version`。**請記下 SmartScreen 或防毒軟體有沒有反應。** 確認 `rclinc-background.exe` 在同一個資料夾。

6. （發佈後）Linux，下載並解壓縮，執行 `./rclinc --version`。較舊的發行版可能顯示缺少某個版本的 `GLIBC`，請記下發行版與版本。

### 失敗時另外收集

- 安裝指令的完整輸出，`rustc --version`，macOS 另加 `sw_vers`。

---

## 11. 以 `service install` 自動啟動

CI 每次都在三個平台上實際執行設定、重複設定、`--replace` 與移除，並確認 daemon 由系統啟動。**沒有驗證過的是登出再登入，以及由系統啟動的 daemon 能不能使用真實的剪貼簿。**

### 前置條件

- `rclinc` 已安裝在不會變動的位置，不是 `target/release`。
- 手動啟動時一切正常，而且手動啟動的 daemon 已經停止。
- 以前自己設定過 launchd 或 systemd 的，第 2 步加上 `--replace`。

### 三個平台共同的步驟

1. 先看會做什麼，這個指令不會改變任何東西：

   ```bash
   rclinc service install --dry-run
   ```

   預期：列出要寫入的檔案或登錄機碼，以及要執行的指令。程式與資料目錄的路徑都正確。若出現 `A service exists already`，表示以前設定過。

2. 設定並啟動：

   ```bash
   rclinc service install
   ```

   預期：`The daemon is running and will start whenever you log in.`

3. 確認：

   ```bash
   rclinc doctor
   ```

   預期：`daemon` 那一行是 `running, and starts at login`，`clipboard` 是 `ok`，沒有任何 `fail`。

4. 複製一段文字 `verify: copied`，確認出現在 `rclinc history --show` 與另一台裝置。

5. **登出再登入**，等 15 秒，重複第 3、4 步。

6. 日誌沒有剪貼簿內容。位置由 `rclinc service status` 顯示，換成您的路徑：

   ```bash
   grep -c 'verify: copied' <日誌的路徑>
   ```

   預期：`0`。Windows 用 `Select-String 'verify: copied' <日誌的路徑>`，預期沒有輸出。

7. 移除，然後再裝回來或保持移除：

   ```bash
   rclinc service uninstall
   ```

   預期：daemon 停止，`rclinc service status` 顯示 `not installed`。資料目錄還在。

### macOS 另外確認

- 第 2 步之後有沒有出現剪貼簿、防火牆或區域網路的詢問。**請記下完整文字。**
- 強制結束後會自動重啟。先從 `launchctl print gui/$(id -u)/local.rclinc.daemon` 找到 `pid`：

  ```bash
  kill -9 <pid>
  ```

  15 秒後 `rclinc status`，預期 `daemon     running`。

### Linux 另外確認

- `systemctl --user is-active graphical-session.target` 是 `active`。不是的話，`service install` 會先警告。
- 只登出、不登入，從另一台查看 `rclinc status`。預期：這一台變成 `offline`。

### Windows 另外確認

- 登入時與之後**都沒有**出現主控台視窗。
- 「設定 → 應用程式 → 啟動」裡有 `rclinc`。把它關閉再登入一次，預期 daemon 沒有啟動。`rclinc service status` 可能仍然顯示 `installed`，因為它只看登錄機碼。

### 失敗時另外收集

- `rclinc service status` 與資料目錄中的 `daemon.log`。
- macOS：`launchctl print gui/$(id -u)/local.rclinc.daemon`。
- Linux：`systemctl --user status rclinc.service --no-pager`、`journalctl --user -u rclinc.service -b`。
- Windows：`Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run`。

---

## 12. 歷史選單

開發時以模擬終端機操作過真正的程式：選取、搜尋、取消、Ctrl-C、被終止之後還原畫面。沒有人用過真實的終端機，也沒有用過 Windows 的主控台。

### 前置條件

- daemon 正在執行，剪貼簿後端是 `ok`。
- 選單會把文字顯示在畫面上，先確認歷史裡沒有不想被看到的內容。

### 步驟

1. 依序複製 `verify: apple`、`verify: banana`、一段有三行的文字、一段中文，以及一個表情符號。

2. ```bash
   rclinc pick
   ```

   預期：最新的在最上面，每筆一行，多行文字只顯示第一個有內容的行。中文與表情符號沒有讓欄位歪掉。

3. 以上下鍵移動，再輸入 `apple`。預期：只剩符合的那一筆。

4. 按 Enter。預期：回到原本的畫面，只印出 `copied …` 與雜湊；貼上是 `verify: apple`，兩台都一樣。

5. 再執行一次，按 Esc。預期：剪貼簿不變。`echo $?` 是 `1`，PowerShell 用 `$LASTEXITCODE`。

6. 再執行一次，按 Ctrl-C。預期：同上，而且終端機正常，輸入的字看得見。

7. 開著選單時改變視窗大小。預期：畫面跟著調整。

8. 往上捲動終端機。預期：看不到剛才選單裡的文字。

9. 控制字元不會生效。複製下面這個指令的輸出，再看 `rclinc pick` 與 `rclinc history --show`：

   ```bash
   printf 'verify: \033[31mred\033[0m\n' | rclinc push
   ```

   預期：文字**不是**紅色，跳脫字元顯示成符號。但 `rclinc history --show | cat -v` 保留原樣，看得到 `^[[31m`。

10. 選用：依 [LAUNCHERS.md](LAUNCHERS.md) 接到您的啟動器。裡面除了 `jq` 的過濾式，都沒有執行過。

### 失敗時另外收集

- 終端機的名稱與版本，以及 `echo $TERM`。

---

## 13. 桌面通知

自動化測試以替身收集通知；Linux 另外在 CI 上經過真正的 D-Bus 送到一個假的桌面。`rclinc doctor --notify` 的測試通知在 macOS 與 GNOME 上都有人看過；**其他的通知還沒有人看過。** Windows 不支援。

### 前置條件

- macOS 或 Linux 桌面，沒有開啟勿擾或專注模式。
- 有一台可以重新配對的裝置，或以另一個資料目錄啟動的第二個 daemon。

### 步驟

1. ```bash
   rclinc doctor --notify
   ```

   預期：出現一則測試通知。macOS 上它會顯示為來自「工序指令編寫程式」，第一次可能要在「系統設定 → 通知」中允許。

2. ```bash
   rclinc status
   ```

   預期：`notify` 那一行是 `on`。若有問題，後面會寫原因。

3. 在 A 執行 `rclinc pair start`，在 B 執行 `rclinc pair join <短碼>`。預期：A 出現有新裝置加入的通知，內容有 B 的名稱與 ID 開頭。B 自己沒有。

4. 再配對一次，但故意輸入錯誤的短碼。預期：A 出現配對失敗的通知。

5. 在 A 撤銷 B：`rclinc revoke <B 的 ID>`。預期：其他成員出現裝置被移除的通知；B 若仍連得上，會出現自己被移除的通知。

6. 名稱裡的特殊字元只是文字。B 換一個新的資料目錄，**不要**先執行 `init`：那會建立另一個群組，之後就不能加入 A 的。啟動 daemon：

   ```bash
   rclinc --data-dir <新目錄> daemon
   ```

   在 A 執行 `rclinc pair start`，再於 B 的另一個終端機以下面的名稱加入：

   ```bash
   rclinc --data-dir <新目錄> pair join <短碼> --name '<b>x</b> "; say hi'
   ```

   預期：A 的通知中原樣顯示這串文字，沒有粗體，也沒有執行任何東西。`rclinc peers` 也原樣顯示。

7. 在 `config.toml` 加上 `[notify]` 與 `enabled = false`，重新啟動 daemon。預期：`status` 顯示 `off`，再配對也沒有通知。

8. 複製文字。預期：**不會**出現通知，通知裡也從來沒有剪貼簿的內容。

### 失敗時另外收集

- 桌面環境與版本、`rclinc status` 的 `notify` 那一行。

---

## 14. 從舊版升級

自動化測試以第一、二、三階段的程式實際寫出的 `state` 檔確認可以升級，成員、撤銷紀錄與時鐘都還在，見 `crates/rclinc-daemon/tests/fixtures/state/README.md`。**沒有在您的電腦上升級過。**

一次只升級一台。協定沒有改變，所以預期新舊版本可以互相同步，但沒有測試過新舊混用。先升級一台、觀察一天，再升級另一台。

### 備份

資料目錄裡有這台裝置的私鑰。備份要放在只有您讀得到的地方，不要上傳，也**不要在另一台電腦上使用**。

1. 記下現在的狀態：

   ```bash
   rclinc status
   ```

   ```bash
   rclinc peers
   ```

2. 停止 daemon。備份時它不能在執行。自己設定過自動啟動的，macOS：

   ```bash
   launchctl bootout gui/$(id -u)/local.rclinc.daemon
   ```

   Linux：

   ```bash
   systemctl --user stop rclinc.service
   ```

   手動啟動的，在它的終端機按 Ctrl-C。接著 `rclinc status` 預期顯示 `daemon     not running`。

3. 備份資料目錄。macOS：

   ```bash
   cp -Rp ~/Library/Application\ Support/rclinc ~/rclinc-backup
   ```

   Linux：

   ```bash
   cp -a ~/.local/share/rclinc ~/rclinc-backup
   ```

   Windows，在 PowerShell：

   ```powershell
   Copy-Item -Recurse $env:LOCALAPPDATA\rclinc\data $HOME\rclinc-backup
   ```

4. 備份舊的執行檔：

   ```bash
   cp "$(command -v rclinc)" ~/rclinc-old
   ```

5. 確認備份裡有 `identity.key` 與 `state`：

   ```bash
   ls -l ~/rclinc-backup
   ```

### 升級

1. 安裝新版，見 [INSTALL.md](INSTALL.md)。`command -v rclinc` 要指向新的檔案，`rclinc --version` 預期是 `rclinc 0.1.0`。舊的檔案若在另一個位置，請刪除它，否則可能仍然執行到舊版。

2. 使用 GNOME 的電腦，依 [gnome-extension/README.md](../gnome-extension/README.md) 更新擴充套件，再登出並登入。

3. 啟動。以前自己設定過自動啟動的：

   ```bash
   rclinc service install --replace
   ```

   其他人不加 `--replace`，或先以 `rclinc daemon` 試用。

4. 確認：

   ```bash
   rclinc peers
   ```

   預期：與備份第 1 步的成員相同，沒有少，也沒有多。被撤銷的裝置沒有回來。

   ```bash
   rclinc doctor
   ```

   預期：沒有 `fail`。GNOME 上 `extension` 是 `answers and fits the daemon`。

5. 看資料目錄。預期：`config.toml` 沒有改變；格式有變時多了 `state.format-1.backup` 或 `state.format-2.backup`。

6. 兩台互相複製、貼上一次，確認新舊版本可以同步。

### 失敗時還原

`state.format-<數字>.backup` 只有成員資料。最完整的還原是換回整個備份：

1. 停止並移除新版的自動啟動：

   ```bash
   rclinc service uninstall
   ```

2. 把升級後的資料目錄移開，換回備份。macOS：

   ```bash
   mv ~/Library/Application\ Support/rclinc ~/rclinc-failed && cp -Rp ~/rclinc-backup ~/Library/Application\ Support/rclinc
   ```

   Linux：

   ```bash
   mv ~/.local/share/rclinc ~/rclinc-failed && cp -a ~/rclinc-backup ~/.local/share/rclinc
   ```

3. 把 `~/rclinc-old` 複製回原本的位置，`rclinc --version` 確認是舊版。

4. 以前自己設定的自動啟動檔案已經被取代，要依舊版的說明重新設定；或先用 `rclinc daemon` 手動啟動。

5. GNOME 的擴充套件可以留在新版，也可以換回舊版的檔案。舊的 daemon 搭配新的擴充套件沒有測試過。

6. 升級之後才加入或撤銷的成員，會在連上其他裝置後補回來。

確定不再需要還原時，刪除 `~/rclinc-backup`、`~/rclinc-failed` 與 `~/rclinc-old`，前兩個裡面都有私鑰。

### 失敗時另外收集

- 升級前後的 `rclinc peers`，`daemon.log` 的最後 50 行，資料目錄的 `ls -l`。**不要**附上 `identity.key` 或 `state`。

---

## 15. 發佈前修正的實測

逐一觸發發佈前修正的新訊息與新指令。兩台都要更新到同一版，並重新啟動 daemon：**執行中的舊 daemon 與新的指令不能混用。**

標為「已執行」的步驟，在開發機上以兩個暫存資料目錄執行過，`backend = "none"`，只走 loopback，引用的文字就是當時的輸出。標為「未執行」的只有自動化測試，文字取自測試比對的內容。標為「2026-12-27 已執行」的步驟，以 `c9da3b9` 在一台 Mac 上執行過，使用區網與 mDNS，沒有跨兩台機器。

### 前置條件

- A 是已經在群組裡的裝置，B 是新裝置，兩台都執行 `rclinc daemon`。
- 使用預設設定，兩台都看得到區網。

### 配對失敗的三種訊息（第 1 種未執行，其餘 2026-12-27 已執行）

第 2 種是以行程沙箱擋住 B 對外的連線來模擬，沒有用過真正的防火牆。附近有兩台以上的裝置時，訊息中的數字與單複數會不同，例如 `connected to 2 devices on the local network, but none of them has an open pairing window`。

每次搜尋最多 30 秒，期間會每隔幾秒重試一次，所以這三個指令都會等滿時間才結束。

1. **沒有發現任何裝置。** B 連到只有它自己的網路，例如手機熱點，執行：

   ```bash
   rclinc pair join 000000 --name test
   ```

   預期（**未執行**。同一個網路上只要有其他裝置在執行 rclinc，B 就會收到它們的廣播，看不到這個訊息，所以 B 必須在沒有其他 rclinc 裝置的網路）：

   ```text
   Error: found no other device on the local network. Devices on different networks cannot see each other: run `rclinc id` on the member, then try again with `--peer <ID>`
   ```

2. **發現了，但連不上。** 兩台在同一個網路。在 A 開啟會擋下外來連線的防火牆，或移除 rclinc 的允許規則，然後在 B 執行同一個指令。預期：

   ```text
   Error: found 1 other device on the local network, but could not connect to it. A firewall may be in the way; see "Firewall" in the README
   ```

   有些防火牆會連 mDNS 一起擋下，這時出現的是第 1 種訊息。測試後請把防火牆恢復原狀。

3. **連上了，但沒有開放配對。** 兩台在同一個網路，防火牆正常。A **不要**執行 `pair start`，在 B 執行同一個指令。預期：

   ```text
   Error: connected to 1 device on the local network, but it does not have an open pairing window. A code works only once and only for five minutes: run `rclinc pair start` on the member again and enter the new code
   ```

4. 重複第 3 步，但在 B 等待的期間於 A 執行 `rclinc pair start`。預期：B 以 `000000` 嘗試一次，顯示配對碼錯誤，**立刻**結束而不再重試；A 的配對碼作廢。

5. A 在整個過程中沒有因為重試出現通知，`rclinc events` 也沒有新的項目，除了第 4 步的配對失敗一次。

指定 `--peer` 但對方沒有開放配對（已執行），預期：

```text
Error: that device has no open pairing window. A code works only once and only for five minutes: run `rclinc pair start` there again and enter the new code
```

### 配對碼過期（已執行，等滿五分鐘）

在 A 執行 `rclinc pair start`，不要在 B 輸入。預期：先列出兩個指令，第二個有 `--peer` 與 A 的 ID；在終端機上有一行 `The code expires in 4:59` 就地倒數；五分鐘後：

```text
Error: the code has expired; run `rclinc pair start` again to get a new one
```

```bash
echo $?
```

預期：緊接在後執行時是 `1`。2026-12-27 再次等滿五分鐘，結果相同。倒數在虛擬終端機上看過，沒有人在真正的終端機程式中看過。

### `--name`（已執行）

1. 在 A 執行 `rclinc pair start`，在 B 執行 `rclinc pair join <短碼> --name desktop`。預期：A 的 `rclinc peers` 顯示 `desktop`。
2. 另外找一次機會不加 `--name`。預期多一行：

   ```text
   The other members see this device as "device-<ID 的開頭>". Next time, `--name` chooses another name.
   ```

### 重設身分

以手動啟動的 daemon 執行過，2026-12-27 又從撤銷、預覽、取消、重設到重新配對後雙向同步完整做過一次；**以 `service install` 啟動的，只有 CI 的虛擬機執行過，沒有在實機執行。** 執行之前，請先依[第 14 部分](#備份)備份 B 的資料目錄。

1. 在 A 撤銷 B：`rclinc revoke <B 的 ID>`。
2. 在 B 先看會做什麼：

   ```bash
   rclinc reset --dry-run
   ```

   預期：列出 ID、名稱、要刪除的檔案與每一個動作。有服務時，最前面是停止服務，最後面是啟動服務。
3. 在 B 執行：

   ```bash
   rclinc reset
   ```

   預期：同樣的說明，然後 `Type "reset" to go on:`。輸入別的文字，預期 `Error: cancelled; nothing has been changed`，`rclinc id` 不變。
4. 再執行一次，輸入 `reset`。預期：`This device has no identity any more and gets a new one with the next start.`。以服務啟動的，下一行是 `The daemon is running again.`；手動啟動的是 ``No daemon is running. Start it with `rclinc daemon`.``。接著是舊的 ID 與重新加入的指令。
5. `rclinc id` 預期是新的 ID，`config.toml` 沒有改變。重新配對後可以同步。

### 檔案不一致時拒絕啟動（已執行）

只用暫存目錄，不要用您的資料目錄：

```bash
rclinc --data-dir /tmp/rclinc-s23 init && rm /tmp/rclinc-s23/identity.key && rclinc --data-dir /tmp/rclinc-s23 daemon
```

預期：

```text
Error: /tmp/rclinc-s23/state is there, but identity.key, the key it belongs to, is missing. Nothing has been changed. Put back both files from the same backup, or run `rclinc reset` to start over with a new identity
```

目錄裡沒有出現新的 `identity.key`。最後刪除 `/tmp/rclinc-s23`。

### 公用 DNS 被擋（未執行）

自動化測試以本機上沒有人聽的埠代替公用的服務。實測時不需要動防火牆，沒有對外網路就可以：

1. 連到沒有對外網路的熱點或路由器，重新啟動 daemon，等一分鐘。

   ```bash
   rclinc status
   ```

   預期多一行：

   ```text
   public     NOT REACHABLE, so devices in other networks may not find this one; see `rclinc doctor`
   ```

2. ```bash
   rclinc doctor
   ```

   預期：`warn  dns`，開頭是 `this computer CANNOT REACH the public DNS service`，下一行的建議依序是關閉 `discovery.dns` 與 relay、自架 relay 或 `rclinc peers set-addr`、公司的電腦先問 IT 部門。`warn  network` 有 `relay NOT CONNECTED` 與同樣的建議。
3. 恢復對外網路。預期：幾分鐘內，`dns` 變成 `ok`，`status` 的那一行消失。iroh 每失敗一次就多等一秒再試，所以斷線越久，恢復後發現得越慢。
4. 在 `config.toml` 設定 `discovery.dns = false` 與 `relay.mode = "disabled"`，重新啟動 daemon。預期：即使沒有對外網路，也沒有這兩個警告。

### 連線位址（已執行）

`rclinc status`、`peers` 與 `doctor` 的成員那一行都有位址，例如 `online (direct, 192.0.2.7:7420, 0.7 ms)`。經由 relay 時是 relay 的主機名稱。預期：`rclinc doctor --redact` 沒有任何 IP 位址。

### 日誌的大小（未執行）

以服務啟動的 daemon，在每個平台的 CI 上從一份已滿的日誌開始過一次；**長時間執行沒有人看過。** 使用幾週之後：

```bash
rclinc service status
```

預期：`log` 那一行結尾是 `(up to 5 MiB, and as much in daemon.log.1)`。那個目錄裡的 `daemon.log` 不超過 5 MiB，最多只有一份 `daemon.log.1`。

### 失敗時另外收集

- 執行的完整指令與輸出，兩台各自的 `rclinc doctor --redact`。
- 兩台在哪一種網路，有沒有防火牆或安全軟體。

---

## 16. 從安裝檔開始使用圖形介面

三個平台各做一次。**最有價值的是在一台沒有裝過 rclinc 的電腦或虛擬機上做**，全程不開終端機：這正是一般使用者會遇到的情況。

安裝檔的取得方式見 [GUI.md](GUI.md#installing)。文字以繁體中文的介面為準，英文介面的對照在 [REPORT-phase5.md](REPORT-phase5.md) 第 4 節。

**目前的狀態：**

- **macOS（Apple silicon）與 Ubuntu（GNOME 46）：** 2026-12-27，擁有者以 `4bd71d7` 的安裝檔實測通過下列項目：安裝並開啟、沿用既有的背景服務、系統匣圖示、最近複製、暫停與恢復、關閉後重新開啟、結束後仍同步、首次設定、錯誤的配對碼、通知、移除裝置、檢查頁、重新登入後自動恢復。
- **GNOME 的圖示只在這一台看過。** 其他 GNOME 電腦會不會顯示，仍然不知道。
- **Windows：** 2026-12-27 在 Windows 11 ARM64 的虛擬機中，由開發用的 AI 以畫面操作過第 16 到 18 部分的大多數步驟，另一台裝置是同一台虛擬機中的第二個 rclinc。沒有做的是：在 SmartScreen 按「仍要執行」、允許防火牆的詢問、與另一台電腦連線、第 17 部分的第 4 到 6 步，以及更改系統語言。**實體的 Windows 電腦仍然沒有測過。**
- **從 Releases 下載的候選版 `v0.1.0-rc.1`（`b04dcd7`）：** 2026-12-27，擁有者在同一台 Mac 與 Ubuntu 上安裝並使用，見[結果](#2026-12-27從-releases-下載候選版-v010-rc1)。這是 `b04dcd7` 的結果，不包含[第 19 部分](#19-把使用中的電腦連接到其他裝置)的新功能。
- 上面沒有提到的步驟，例如移除、重新開始與語言，在 macOS 與 Linux 上還沒有結果。

### 前置條件

- 兩台電腦，至少一台沒有裝過 rclinc。
- 已經在使用 rclinc 的電腦先備份資料目錄，見[第 14 部分](#備份)。圖形介面會沿用現有的身分與背景服務，不會重新設定。

### 安裝

1. **macOS：** 更新時先結束正在執行的 rclinc。打開 `.dmg`，把 rclinc 拖到「應用程式」並退出磁碟映像檔，再從「應用程式」開啟。預期：出現 `"rclinc.app" Not Opened`；按 **Done**，**不要按 Move to Trash**。到「系統設定」→「隱私權與安全性」最下方按 **Open Anyway** 並再確認一次之後，可以開啟。放行之前不要從終端機執行應用程式裡的 `rclinc`。英文系統的原文已經有了；**中文系統的按鈕與文字請記下來**。
2. **Windows：** 執行 `…-windows-setup.exe`。預期：出現「Windows 已保護您的電腦」（按鈕是「其他資訊」與「不要執行」），按「其他資訊」與「仍要執行」後可以安裝，不要求系統管理員權限。安裝程式的語言跟著系統。
3. **Linux：** `sudo apt install ./rclinc-….deb`；已經安裝相同版本號時加上 `--reinstall`。預期：沒有缺少相依套件的錯誤，應用程式清單中出現 rclinc。GNOME 另外要登出再登入，並啟用擴充套件。
4. 三個平台都看圖示：應用程式清單、工作列或 Dock 中的圖示清楚，不模糊。

### 首次設定：第一台

| 畫面 | 要看什麼 |
| --- | --- |
| 歡迎使用 rclinc | 說明 rclinc 做什麼，以及系統可能會詢問什麼。**系統真正詢問的時間點與文字是否與這裡寫的相符**，請記下原文 |
| 為這台電腦取名 | 已經填好電腦的名稱。清空後按「下一步」，出現說明，不會前進 |
| 這是你的第一台裝置嗎？ | 按「上一步」可以回去，名稱還在 |
| 加入新裝置 | 六位數配對碼、倒數的時間；展開「新的電腦在不同的網路」後有 ID，可以選取複製 |
| 自動啟動 | 「登入時自動啟動」預設開啟。從磁碟映像檔或 AppImage 執行時沒有這個開關，並說明原因 |
| 設定完成 | 說明圖示在哪裡。**圖示真的在那裡**；Linux 請記下桌面環境與版本 |

### 首次設定：第二台

1. 選「不是，連接我的其他裝置」，先輸入一組**錯誤**的配對碼。預期：說明發生什麼、可能的原因、下一步，並可以輸入其他配對碼。第一台的配對碼因此失效，按「取得新的配對碼」。
2. 輸入正確的配對碼。預期：一分鐘內進入「自動啟動」，第一台顯示「… 已經是你的裝置了」。
3. 在一台複製文字，另一台貼上。兩個方向各一次。

### 主畫面

| 畫面 | 要看什麼 |
| --- | --- |
| 最近複製 | 上方顯示「已連線到 1 台裝置」；剛才複製的文字、來源與長度。點一項，出現「已複製，現在可以貼上」，貼上確實是那一項。搜尋可以縮小清單 |
| 暫停 | 「5 分鐘」「1 小時」「直到我恢復」各按一次；暫停時圖示改變，複製的文字不會到另一台；「恢復」之後才複製的會到 |
| 裝置 | 這台與另一台的名稱；連線方式與實際相符；展開後有 ID 與由誰加入。讓另一台關機，數分鐘內變成「未連線」 |
| 移除裝置 | 先按「取消」什麼都沒發生。確定之後，被移除的電腦顯示「這台電腦已被移除」與「在這台電腦上重新開始」 |
| 檢查 | 按「開始檢查」，每一項是一句話，有問題的排在前面並說明怎麼做。報告中沒有名稱、ID 與 IP 位址 |
| 設定 | 每個開關切換一次，關閉視窗再打開，仍是切換後的狀態。「隱藏複製的文字」開啟後，清單只有來源與長度，按「顯示」才出現文字 |
| 在這台電腦上重新開始 | 有兩段警告與「取消」。只在願意重新配對時確定；完成後回到首次設定，其他裝置仍列出舊的名稱 |
| 關閉視窗 | 第一次關閉時說明 rclinc 仍在執行，再關一次才隱藏；之後直接隱藏，剪貼簿繼續同步 |
| 結束 | 從圖示的選單或設定的最下方。開啟自動啟動時，說明背景服務會繼續執行；結束後同步仍然有效 |

另外確認：

1. 再次啟動 rclinc。預期：帶出原本的視窗，不會有第二個視窗或第二個圖示。
2. 登出再登入。預期：圖示出現而沒有視窗，同步正常。關閉「登入時自動啟動」後再試一次，兩者都不出現。
3. 系統設為深色模式時，rclinc 的視窗仍然是淺色。把視窗縮到最小、只用鍵盤（Tab、Enter、空白鍵）操作，文字都清楚，沒有被切掉。
4. 已經用命令列安裝過 rclinc 的電腦：預期直接進入主畫面，沒有首次設定；「檢查」顯示「目前使用的是這台電腦上另外安裝的 rclinc」；`rclinc service status` 的程式路徑沒有改變。
5. 承上，在「設定」按「改用這個應用程式內附的版本」。預期：先說明會做什麼、系統可能會詢問什麼，並列出另一份的位置；按「取消」什麼都不變。確定之後，`rclinc service status` 的路徑在應用程式裡面，這台電腦的 ID、設定與裝置都和之前相同，也不必重新配對。從磁碟映像檔或 AppImage 執行時沒有這個按鈕，並說明原因。

### 更新與移除

1. 在背景服務執行中時，用同一個安裝檔再安裝一次。預期：不需要先手動停止，完成後裝置與設定都在。
2. 移除。Windows 從「設定」→「應用程式」；macOS 先關閉「登入時自動啟動」並結束，再把應用程式丟到垃圾桶；Linux 用 `sudo apt remove rclinc`。預期：再次登入後沒有 rclinc 在執行，資料目錄仍然存在。

### 失敗時另外收集

- 系統與桌面環境的版本，安裝檔的檔名，畫面的截圖。**截圖前先開啟「隱藏複製的文字」**，並遮住裝置名稱與 ID。
- 「檢查」中不含名稱與位址的報告，貼出去之前再看一遍。
- 資料目錄中的 `daemon.log`。

---

## 17. 圖形介面的通知

### 前置條件

兩台已配對的裝置，其中一台開啟圖形介面。系統中允許 rclinc 顯示通知，也沒有開啟「勿擾模式」或「專注模式」。

### 步驟

1. 從另一台加入第三台裝置，或移除一台測試用的裝置。預期：開著圖形介面的這台**剛好出現一則**通知，標題是「有新裝置加入」或「有裝置被移除」，內容是裝置名稱，沒有任何複製過的文字。
2. **macOS 請特別注意：** 通知來自 rclinc，而不是「工序指令編寫程式」，也沒有第二則。沒有出現時，圖形介面會交給背景服務，因此可能看到「工序指令編寫程式」的那一則；請記下是哪一種。第一次可能先詢問是否允許通知。
3. **Windows：** 通知的來源名稱是 rclinc。按下通知不會做任何事。
4. 結束圖形介面、保留背景服務，再重複第 1 步。預期：macOS 與 Linux 由背景服務通知一則；Windows 沒有通知，這是已知的限制。
5. 在設定中關閉「通知」，重複第 1 步。預期：沒有通知，「檢查」頁的「最近的安全事件」仍然列出。
6. 十秒內製造超過五個事件（例如連續輸入錯誤的配對碼）。預期：前五個各一則，之後合併成一則「還有其他事件」。

### 失敗時另外收集

- 系統的通知設定中 rclinc 那一項的截圖。
- `rclinc doctor --notify` 的結果：它顯示背景服務能不能通知。

---

## 18. 兩種語言

### 步驟

1. 在設定中把「語言」依序改成「與系統相同」「English」「繁體中文」。預期：整個視窗與圖示的選單立刻改變，不必重新啟動，也沒有殘留另一種語言。
2. 把系統語言改成英文，rclinc 選「與系統相同」並重新啟動。預期：英文。系統是繁體中文（台灣、香港或澳門）時預期繁體中文；其他語言預期英文。
3. 兩種語言各走一次下列畫面，看有沒有被切掉、換行難看或看不懂的句子：首次設定的六個畫面、四個分頁、移除裝置、重新開始、結束、一個錯誤訊息（輸入錯誤的配對碼）。
4. 對照 [REPORT-phase5.md](REPORT-phase5.md) 第 4 節校對。要改的文字在 `crates/rclinc-ui-model/src/text/zh_hant.rs` 與 `en.rs`。
5. 「檢查」的技術細節與日誌只有英文，這是刻意的：它們與命令列相同，方便搜尋與回報。

### 失敗時另外收集

- 截圖，以及畫面的語言與系統的語言。

---

## 19. 把使用中的電腦連接到其他裝置

兩台電腦各自設定成「第一台」之後，或把一台電腦從原本的群組移到另一個。**狀態：沒有人在實體的電腦上試過。** 自動化測試以真正的背景服務與暫存的資料目錄進行，剪貼簿是模擬的。

2026-12-28 在 Windows 11 ARM64 虛擬機中，以 commit `28f8c51` 的安裝檔（x64，模擬執行）操作過圖形介面：第 1 到第 7 步與第 11 步符合預期。乙與丙是同一台虛擬機裡另外兩個沒有剪貼簿的背景服務，所以第 6 步的乙以 `rclinc push` 與 `rclinc history` 代替複製與貼上，第 7 步只比對了名稱與裝置清單，沒有逐項比對設定。第 8 步只確認了甲的舊項目顯示未連線，以及乙與甲的文字沒有到丙。第 9 與第 10 步沒有做。

### 前置條件

- 甲：要移過去的電腦。乙：要連接到的電腦。兩台都設定完成，各自有自己的群組。最好另有丙，與甲在同一個群組，才看得到「不會跟著過去」。
- **甲會離開原本的群組並得到新的 ID，這無法復原。** 只在願意重新配對時做。
- 在甲的終端機記下現在的 ID：`rclinc id`。從 Applications 安裝的 Mac 用 `/Applications/rclinc.app/Contents/MacOS/rclinc id`，**放行應用程式之後**才能執行。

### 步驟

1. 甲：「裝置」→「把這台連接到我的其他裝置」。預期：說明只有這台會移過去、會得到新的 ID、最近複製的內容會清除，並列出丙。沒有丙時不出現這份清單。
2. 按「取消」。預期：回到「裝置」，`rclinc id` 與之前相同，丙仍在清單中。
3. 再進入一次，輸入五位數或字母，按「離開並連接」。預期：說明配對碼不對，`rclinc id` 仍與之前相同。
4. 乙：「加入新裝置」，取得配對碼。甲：輸入**錯誤**的六位數，按「離開並連接」。預期：甲先顯示正在取得新的 ID，再說明「這台已經離開原本的裝置，但還沒有連接成功」與原因。乙的配對碼因此失效。
5. 乙：取得新的配對碼。甲：在同一頁輸入。預期：一分鐘內顯示「已經連接到你的其他裝置。」，不需要重新取名，也不出現首次設定。
6. 兩台互相複製一段文字，兩個方向各一次。預期：都貼得出來。
7. 甲：`rclinc id` 與之前**不同**，名稱與「設定」的每一項都和之前相同，丙不在清單中。
8. 丙：預期甲的舊項目還在，顯示「未連線」。從丙移除它。在丙複製的文字不會到甲。
9. 開啟「登入時自動啟動」時，登出再登入甲。預期：仍與乙同步。
10. 不同網路：重做一次，展開「另一台電腦在不同的網路」並輸入乙的 ID。預期：同第 5 步。
11. 被移除的電腦：從乙移除甲。預期：甲顯示已被移除，並提供「連接到我的其他裝置」；照第 4 步的方式可以回來。

### 失敗時另外收集

- 畫面上的完整文字，以及停在哪一步。
- 兩台的 `rclinc doctor --redact`，與資料目錄中的 `daemon.log`。

## 20. 0.1.1 的更新提醒與相容

**狀態：沒有人在實體的電腦上試過。** 自動化測試使用本機的假伺服器與暫存的資料目錄。對真正的 GitHub 只查詢過一次，當時還沒有正式版，所以沒有人看過真正的提醒。

### 前置條件

- 甲：安裝 0.1.1 的候選版。乙：先留在 0.1.0。兩台已經配對。
- **更新甲之前先備份資料目錄**，見 [INSTALL.md](INSTALL.md#before-an-update)。
- 第 3 部分只有在 GitHub 上已經有正式版（不是候選版）之後才看得到提醒。`v0.1.0` 發佈後，用 `--as-version 0.0.9` 就能看到命令列的結果；圖形介面的提醒要等到有比安裝的更新的正式版，也就是 0.1.2。

### 一、更新與兩個版本並存

1. 甲：**不要結束正在執行的 0.1.0**，直接安裝並開啟 0.1.1。預期：舊的視窗自己關閉，新的視窗出現，「設定」最下面的「版本」顯示 `0.1.1`。若舊的沒有結束，新的會說明「另一個版本的 rclinc 還開著」；請記下來，這是要改善的地方。
2. 甲：再開啟一次 rclinc。預期：只叫出原本的視窗。
3. 兩台互相複製一段文字，兩個方向各一次。預期：都貼得出來，兩台的「裝置」與「檢查」都沒有提到版本。
4. 乙重新開機一次，再做一次第 3 步。

### 二、從錯誤的位置開啟（macOS）

5. 開啟 `.dmg`，**不要拖曳**，直接從裡面開啟 rclinc（先結束原本的）。預期：頁面最上方說明要先移到「應用程式」，其他功能照常。看完後結束它，再從「應用程式」開啟。預期：說明消失。

### 三、更新提醒

6. 終端機執行 `rclinc check-update --as-version 0.0.9`。預期：有正式版時顯示新版本與下載頁的網址；還沒有時說明 GitHub 上沒有已發佈的版本。
7. 甲：「設定」→「立即檢查」。預期：顯示這是最新版本與檢查的時間，或沒有可以比較的版本。一分鐘內再按一次，預期：請你稍等，不會再查詢。
8. 中斷網路再按一次。預期：說明無法連到 GitHub，其他功能不受影響。
9. 關閉「自動檢查新版本」，看資料目錄的 `config.toml`。預期：`[gui]` 之下有 `check_updates = false`。再開啟，預期：這一行消失。
10. 開啟「只在區域網路使用」。預期：自動檢查的開關無法操作，並說明原因。看完後改回來。
11. 有更新的正式版時（三個平台各看一次）：預期「最近複製」上方出現說明，並收到一次通知，內容只有版本號。按下載按鈕，預期瀏覽器開啟 Releases 頁面。按「這一版不再提醒」，預期說明消失，重新開啟後也不再出現。

### 四、清除最近複製

12. 乙離線。甲：「最近複製」→「清除全部」→ 取消。預期：沒有任何改變。
13. 再按一次並確認。預期：甲的清單是空的，「清除全部」的按鈕也消失；剪貼簿裡最後一段文字仍然貼得出來。
14. 乙恢復連線。預期：乙的清單也變空。

### 五、回到 0.1.0

15. 只有真的要換回舊版時才做：先把「自動檢查新版本」開啟，再依 [INSTALL.md](INSTALL.md#going-back-to-an-older-version) 進行。預期：0.1.0 正常啟動。沒有先開啟時，0.1.0 會拒絕啟動並指出 `check_updates`；刪除那一行即可。

### 版本真的不能互通時

目前沒有這樣的版本，所以無法實測。自動化測試以持有正確金鑰的測試程式模擬。

### 失敗時另外收集

- 畫面上的完整文字，兩台的 `rclinc --version` 與 `rclinc doctor --redact`。
- 資料目錄中的 `daemon.log` 與 `gui/updates.json`。後者只有檢查的時間與版本號。

## 21. 圖片同步

**狀態：2027-01-01 由您在兩台實體電腦上試過一部分。** 甲是 Apple 晶片的 Mac，乙是 Ubuntu 與 GNOME 46，兩台都是 0.2.0。

| 項目 | 結果 |
| --- | --- |
| 在 Mac 複製圖片，在 Ubuntu 貼上 | **通過** |
| 在 Ubuntu 複製圖片，在 Mac 貼上 | **通過** |
| 更新 Ubuntu 之後登出再登入（第 6 步） | **未通過**：仍然顯示「這台電腦還無法同步圖片」。原因是家目錄留著舊的擴充套件。移除它並重新登入後恢復正常。0.2.1 會說明並提供按鈕，見第十節 |
| 每張圖片在「最近複製」只多出一個項目 | **通過**，2027-01-02 以 0.2.1 的候選版確認 |
| 從瀏覽器複製圖片（第 10 步） | 未確認 |
| JPEG 照片（第 11 步） | 未確認 |
| 透明背景（第 12 步） | 未確認 |
| 文書軟體（第 13 到 15 步） | 未確認 |
| 大的圖片（第 18 到 20 步） | 未確認 |
| Windows（第 9 步） | 未確認 |
| 其他步驟 | 未確認 |

沒有記下複製與貼上時使用的程式，所以第 7、8、17 步也算「未確認」。每個後端另外在 CI 上對真正的剪貼簿測試過，圖片與另一個程式都由測試產生。

2027-01-02，您在同一台 Ubuntu 上安裝 `v0.2.1-rc.1` 的 `.deb`，正式版 `v0.2.1` 是同一個 commit `7c0a6e3`：

| 項目 | 結果 |
| --- | --- |
| 文字與圖片，與 Mac 雙向 | **通過**。Mac 當時的版本沒有記下 |
| 應用程式顯示的版本 | `0.2.1 (7c0a6e3)` |
| 背景服務 | 執行 `/usr/bin/rclinc`，它的版本是 0.2.1 |
| 「啟用」按鈕（第 31 步） | **通過**：關閉擴充套件之後按「啟用」，複製恢復正常 |

終端機的 `rclinc --version` 起初仍是 0.1.0，因為 `~/.cargo/bin` 還有以前用 cargo 安裝的那一份，而終端機先找到它。`type -a rclinc` 會列出每一份。執行 `cargo uninstall rclinc-daemon` 與 `hash -r` 之後顯示 0.2.1。

### 最重要的一件事

複製一張圖片之後，看兩台的「最近複製」。**每張圖片只應該多出一個項目。** 如果同一張圖片不斷增加，就是兩台在互相重複傳送：立刻在其中一台按「暫停」，或執行 `rclinc pause`，再收集最後一節列出的資料。

### 前置條件

- 甲：macOS。乙：Ubuntu 與 GNOME。兩台都是 0.1.1 而且已經配對。有 Windows 時當作丙。
- **更新前先備份兩台的資料目錄**，見 [INSTALL.md](INSTALL.md#before-an-update)。
- 用沒有隱私的圖片。

### 一、新舊版本混合

1. 只更新甲到 0.2.0。預期：與乙仍然連線，「檢查」沒有問題。
2. 兩個方向各複製一段文字。預期：都貼得出來，乙的「最近複製」也正常。
3. 甲：「裝置」。預期：乙的項目寫著「這台裝置的 rclinc 版本較舊，不會收到圖片。」，並有前往下載的按鈕。
4. 甲：複製一張圖片（下面第 7 步的截圖即可）。預期：甲的「最近複製」多出圖片；**乙的沒有變化**，`rclinc events` 沒有新的項目。
5. 甲：複製圖片之後再複製一段文字。預期：乙收到文字。
6. 更新乙，**先不要登出**。預期：文字照常同步，「檢查」說明擴充套件來自舊版，要登出再登入。登出再登入後，預期：說明消失，「裝置」的詳細資料中有對方的版本 `0.2.0`。

### 二、每個平台的螢幕截圖

每一項都在另一台貼上，並確認兩台都只多出一個項目。

7. macOS：按 Control + Shift + Command + 4 選取一塊，圖片會直接進入剪貼簿。在乙的 LibreOffice Writer 或 GIMP 貼上。
8. GNOME：按 Print Screen，選一塊並擷取，GNOME 會同時存檔並放進剪貼簿。在甲的「預覽程式」選「檔案」→「從剪貼板新增」。
9. Windows：按 Windows + Shift + S 選取一塊。在甲貼上；再從甲截一張圖，在 Windows 的「小畫家」貼上。預期：方向與顏色都正確，沒有上下顛倒。

### 三、從瀏覽器複製圖片

10. 在瀏覽器的圖片上按右鍵，選「複製圖片」。每個平台各一次。預期：另一台貼得出來。
11. 挑一張 JPEG 照片重做。預期：不確定。瀏覽器通常會另外提供 PNG；只提供 JPEG 時不會同步，這是目前的限制。請記下瀏覽器與結果。
12. 挑一張有透明背景的圖片。預期：貼上後透明的地方不是黑色。

### 四、從文書軟體複製帶圖片的文字

13. 在 Word、LibreOffice 或 Pages 選取一段含有圖片的文字並複製。預期：另一台收到**文字**，沒有圖片。
14. 在試算表選取幾個儲存格並複製。預期：另一台收到文字。這種來源常常同時提供圖片。
15. 在同一個軟體只點選圖片再複製。預期：另一台收到圖片。若沒有任何反應，請記下軟體名稱。

### 五、檔案

16. 在 Finder、檔案總管與 GNOME 的「檔案」各複製一個圖片檔。預期：「最近複製」沒有變化。

### 六、在常見的程式中貼上

17. 從另一台傳來的圖片，貼到您平常用的程式：通訊軟體、郵件、簡報、瀏覽器中的文件。記下每一個程式與系統，以及成功或失敗。**還沒有記錄任何一個程式的名稱。**

### 七、大的圖片

18. 複製一張全螢幕的 4K 或 5K 截圖。預期：幾秒內可以在另一台貼上，畫面沒有停頓。
19. 複製超過 16 MB 的 PNG，或邊長超過 16384 像素的圖片（可以在 GIMP 建立）。預期：「最近複製」說明圖片太大，沒有同步；另一台沒有變化。
20. 兩台放在不同網路，讓 `rclinc status` 顯示 `relay`（做不到就跳過），複製一張 2 MB 以上的圖片。預期：另一台顯示「按一下以取得」，按了之後出現進度，完成後可以貼上。

### 八、設定與歷史

21. 開啟「隱藏複製的內容」。預期：圖片的縮圖消失，按「顯示」才出現。
22. 點一張舊的圖片。預期：它成為最新的項目，兩台都貼得出來。
23. 甲關閉「同步圖片」，複製一張圖片。預期：乙沒有變化；乙複製圖片時，甲也沒有變化；文字照常。乙的「裝置」說明甲關閉了圖片同步。看完後改回來。
24. 暫停時複製一張圖片。預期：不會傳出，結束暫停後也不會。
25. 「清除全部」。預期：兩台的圖片都消失。
26. 複製十幾張截圖之後，看背景服務使用的記憶體。預期：比剛啟動時多不到 100 MB。

### 九、回到 0.1.1

27. 只有真的要換回舊版時才做：先把「同步圖片」開啟，再依 [INSTALL.md](INSTALL.md#going-back-to-an-older-version) 安裝舊版；`state` 不需要還原。預期：0.1.1 正常啟動。沒有先開啟時它會拒絕啟動，並指出 `images`；刪除那一行即可。

### 十、GNOME 擴充套件的說明與按鈕（0.2.1）

**狀態：2027-01-02 您在 Ubuntu 上試過第 31 步，通過。其他步驟未確認。** 判斷、啟用與移除在 CI 上真正的 GNOME Shell 46 執行過；登出只用假的服務測試過，因為那裡沒有可以登出的工作階段。

在乙（Ubuntu 與 GNOME）進行，全部在視窗裡操作。**第 30 步會真的登出，請先存檔。**

28. 更新到 0.2.1，不要登出，開啟 rclinc。預期：從 0.2.0 更新時沒有新的訊息，因為擴充套件的介面沒有改變。擴充套件裡的一項修正要登出再登入後才會生效；從 0.1.1 更新時顯示「需要重新登入，才能使用新的擴充套件」與「立即登出」。
29. 按「立即登出」。預期：說明登出會關閉所有開啟的程式、請先存檔。按「取消」，預期：回到原來的畫面，什麼都沒有改變。
30. 再按一次，並在說明的頁面按「立即登出」。預期：出現 **GNOME 自己的**登出對話框。先按取消，預期：沒有登出；再做一次並確認，重新登入後，預期：訊息消失，圖片可以同步。
31. 在 GNOME 的「擴充套件」應用程式關閉 rclinc，再開啟 rclinc 的「檢查」並按「開始檢查」。預期：只有**一個**項目，寫著「GNOME 擴充套件還沒有啟用」，裡面有「啟用」按鈕。按下後不需要登出，預期：說「已經啟用擴充套件。」，之後複製的文字與圖片會傳到甲。
32. 如果家目錄還有舊版的那一份（沒有就跳過，不需要特地放回去）：預期顯示「目前使用的是舊的擴充套件，不是新的」。按「移除舊的擴充套件」，預期：列出資料夾的位置，並說明裝置與設定不受影響。確認後，預期：提示重新登入，登入後恢復正常。
33. 第一次設定（只在沒有設定過的電腦或測試用的帳號）：安裝後登出再登入，開啟 rclinc 並完成設定。預期：在「登入時自動啟動」之後出現「在 GNOME 上還有一個步驟」，按「啟用」後繼續到最後一頁。

### 失敗時另外收集

- 兩台的 `rclinc history`（不要加 `--show`，圖片只會列出尺寸與大小）、`rclinc events`、`rclinc doctor --redact` 與 `rclinc --version`。
- 資料目錄中的 `daemon.log`。它不含圖片的內容。
- 來源與貼上的程式名稱與版本。
- macOS 可以列出剪貼簿有哪些格式，這不會顯示內容：`osascript -e 'clipboard info'`。Linux 是 `wl-paste --list-types` 或 `xclip -selection clipboard -o -t TARGETS`。

## 22. Android

**狀態：從來沒有在實體的手機或平板上執行過。** 開發時只有模擬器，由 CI 在 Android 14、15 與 17 上自動測試。下面標為「預期」的內容都是依程式、官方文件與模擬器推定的。

您的手機是 ASUS Zenfone 9 與 Android 14。有兩件事在它上面看不到，**只在模擬器上驗證**：Android 17 對區域網路的詢問，以及 Android 15 對背景服務時間的限制。

### 前十分鐘

依風險由高到低排列，先做這四項。**不需要接電腦**：每一項失敗時，到 rclinc 的「檢查」頁按「開始檢查」，再把最下方「不含名稱與位址的報告」複製下來傳給自己。報告也不含複製的內容。下面以英文小寫標示的是報告中每一行的名稱，例如 `discovery`。

先安裝並配對（見下面的「安裝」），再依序做：

**1. 沒有網際網路時，兩台能不能互相找到（區域網路探索）**

1. 手機與電腦連到同一個 Wi-Fi，已經配對而且同步正常。
2. 關閉路由器對外的網路，或改用一個沒有對外網路的路由器。手機的行動數據也關閉。
3. 在手機上把 rclinc 從最近使用的 app 中滑掉，再重新開啟，等一分鐘。

| 預期 | 失敗時代表什麼 | 要收集 |
| --- | --- | --- |
| 「裝置」頁顯示電腦「直接連線」 | 手機收不到區域網路的廣播（mDNS）。有網際網路時不受影響。常見原因是路由器隔離無線裝置，或系統的省電限制 | 報告的 `local_network`、`network` 與 `discovery`；路由器的型號；把手機開成熱點給電腦連接時是否成功 |

這一項失敗**不影響**用 QR code 配對，也不影響有網際網路時的同步。

**2. app 在背景時能不能寫入剪貼簿**

1. 在 rclinc 的設定開啟「保持連線」，允許通知。
2. 回到主畫面，開啟瀏覽器或記事本。
3. 在電腦複製一段沒有隱私的文字，等五秒，在手機的那個 app 貼上。

| 預期 | 失敗時代表什麼 | 要收集 |
| --- | --- | --- |
| 貼上的是電腦剛複製的文字。模擬器上是這個結果 | 這支手機的系統不讓背景的 app 寫入剪貼簿。官方文件沒有說明這件事。rclinc 回到前景時會發現，之後改為每次顯示通知，按一下通知就能貼上 | 重新開啟 rclinc 之後報告的 `clipboard`；有沒有出現通知；按下通知之後能不能貼上 |

**3. 「保持連線」能維持多久**

1. 「保持連線」開啟。關閉螢幕，手機放著不動一小時，不要充電。
2. 在電腦複製一段文字，然後拿起手機、解鎖，立刻看通知與「最近複製」。

| 預期 | 失敗時代表什麼 | 要收集 |
| --- | --- | --- |
| 「保持連線」的通知還在，文字在解鎖後幾秒內出現。手機靜置時系統會暫停網路，所以螢幕關閉期間晚到是正常的 | 通知不見了：系統或 ASUS 的省電管理結束了 rclinc。依「檢查」頁的說明，在「設定 > 電池 > 自啟動管理」允許 rclinc，再試一次 | 通知還在不在；報告的 `background`；改過自啟動管理之後是否不同；開始與結束時的電量 |

rclinc 在 Zenfone 9 上是否需要改「自啟動管理」，**未確認**。ASUS 只說明關閉它可能延遲通知，見 [ANDROID.md](ANDROID.md#phones-from-asus)。

**4. 用相機掃描 QR code**

1. 在電腦的「裝置」頁按「加入新裝置」。
2. 在手機按「掃描 QR code」，允許使用相機，對準螢幕。

| 預期 | 失敗時代表什麼 | 要收集 |
| --- | --- | --- |
| 幾秒內讀到，顯示電腦的 ID 並詢問是否連接 | 畫面是黑的：相機沒有開啟。看得到畫面但讀不到：對焦、反光或解析度的問題。模擬器的相機是假的，所以從來沒有讀過真正的螢幕 | 畫面是黑的還是有影像；大約多遠；電腦是淺色還是深色的螢幕；報告的 `camera` |

失敗時改為輸入六位數字就能繼續，後面的項目都不需要相機。

### 安裝

5. 在 GitHub 的 Actions 開啟 `phase-8` 最後一次成功的「CI」，登入後在最下方下載 `rclinc-android-debug`，解壓縮得到 `app-universal-debug.apk`。
6. 把它傳到手機並開啟。預期：系統詢問是否允許這個來源安裝 app；Play Protect 可能另外警告。請記下每一個畫面的文字，說明文件目前只依官方文件撰寫。
7. 首次設定：取名、選擇已經有其他裝置、掃描或輸入配對碼。預期：電腦的「裝置」頁出現這支手機，名稱下方寫著「手機」。

### 傳送

每一項都在電腦上貼上，確認內容相同：

8. 在瀏覽器選取文字，按「分享」，選「傳到我的裝置」。
9. 選取文字，在跳出的選單中選「傳到我的裝置」。它可能在三個點的選單裡；瀏覽器或 ASUS 的鍵盤也可能不顯示它，請記下是哪一個 app。
10. 複製文字，拉下快速設定，加入「傳送剪貼簿」方塊之後按它。
11. 複製文字，開啟 rclinc，按「傳送剪貼簿」。預期：只有按下之後，系統才顯示 rclinc 讀取了剪貼簿。
12. 從密碼管理程式複製密碼，再按「傳送剪貼簿」。預期：不會傳送，並說明原因。**不是每個密碼管理程式都會標記，** 沒有標記時 rclinc 無從得知，請記下名稱。先用假的密碼試。

### 接收

13. rclinc 在前景時在電腦複製文字。預期：立刻可以在手機貼上。
14. 關閉「保持連線」，把 rclinc 放到背景十分鐘，期間在電腦複製兩段文字，再開啟 rclinc。預期：剪貼簿是最新的一段，「最近複製」兩段都有。
15. 從 Wi-Fi 切換到行動數據，再切換回來。預期：一分鐘內重新連線。
16. 重新開機。預期：rclinc 不會自己啟動，開啟一次之後恢復。

### 圖片

17. 分享一張**直向拍攝**的相片到電腦。預期：在電腦上是正的。系統轉換時是否依照相片記錄的方向，**未確認**。
18. 分享一張很大的相片。預期：詢問要不要傳送較小的副本。
19. 在電腦複製螢幕截圖，在手機的通訊軟體貼上。有些 app 不接受貼上圖片，請記下名稱。
20. 使用行動數據時在電腦複製圖片。預期：手機顯示「按一下以取得」，按下後取得。

### 其他

21. 系統語言分別是繁體中文與英文，各看一次每一頁。把系統的字體放大到最大，再看一次。
22. 擷取 rclinc 的畫面。預期：得到黑色的圖片，或系統說明不能擷取。
23. 手機有內建的跨裝置剪貼簿時，例如 ASUS 或 Google 提供的，兩者同時開啟，看會不會重複。**未確認**。
24. 在電腦的「裝置」頁移除這支手機。預期：手機顯示它已經被移除，而且不再收到任何東西。
25. 開啟「保持連線」使用一天，在系統的電池頁看 rclinc 的用電比例。

### 失敗時另外收集

- 手機的型號與 Android 版本、第幾步、畫面上的文字、大約的時間。
- 「檢查」頁的報告。它在那一頁的最下方，可以直接複製。
- 電腦那一邊：`rclinc doctor` 的輸出。
- 不要傳送擷取的系統日誌：裡面有其他 app 的資料。
