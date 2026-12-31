# rclinc 第七階段報告：圖片同步（0.2.0）

日期：2026-12-31。分支：`phase-7`，接在 `main` 的 `3fbb67f`（`v0.1.1`）之後，是線性的歷史。

本報告只寫實際執行過並看到結果的事。沒有驗證的列在[第 14 節](#14-未經執行驗證的部分)，查不到的寫「未確認」。

## 1. 總覽

I0 到 I9 都完成了，沒有刪減範圍，也沒有卡住的項目。沒有推送 `main` 或標籤，沒有 force push，沒有建立 release 或 pull request。

**最重要的保留：還沒有任何人親手複製並貼上過圖片。** 每個後端都在 CI 上對真正的剪貼簿測試過，但圖片與另一個程式都由測試產生。

| 階段目標 | 結果 |
| --- | --- |
| 1. 複製的圖片會出現在其他裝置的剪貼簿與「最近複製」 | 達成，自動化測試 |
| 2. `0.2.0` 與 `0.1.x` 可以在同一個群組，畫面會說明 | 達成，以真正的 `0.1.1` 程式測試 |
| 3. 圖片只放在記憶體，有明確的上限 | 達成。連續 20 張 16 MiB 的圖片，在 macOS 最多比原本多 78.0 MiB。在 Linux 多 81.6 MiB |
| 4. 敏感標記、暫停、方向與隱藏對圖片同樣有效 | 達成 |
| 5. 圖形介面有縮圖並可再次複製；命令列可以列出與再次複製 | 達成 |
| 6. 協定具備手機版需要的三項能力 | 達成：內容另外取得、`capabilities`、`kind` |

| 平台 | 圖片同步做到哪一步 |
| --- | --- |
| macOS | 讀寫都在 CI 的真正剪貼簿上通過，Intel 與 Apple 晶片都有 |
| Windows | 讀寫都在 CI 的真正剪貼簿上通過（Windows Server）。沒有在虛擬機或實體電腦上試過這一版 |
| Linux，GNOME 46 | 讀寫都在 CI 的真正 GNOME Shell 上通過，沒有螢幕。**更新後要登出再登入** |
| Linux，X11 | 讀寫都在 CI 的虛擬螢幕上通過 |
| Linux，其他 Wayland 桌面 | 讀寫都在 CI 的 Sway 上通過，沒有螢幕。KDE Plasma 與其他桌面沒有試過 |

## 2. 里程碑狀態

本機標籤沒有推送。「檢查」是三個平台的測試工作，「介面」是圖形介面的工作，依 macOS／Linux／Windows 排列。

| 里程碑 | 狀態 | 本機標籤 | CI 執行 | 檢查 | 介面 |
| --- | --- | --- | --- | --- | --- |
| I0 分支與基準 | 完成 | `i0-baseline` | 52746493286 | 取消／通過／通過 | 通過／通過／通過 |
| I1 第 2 版的型別 | 完成 | `i1-second-version` | 沒有自己的執行，包含在 I2 | – | – |
| I2 兩個版本並存 | 完成 | `i2-both-versions` | 52750247237 | 取消／通過／通過 | 通過／通過／通過 |
| I3 內容 | 完成 | `i3-contents` | 52753307603 | 取消／通過／通過 | 取消／通過／通過 |
| I4 macOS 與 Windows | 完成 | `i4-clipboards` | 52756616360 | 通過／通過／通過 | 通過／通過／通過 |
| I5 Linux 與 GNOME | 完成 | `i5-linux` | 52955386349；`Desktops` 52957970201 | 通過／通過／通過 | 通過／通過／通過 |
| I6 daemon 與命令列 | 完成 | `i6-daemon` | 52957970181 | 通過／通過／通過 | 通過／通過／通過 |
| I7 圖形介面 | 完成 | `i7-gui` | 見下 | 見下 | 見下 |
| I8 整合測試 | 完成 | `i8-together` | 見下 | 見下 | 見下 |
| I9 文件與報告 | 完成 | `i9-report` | 見下 | 見下 | 見下 |

- **被取消不算通過。** I0 到 I3 的 macOS 工作還在等機器時，已經有更新的 commit，所以取消了。後面完整通過的執行包含它們的全部內容。
- GNOME 與 Sway 在另一個 workflow `Desktops`。執行 52957970201（`5488f3f`）兩者都通過。之前的四次在 GNOME 失敗：先找出擴充套件在程式結束時會重複回報的錯誤，分三次修正（`2a32cc6`、`b4ab4b3`、`3eedea7`）；最後剩下的是測試的寫法，見[第 12 節](#12-與本文件不同之處)的 8。

**程式最後一次改變的 commit 是 `285852f`。[CI 執行 52967288748](https://github.com/vito-lin-dev/rclinc/actions/runs/52967288748) 的 16 個工作全部通過：** 三個平台的檢查、三個平台的介面、Intel Mac 的剪貼簿、與舊版一起、四個執行檔與四個安裝檔。`macos-latest` 第一次沒有分配到機器，重跑後實際執行並通過。[`Desktops` 執行 52967288786](https://github.com/vito-lin-dev/rclinc/actions/runs/52967288786) 的 GNOME 與 Sway 也通過。I7、I8、I9 的結果就是這兩次。

在它之前，執行 52959832892（`9a9fbf5`）全部通過，執行 52963211200（`61868d1`，只多了文件）卻在 Linux 失敗，由此找到[第 6 節](#6-記憶體)的問題。

它之後只有這份報告與測試數量的 commit，會再完整執行一次，結果在[分支的執行紀錄](https://github.com/vito-lin-dev/rclinc/actions?query=branch%3Aphase-7)，也會在對話中回報。

## 3. 協定第 2 版的摘要

完整描述在 [PROTOCOL.md](PROTOCOL.md#rclincsync2)。`rclinc/sync/1`、`rclinc/pair/1` 與 `state` 的格式都沒有改變。

| 規格的設計 | 實作 |
| --- | --- |
| 同時提出兩個 ALPN，第 2 版優先 | 相同。**但實際由接受端選擇**，因為 iroh 是這樣處理的，所以接受端的清單以第 2 版為先 |
| 一條連線只用一個版本 | 相同 |
| `Hello.version` 是 2 | 相同 |
| `Hello` 新增三個欄位 | `capabilities: u64`，位元 0 是「想收到圖片」；`kind: u8`，1 桌面、2 手機、3 平板，其他值視為其他；`app`，最多 32 個可見的 ASCII 字元 |
| `Item.text` 改為 `content` | 0 是文字，1 是圖片：`format`（0 是 PNG）、寬、高、位元組數，都是 `u32` |
| `hash` 是 PNG 位元組的 SHA-256 | 相同 |
| 另開串流取得圖片 | 送出 32 位元組的 `hash`；回覆 1 位元組的狀態、4 位元組的長度、內容 |
| 額外串流的數量有上限 | 同時最多 4 個串流，包含主要的那一個；同時最多送出 2 張圖片給一台裝置 |

其他限制：一張圖片 16 MiB、5000 萬像素、單邊 16384 像素，都是協定的常數。15 秒沒有下一段或總共超過 10 分鐘就放棄。訊息的編號與第 1 版相同，沒有新的訊息。

## 4. 每個剪貼簿後端

| 後端 | 讀取 | 寫入 | 辨認自己的寫入 |
| --- | --- | --- | --- |
| macOS | `public.png`，其次 `public.tiff` | `public.png` | `changeCount` |
| Windows | `PNG`，其次 `CF_DIBV5`、`CF_DIB` | `PNG` 與 `CF_DIBV5` | 剪貼簿的序號 |
| X11 | `image/png`，大的圖片分段（INCR） | `image/png`，同樣分段 | 提供圖片的視窗 |
| 其他 Wayland 桌面 | `image/png` | `image/png` | 圖片旁邊另外提供一個名稱含有行程編號的格式 |
| GNOME | `image/png`，經由擴充套件 | 同左 | 寫入期間觸發的擁有者改變 |

daemon 另外比對像素指紋：兩張圖片的位元組不同但像素相同時，視為同一張。

**在真正的剪貼簿上測到的**，五個後端都執行同樣的五項：

1. 自己寫入的圖片沒有回報；另一個程式複製同一張圖片時有回報，而且指紋相同（S28）。
2. 另一個程式複製的圖片讀得到，自己寫入的圖片另一個程式也讀得到，像素相同。
3. 文字與圖片同時存在時只有文字；複製檔案時什麼都沒有。
4. 被標記為敏感的、超過上限的圖片不讀取。
5. 好幾 MB 的圖片完整通過。

「另一個程式」在 macOS 是 `osascript`，Windows 是 PowerShell 與 .NET，Linux 是 `xclip` 與 `wl-clipboard`。

**沒有測到的：** 真正的截圖、瀏覽器、文書軟體、通訊軟體；macOS 截圖實際提供哪些格式；KDE Plasma；帶色彩描述檔的圖片。

## 5. 新舊版本共存

`scripts/interop.sh v0.1.1` 建置真正的 `v0.1.1`，在開發機與 CI（Linux）上通過：

- 兩個角色各一次：配對、兩個方向的文字、清除、撤銷。兩邊的事件紀錄都沒有協定違規。
- **新增：** 兩台 `0.2.0` 與一台 `0.1.1` 在同一個群組，分別由新版與舊版建立。圖片在兩台新版之間雙向傳遞，三台互相收到所有文字，舊版的歷史只有文字而且順序相同，沒有任何一台回報協定違規。

另外：

- `0.2.0` 在第 1 版連線上送出的位元組，與以 `0.1.1` 的原始碼錄下的 53 則訊息的摘要相同（S30）。
- 第 1 版協定的既有測試全部保留，斷言沒有更動。
- 已知限制：兩台新版只能透過一台舊版相連時，圖片不會通過。

## 6. 記憶體

| 量測 | 數字 |
| --- | --- |
| 基準：`0.1.1` 閒置，最佳化的版本，macOS | 13.8 MiB |
| 測試中的 daemon，沒有最佳化，傳圖片之前 | 25.2 MiB |
| 傳了 4 張 16 MiB 之後（保存量達到上限 64 MiB） | 約 90 MiB |
| 連續 20 張之後的最高值，包含檢查一張 5000 萬像素的圖片 | 103.2 MiB |

最高值比之前多 78.0 MiB，上限是 100 MiB。第 5 張之後不再增加。I3 當時只量了 5 張，多 65.1 MiB。每張 16 MiB 的圖片在同一台電腦上約 0.65 秒，期間一則文字來回最慢 60 毫秒。

測試用的剪貼簿原本會保留每一次寫入的內容，讓 20 張的結果看起來達到 282.9 MiB。真正的剪貼簿只有最後一張，所以測試每次量完就清掉那份紀錄。

**Linux 上原本會超過上限，已經修正。** 執行 52963211200 在 Linux 量到多 113.6 MiB，測試失敗；程式相同的前一次執行剛好通過。原因是 Linux 的記憶體配置器：大的區塊由各執行緒自己的區域提供，釋放後留下空洞，不還給系統。現在 1 MiB 以上的圖片使用直接向系統要的記憶體，釋放時立刻歸還。測試的上限沒有改變。

修正後在 Linux 的 CI（執行 52967288748）：之前 34.1 MiB，最高 115.7 MiB，多 81.6 MiB。第 4 張之後固定在 99.7 MiB 左右，不再往上跳。CI 現在每次都把這些數字寫進日誌。

Windows、最佳化的版本與真正的剪貼簿沒有量過。

## 7. 「開發前必須確認」

| 項目 | 結果 | 來源 |
| --- | --- | --- |
| 1. iroh 的雙向串流 | 任一方都可以隨時開啟；同時數量由傳輸設定限制，這裡是 4。以串流的優先順序讓訊息先走 | iroh 1.7.0 原始碼與 docs.rs |
| 2. macOS 的型別 | `public.png`、`public.tiff`，並由測試比對 AppKit 的常數。**截圖提供哪些型別：未確認。常見程式能否貼上：未確認** | developer.apple.com；CI |
| 3. Windows 的格式 | `CF_DIBV5` 的高度為正時由下往上；透明度由標頭的遮罩指定。`CF_BITMAP`、`CF_DIB`、`CF_DIBV5` 之間由系統互相轉換。`PNG` 這個名稱：**沒有找到 Microsoft 的說明**，是瀏覽器等程式的慣例 | learn.microsoft.com：Clipboard Formats、BITMAPV5HEADER |
| 4. Linux 的函式庫 | `arboard` 3.7.0 只處理解開的 RGBA，送出時沒有 INCR，所以不用於圖片。`wl-clipboard-rs` 0.9.5 可以直接用。X11 另外實作 INCR | 兩者的原始碼 |
| 5. GNOME | `set_content(type, mimetype, bytes)` 可用。讀取改用 `Meta.Selection.transfer_async`，因為它可以限制長度。D-Bus 的訊息上限 128 MiB、陣列 64 MiB，16 MiB 不需要檔案 | gnome.pages.gitlab.gnome.org、gjs-docs.gnome.org、D-Bus 規格 |
| 6. PNG 套件 | `png` 0.18.1，本身 `forbid(unsafe_code)`，最低 Rust 1.73；可以限制記憶體、逐列讀取、只讀標頭 | 原始碼與 docs.rs |
| 7. 辨認自己的寫入 | 五個後端都可以，見第 4 節。CI 沒有看到系統在寫入之後自行轉換而再次通知；指紋是針對這種情況的第二道防線 | CI |
| 8. 內容安全政策 | `data:` 與 `blob:` 都不需要，見第 12 節的 5 | 自我測試 |
| 9. 文字與圖片同時存在的來源 | **未確認**，沒有查到官方說明。列入 [VERIFY.md](VERIFY.md#21-圖片同步) | – |

## 8. 測試結果

基準是 `3fbb67f`，CI 執行 52640758723。表中是「Tests」步驟通過的數量，括號內是預設忽略的。

| | macOS | Linux | Windows |
| --- | --- | --- | --- |
| 基準 | 499（9） | 496（11） | 479（12） |
| 現在 | 615（16） | 611（19） | 590（18） |
| 圖形介面，基準 | 38（13） | 38（13） | 38（13） |
| 圖形介面，現在 | 39（13） | 39（13） | 39（13） |

- 「現在」的數字取自 CI 執行 52967288748（`285852f`），沒有失敗。
- 圖形介面的自我測試在三個平台都顯示了含有圖片的頁面，讀回文字、縮圖的尺寸與顏色。開發機上是 302 個畫面。
- GNOME 與 Sway 上各另外執行 9 項真正剪貼簿的測試：4 項文字、5 項圖片。

- 沒有刪除或放寬測試，沒有關閉 lint。既有命令列測試的斷言沒有更動。
- 預設忽略的測試與原因逐項列在 [TEST-COVERAGE.md](TEST-COVERAGE.md#預設忽略的測試)。新增的是真正剪貼簿上的圖片測試（會覆蓋剪貼簿，只在 CI 執行）、記憶體測試的另一個行程，以及由 `scripts/interop.sh` 執行的那一項。
- `scripts/check-extension.sh`：26 項通過，原本 12 項。

## 9. 安全不變量

| 編號 | 測試 |
| --- | --- |
| S26 圖片、縮圖與指紋不寫入磁碟或日誌 | `invariant_s26_nothing_of_an_image_is_on_disk_or_in_logs`：複製、同步、縮圖、再次複製、損壞、敏感、清除之後，在資料目錄與最詳細的日誌裡搜尋圖片、縮圖與指紋的多種寫法。圖形介面的目錄由 `invariant_s20_s21_the_window_shows_text_as_it_is_and_keeps_none` 搜尋 |
| S27 檢查通過之前不寫入、不解開 | `invariant_s27_…` 共 7 項：長度、雜湊、不是 PNG、截斷、宣告 60000×60000、只有標頭、尺寸不符，以及任意損壞的檔案（屬性測試） |
| S28 自己寫入的圖片不成為新項目 | `invariant_s28_our_own_image_is_not_reported_but_that_of_others_is` 在五個真正的剪貼簿上；`invariant_s28_an_image_reaches_the_other_clipboard_once` 在兩台裝置之間，包含轉換過的檔案；核心另有 2 項 |
| S29 前端只收到縮圖 | `invariant_s29_clients_only_get_the_thumbnail`（控制通道的所有回應）、`…_the_page_only_gets_the_thumbnails_it_shows`、`…_the_bytes_of_a_picture_are_not_part_of_the_page` |
| S30 第 1 版的位元組不變 | `invariant_s30_old_devices_get_the_same_bytes_as_from_0_1_1`、`…_old_devices_get_every_text_and_no_image`、`…_the_greeting_has_not_changed`，以及 `scripts/interop.sh` |
| S31 歷史一致 | `invariant_s31_…` 共 3 項屬性測試：全部新版或新舊混合的四台裝置，隨機複製、清除、斷線、重新啟動與撤銷 |

延伸的部分：

- **S18、S19：** 描述圖片的文字由程式產生，只有數字來自其他裝置。對方的程式版本限制為 32 個可見的 ASCII 字元。
- **S20：** 頁面的內容安全政策沒有改變，靜態檢查通過。
- **S21：** 同 S26。
- **S22：** 網頁多了一個指令 `picture`，參數是識別碼，只傳回畫面上正在顯示的縮圖；其他識別碼、路徑與型別都被拒絕。「再次複製」沿用既有的指令。

## 10. 行為變更

- 圖片預設會同步。設定的「同步圖片」或 `config.toml` 的 `sync.images = false` 可以關閉。
- 「最近複製」、`rclinc history`、`copy`、`pick` 都有圖片，圖片佔用 10 個項目中的位置。
- `rclinc copy` 選到不在本機的圖片時，會等到取得為止；沒有裝置能傳送時失敗。
- `rclinc peers` 與「裝置」顯示對方的版本，以及舊版不會收到圖片。
- `--json`：`status` 新增 `images`，`peers` 新增 `about`，`history` 新增 `image`。既有欄位不變，**但圖片的項目沒有 `text`**，假設它一定存在的腳本需要修改；[LAUNCHERS.md](LAUNCHERS.md) 的範例已更新。
- `status` 的 `dropped_sensitive`、`dropped_too_large`、`unknown_sensitivity` 也計算圖片。
- GNOME：更新後要登出再登入，之前只能同步文字，狀態是 `degraded`。
- 控制通道是第 3 版，不同版本的圖形介面與 daemon 會互相說明版本不符。兩個舊版的 daemon 仍然可以被新版結束。
- 修正：在 GNOME 上，複製文字的程式結束後，同一段文字可能再被回報一次。`0.1.1` 也有這個問題。

## 11. 介面文字

| 位置 | English | 繁體中文 |
| --- | --- | --- |
| 最近複製 | Image, {width} × {height} | 圖片，{width} × {height} |
| 最近複製 | {count} MB | {count} MB |
| 最近複製 | Click to get it | 按一下以取得 |
| 最近複製 | On its way: {percent}% | 正在取得：{percent}% |
| 最近複製 | This image is no longer available | 這張圖片已經無法取得 |
| 最近複製 | The image is on its way. You can paste it as soon as it is here. | 正在取得這張圖片，完成後就可以貼上。 |
| 裝置 | This device has an older version of rclinc and gets no images. | 這台裝置的 rclinc 版本較舊，不會收到圖片。 |
| 裝置 | Images are turned off on this device. | 這台裝置關閉了圖片同步。 |
| 裝置 | Version: {version} | 版本：{version} |
| 事件 | The image is too large. It stays on this computer. | 圖片太大，沒有同步。 |
| 事件 | No other device could send the image. You can try again. | 沒有其他裝置能傳送這張圖片，你可以再試一次。 |
| 設定 | Share images | 同步圖片 |
| 設定 | Images that you copy are shared as well, up to 16 MB each. Devices with an older version of rclinc get none. | 複製的圖片也會分享，每張最多 16 MB。使用舊版 rclinc 的裝置不會收到圖片。 |
| 說明 | The image could not be fetched. None of the devices that are connected now could send it. Try again, or turn on the computer where it was copied. | 無法取得這張圖片。目前連線的裝置都無法傳送它。請再試一次，或開啟當初複製它的電腦。 |
| 說明 | Images cannot be shared from this computer yet. The GNOME extension in use is from an older version of rclinc. Texts are shared as usual. Log out and log in again. If this does not go away, install the extension that comes with this version. | 這台電腦還無法同步圖片。目前使用的 GNOME 擴充套件來自舊版的 rclinc。文字的同步不受影響。請登出再重新登入。如果沒有改善，請安裝這個版本附帶的擴充套件。 |

修改的：

| 原本 | 現在 |
| --- | --- |
| Hide copied texts／隱藏複製的文字 | Hide what was copied／隱藏複製的內容 |
| …where a text comes from and how long it is, until you ask for it.／「最近複製的內容」只會顯示來源與長度，需要時再顯示文字。 | …where something comes from and how large it is, until you ask for it.／「最近複製的內容」只會顯示來源與大小，需要時再顯示內容。 |
| Changes of the last three settings…／更改最後三項設定時… | Changes of the last four settings…／更改最後四項設定時… |
| Copy a text on one computer… rclinc shares the text you copy…／在一台電腦複製文字…共用複製的文字。 | Copy a text or an image on one computer… rclinc shares what you copy…／在一台電腦複製文字或圖片…共用複製的內容。 |
| This text cannot be copied again／無法再次複製這段文字 | This cannot be copied again／無法再次複製這個項目 |
| 之後複製的文字會出現在這裡。（英文不變） | 之後複製的內容會出現在這裡。 |

## 12. 與本文件不同之處

1. **由接受端選擇協定版本，不是撥號端。** iroh 是這樣運作的。結果相同：兩邊都會時使用第 2 版。
2. **擴充套件以 `Meta.Selection.transfer_async` 讀取，不是 `St.Clipboard`。** 後者沒有長度限制，一張很大的圖片會佔滿 GNOME Shell 的記憶體。寫入仍使用 `St.Clipboard`。
3. **Linux 上，`text/uri-list` 只會擋下圖片，不會擋下文字。** 有些程式複製連結時也提供它。檔案由檔案管理員專用的三種格式辨認。
4. **同時最多取得兩張圖片：** 最新的一張，以及使用者選的一張。規格沒有寫；這讓暫時需要的記憶體有上限。
5. **內容安全政策完全沒有改變。** 規格預期要開放 `data:` 或 `blob:`。頁面改以新的指令取得縮圖的位元組，畫在 `<canvas>` 上，兩者都不需要。
6. **新增的前端指令只有一個。** 規格列出「取得縮圖」與「要求取得內容」；後者就是既有的「再次複製」。
7. **`scripts/interop.sh` 的圖片部分是 Rust 的測試**，由腳本把舊版程式的路徑交給它。命令列沒有複製圖片的方法，也不應該為了測試而加上。
8. **GNOME 的測試讓其他程式一直執行到最後。** 原本每個程式複製完就結束，正好遇到下一個程式複製時，GNOME 會把前一個的內容放回去，測試因此失敗。這是 GNOME 的行為，rclinc 無法避免；測試的斷言沒有放寬。
9. **新增直接相依 `bytes` 與 `memmap2`**，理由見第 15 節。
10. **超過時間才放棄的上限（15 秒、10 分鐘）是自訂的**，規格沒有數字。
11. **經過中繼時不自動取得大圖片的規則，只在核心以模擬的連線測試。** 沒有經過真正的中繼。

## 13. 卡住的項目

無。`docs/BLOCKED.md` 沒有內容。

## 14. 未經執行驗證的部分

2026-12-31，擁有者對「手動試圖片」、「接受 `memmap2`」與「合併並發佈候選版」三項都回覆可以。回覆沒有說明試過哪些電腦、程式與步驟，所以下列項目仍然視為未確認，`VERIFY.md` 的結果欄也沒有填寫。

- **真人在任何平台上複製與貼上圖片。** 步驟在 [VERIFY.md 第 21 部分](VERIFY.md#21-圖片同步)。
- **任何常見程式的相容性：** 截圖工具、瀏覽器、文書、通訊與繪圖軟體，複製與貼上都沒有試過。
- **實體的 Windows 電腦。** 這一版也沒有在 Windows 虛擬機裡試過，只有 CI。
- **兩台實體電腦之間的圖片，以及經過公用中繼的情況。** 自動化測試都在同一台電腦上，速度與進度的顯示沒有在真正的網路上看過。
- **有螢幕的 GNOME 與登出再登入的過程。** 擴充套件較舊的情況以替身測試。
- **KDE Plasma、Hyprland 等其他 Wayland 桌面，** 以及有螢幕的 X11 桌面。
- **從 `0.1.1` 的安裝檔更新到 `0.2.0`，** 以及回到 `0.1.1`。
- **真正的密碼管理員標記圖片。** 標記由測試產生。
- **介紹頁：** 內容已更新並通過檢查，沒有發佈。

## 15. 相依套件

| 套件 | 版本 | 理由 | `unsafe` |
| --- | --- | --- | --- |
| `png` | 0.18.1 | 讀寫 PNG，規格允許 | 本身沒有（`forbid`） |
| ├ `fdeflate`、`miniz_oxide`、`adler2` | 0.3.7、0.8.9、2.0.1 | `png` 與 `flate2` 使用 | 沒有（`forbid`） |
| ├ `flate2`、`crc32fast`、`simd-adler32` | 1.1.11、1.5.6、0.3.10 | `png` 使用 | **有** |
| `memmap2` | 0.9.12 | 大的圖片使用直接向系統要、釋放時立刻歸還的記憶體，見第 6 節。只使用不對應檔案的那一種，呼叫它不需要 `unsafe` | **有** |
| `bytes` | 1.12.2 | iroh 本來就使用同一版，改為直接相依。送出圖片時不必多做一份沒有人清除的複本 | **有** |

- `Cargo.lock` 另外列出 `zlib-rs` 與第二個版本的 `miniz_oxide`，是 `flate2` 的選用功能，沒有編譯進程式。
- 既有的 `objc2-app-kit` 與 `objc2-foundation` 多開啟了圖片與資料相關的功能。
- 新的 crate `rclinc-image` 沒有 `unsafe`。專案自己的 `unsafe` 仍然只在 `rclinc-clipboard` 的 Windows 與 macOS 程式，每一處都有 `// SAFETY:` 說明。

## 16. 第八階段開始前建議處理的事項

1. **先做完 [VERIFY.md 第 21 部分](VERIFY.md#21-圖片同步)，** 尤其是「每張圖片只多出一個項目」與常見程式能否貼上。這是目前最大的未知。
2. **`rclinc --version` 只列出 `rclinc/sync/1`。** 有一項既有的測試固定了這幾行，本階段不得更動斷言。建議由您決定加上 `rclinc/sync/2`。
3. **連續收到兩張圖片後，再複製第一張，第一次沒有反應。** 它會被當成自己寫入的延遲通知。再複製一次就會成功。
4. **考慮支援只提供 JPEG 的來源。** 要先從第 1 點知道有多常發生。
5. **介紹頁在合併進 `main` 時就會發佈，** 內容寫著可以分享圖片。請在準備好發佈 `0.2.0` 時才合併，或合併後盡快發佈。
6. **`0.2.0` 的 release 說明要請 GNOME 使用者登出再登入。**
