# rclinc 第五階段報告：圖形介面

日期：2026-12-27。分支：`phase-5`，接在 `main` 的 `daad26f` 之後。

本報告只寫實際執行過並看到結果的事。沒有執行過的都列在第 11 節。執行編號都是 GitHub Actions 的 run ID。

## 1. 總覽

**完成到 G7，沒有放棄的里程碑。** 一般使用者可以下載一個安裝檔，不用終端機就完成設定。

**在 Windows 虛擬機中，已經從安裝檔開始操作過每一個畫面。** 操作與看截圖的是開發用的 AI，不是真人。

**擁有者在 2026-12-27 以 `4bd71d7` 的安裝檔實測 macOS（Apple silicon）與 Ubuntu（GNOME 46），列出的項目都通過**，見第 3 節。實體的 Windows 電腦仍然沒有測過。之後的修正在第 14 節。

擁有者在開發期間更改了一項決定：**視窗固定使用淺色**，不跟隨系統的深色模式。語言仍然跟隨系統，可以在設定中切換。

開發期間 `main` 沒有變動，擁有者在實測之後自行合併到 `4bd71d7`。沒有 force push，沒有推送標籤，沒有建立 pull request 或 release。這台 Mac 上正在使用的 rclinc 沒有被更動。

| 階段目標 | 是否達成 |
| --- | --- |
| 1. 一個安裝檔，全程不需要終端機 | macOS 與 Ubuntu：擁有者實測通過。Windows：在虛擬機中完整走過 |
| 2. 日常用語與可以直接按的下一步 | 達成。測試檢查用語，每一則錯誤都有三個部分 |
| 3. 三個平台都有系統匣圖示與小視窗 | 達成。Linux 只在一台 Ubuntu（GNOME 46）看過圖示，不代表所有 GNOME 都會顯示 |
| 4. 繁體中文與英文，可以切換 | 達成 |
| 5. 圖形介面送出通知，Windows 因此也有通知 | 達成，三個平台都看到真正的通知，Windows 是在虛擬機中 |
| 6. 透過同一個程式庫溝通，畫面即時更新 | 達成 |

## 2. 里程碑狀態

下表的 CI 是該里程碑推送時的執行。依照您的指示，推送後沒有停下來等 CI，失敗的部分在之後的里程碑修正。**最新的程式碼是 `fec444f`。含有它的執行 52057443718（`3e4b9b5`，只多了文件）中，三個平台的測試與圖形介面都通過，安裝檔只有 Intel Mac 的失敗。** 失敗發生在打包：macOS 的 `hdiutil` 無法退出暫時的映像檔（`Resource busy`），Tauri 重試三次後放棄。這與 rclinc 的程式無關，同一個工作在 52050444360 通過。打包的腳本現在會在 macOS 上重新打包，最多三次；修正之後的結果要看最後一個 commit。

| 里程碑 | 狀態 | 本機標籤 | CI 執行 | macOS | Linux | Windows |
| --- | --- | --- | --- | --- | --- | --- |
| G0 基準 | 完成 | `g0-baseline` | 見 `docs/PROGRESS.md` | 通過 | 通過 | 通過 |
| G1 控制通道程式庫 | 完成 | `g1-client` | 52044103327 | 通過 | 通過 | 通過 |
| G2 圖形介面的骨架 | 完成 | `g2-gui-skeleton` | 52044742638 | 通過 | 通過 | 圖形介面失敗，已修正 |
| G3 畫面的內容 | 完成 | `g3-ui-model` | 52046965096 | 圖形介面失敗，已修正 | 圖形介面失敗，已修正 | 失敗，已修正 |
| G4 首次設定與背景服務 | 完成 | `g4-setup` | 52048869154 | 通過 | 圖形介面失敗，已修正 | 圖形介面失敗，已修正 |
| G5 主視窗、圖示與通知 | 完成 | `g5-window` | 52049347860 | 通過 | 圖形介面失敗，已修正 | 圖形介面失敗，已修正 |
| G6 安裝檔 | 完成 | `g6-installers` | 52050444360 | 測試被下一次推送取消；安裝檔通過 | 通過 | 測試失敗，已修正；安裝檔通過 |
| G7 測試、文件與報告 | 完成 | `g7-report` | 52057443718 | 通過，除了 Intel 的安裝檔，見上文 | 通過 | 通過 |

本報告的最後一個 commit 無法寫出它自己的執行編號，請在 GitHub 上看最後一個 commit。

## 3. 圖形介面在各平台做到哪一步

| | macOS | Linux | Windows |
| --- | --- | --- | --- |
| 建置 | 通過 | 通過 | 通過 |
| 自我測試（200 個畫面，在真正的視窗中顯示並讀回文字） | 通過，開發機與 CI | 通過，CI 的虛擬螢幕 | 通過，CI |
| 打包 | 兩種架構的 `.dmg` | `.deb` 與 AppImage | x64 的安裝程式 |
| 從安裝檔安裝，執行 `rclinc --version` 與自我測試 | 通過，CI；Intel 最後一次通過是 52050444360 | 通過，CI | 通過，CI |
| 實際操作 | 擁有者，Apple silicon | 擁有者，Ubuntu（GNOME 46） | 虛擬機，由開發用的 AI 操作並看截圖。**沒有真人操作過** |
| 簽章 | 沒有 | 沒有 | 沒有 |

擁有者在 macOS 與 Ubuntu 實測的項目：安裝並開啟、沿用既有的背景服務、系統匣圖示、最近複製、暫停與恢復、關閉後重新開啟、結束後仍同步、首次設定、錯誤的配對碼、通知、移除裝置、檢查頁、重新登入後自動恢復。

Windows 虛擬機是 Mac 上的 Windows 11 ARM64，以模擬方式執行 x64 的程式。另一台裝置是同一台虛擬機中的第二個 rclinc。兩者都沒有使用公用的伺服器。

在虛擬機中看過的畫面，截圖在 `~/VMs/windows-rclinc/screenshots-phase5/`（不在專案內）：

| 截圖 | 內容 |
| --- | --- |
| 00 | SmartScreen 的警告 |
| 01–04、44、45、49 | 安裝、更新與移除 |
| 05–16 | 第一次開啟、防火牆的詢問、首次設定的每一個畫面，以及配對 |
| 17–25 | 圖示、最近複製、裝置、檢查、設定、隱藏文字 |
| 26–29 | 英文介面 |
| 30–33 | 移除裝置、關閉與結束時的說明、圖示的選單 |
| 34–43 | 重新登入之後、沒有其他裝置、只接收、被移除、重新開始、錯誤的配對碼、加入、小視窗 |
| 46、50 | 更新與移除失敗的情況，已修正 |
| 47、48 | 更新之後、移除裝置之後 |
| 51–57 | 修正之後的版本：更新、固定淺色的主畫面與設定、連同資料移除、重新安裝後的第一頁，以及之後才出現的防火牆詢問 |
| 58 | 防火牆的詢問按下「顯示較多」之後 |
| 59–62 | 版本太舊的背景服務來自另一份 rclinc：說明與按鈕、確認頁、替換完成 |

00 到 50 是修正之前的版本（`7a2b243` 與 `040005a`），從 43 開始系統設為深色模式，當時視窗也跟著變深。51 到 57 是 `fec444f` 的版本，系統仍是深色模式，視窗是淺色。

虛擬機中的測試找到四個自動化測試沒有發現的問題，都已修正，並以 `fec444f` 的安裝檔在同一台虛擬機中複驗：

1. 防火牆在使用者還沒讀完說明時就詢問。現在離開第一頁之後才啟動背景服務。
2. 選擇「先解除安裝再更新」時，登入時不再自動啟動。
3. 視窗開著時無法更新或移除，訊息是「權限不足，無法關閉 rclinc」。只在 ARM 版的 Windows 上發生。
4. 解除安裝程式的「刪除應用程式數據」沒有刪除金鑰與設定。

系統詢問的原文（Windows）：

- SmartScreen：「Windows 已保護您的電腦」「Microsoft Defender SmartScreen 已防止某個無法辨識的應用程式啟動。執行此應用程式可能會讓您的電腦暴露在風險中。」按鈕是「其他資訊」與「不要執行」。
- 防火牆：「是否要允許公開和私人網路存取此應用程式?」「Windows 防火牆已封鎖所有公用和私人網路上 rclinc 的部分功能。」發行者是「未知」，按鈕是「允許」與「取消」。按下「顯示較多」後是「允許存取這些網路類型」與「公用網路」「私人網路」兩個核取方塊，**預設只勾選目前這個網路的類型**（截圖 58，網路是公用網路）。英文版的字樣沒有實際看過。

## 4. 介面文字

以下是全部的文字，供校對。`{name}`、`{count}` 這類括號會換成實際的內容。中文在 `crates/rclinc-ui-model/src/text/zh_hant.rs`，英文在同一個目錄的 `en.rs`；改完執行 `cargo test -p rclinc-ui-model`，它會檢查兩種語言的括號是否一致。

系統語言是繁體中文（`zh-TW`、`zh-HK`、`zh-MO` 或 `zh-Hant`）時使用中文，其他都是英文。

#### 共用的按鈕與單位

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `Back` | 上一步 | Back |
| `Cancel` | 取消 | Cancel |
| `Next` | 下一步 | Next |
| `TryAgain` | 再試一次 | Try again |
| `Dismiss` | 知道了 | OK |
| `Details` | 技術細節 | Technical details |
| `Working` | 請稍候… | One moment… |
| `ThisComputer` | 這台電腦 | This computer |
| `Seconds` | {count} 秒 | {count} s |
| `MinuteOne` | 1 分鐘 | 1 minute |
| `Minutes` | {count} 分鐘 | {count} minutes |
| `Hours` | {hours} 小時 {minutes} 分鐘 | {hours} h {minutes} min |

#### 分頁

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `TabRecent` | 最近複製 | Recent |
| `TabDevices` | 裝置 | Devices |
| `TabCheck` | 檢查 | Check |
| `TabSettings` | 設定 | Settings |

#### 首次設定

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `WelcomeTitle` | 歡迎使用 rclinc | Welcome to rclinc |
| `WelcomeWhat` | 在一台電腦複製文字，就能在另一台貼上。rclinc 讓你自己的電腦共用複製的文字。 | Copy a text on one computer and paste it on another. rclinc shares the text you copy between your own computers. |
| `WelcomePrivacy` | 複製的內容只會送到你自己的裝置，傳送時全程加密，也不需要註冊帳號。預設會使用公用伺服器，協助不同網路的裝置找到彼此。這些伺服器看得到裝置 ID 與 IP 位址，但看不到內容。 | What you copy only goes to your own devices, and it is encrypted on the way. No account is needed. By default, public servers help devices in different networks find each other. They can see the ID and IP address of your devices, but not what you copy. |
| `WelcomeQuestions` | 系統可能會詢問 | Your system may ask something |
| `QuestionsMac` | macOS 可能會詢問是否允許 rclinc 尋找區域網路上的裝置，以及是否接受傳入的網路連線。兩者都請選「允許」，否則你的裝置可能找不到彼此。 | macOS may ask whether rclinc may find devices on your local network, and whether it may accept incoming network connections. Choose "Allow" both times. Otherwise your devices may not find each other. |
| `QuestionsWindows` | Windows 可能會詢問「是否要允許公開和私人網路存取此應用程式?」。請按「顯示較多」，只勾選「私人網路」，再按「允許」，否則你的裝置可能找不到彼此。如果 Windows 把你家裡或辦公室的網路當成公用網路，請在 Windows 的網路設定中改成私人網路。 | Windows may ask: "Do you want to allow public and private networks to access this app?" Choose "Show more", select only "Private networks", then choose "Allow". Otherwise your devices may not find each other. If Windows treats your network at home or at work as public, change it to private in the network settings of Windows. |
| `QuestionsLinux` | 如果這台電腦有開啟防火牆，可能要先允許 rclinc 通過，你的裝置才找得到彼此。 | If this computer uses a firewall, it may have to let rclinc through before your devices find each other. |
| `WelcomeBegin` | 開始設定 | Set up rclinc |
| `NameTitle` | 為這台電腦取名 | Name this computer |
| `NameLabel` | 這台電腦的名稱 | Name of this computer |
| `NameHint` | 你的其他裝置會顯示這個名稱，之後無法更改。 | Your other devices show this name. It cannot be changed later. |
| `KindTitle` | 這是你的第一台裝置嗎？ | Is this your first device? |
| `KindHint` | 如果已經在另一台電腦設定過 rclinc，請把這台連接過去。 | If you have set up rclinc on another computer already, connect this one to it. |
| `KindFirst` | 是，這是第一台 | Yes, this is the first one |
| `KindJoin` | 不是，連接我的其他裝置 | No, connect to my other devices |
| `JoinTitle` | 連接你的裝置 | Connect to your devices |
| `JoinHow` | 在已經設定好 rclinc 的電腦上，開啟「裝置」並選「加入新裝置」，再把那裡顯示的六位數字輸入到這裡。 | On a computer where rclinc is set up already, open "Devices" and choose "Add a device". Then enter the six digits shown there. |
| `CodeLabel` | 配對碼 | Pairing code |
| `JoinOther` | 另一台電腦在不同的網路 | The other computer is in another network |
| `JoinOtherHow` | 另一台電腦的配對碼下方有一串很長的 ID，請輸入到這裡。最簡單的方法是用訊息傳給自己再貼上。 | The other computer shows a long ID below the pairing code. Enter it here. The easiest way is to send it to yourself in a message. |
| `IdLabel` | 另一台電腦的 ID | ID of the other computer |
| `JoinStart` | 連接 | Connect |
| `JoinRunning` | 正在連接你的裝置，最多需要一分鐘。 | Connecting to your devices. This can take up to a minute. |
| `LoginTitle` | 自動啟動 | Start by itself |
| `LoginWhat` | 每次登入這台電腦時，rclinc 可以自動啟動。這樣不需要記得開啟它，你的裝置也會保持連線。 | rclinc can start whenever you log in to this computer. Then your devices stay connected without you having to think of it. |
| `LoginSwitch` | 登入時自動啟動 | Start when I log in |
| `DoneTitle` | 設定完成 | Everything is set up |
| `DoneMac` | rclinc 的圖示在螢幕上方的選單列。你可以從那裡開啟這個視窗、暫停或結束。 | The icon of rclinc is in the menu bar at the top of the screen. There you can open this window, pause, or quit. |
| `DoneWindows` | rclinc 的圖示在工作列的右側，可能收在箭頭裡面。你可以從那裡開啟這個視窗、暫停或結束。 | The icon of rclinc is at the right end of the taskbar, perhaps behind the arrow. There you can open this window, pause, or quit. |
| `DoneLinux` | 如果你的桌面會顯示執行中程式的圖示，可以在那裡找到 rclinc。沒有的話，需要這個視窗時，從應用程式清單再次開啟 rclinc 即可。 | If your desktop shows icons of running apps, you find that of rclinc there. If not, open rclinc from the list of apps again whenever you need this window. |
| `DoneStart` | 開始使用 | Start using rclinc |

#### 加入新裝置

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `AddTitle` | 加入新裝置 | Add a device |
| `AddHow` | 在新的電腦開啟 rclinc，選「不是，連接我的其他裝置」，然後輸入這組配對碼： | Open rclinc on the new computer, choose "No, connect to my other devices", and enter this code: |
| `AddExpires` | 配對碼還有 {time} 有效，只能使用一次。 | The code is valid for another {time}. It works only once. |
| `AddOther` | 新的電腦在不同的網路 | The new computer is in another network |
| `AddOtherHow` | 在新的電腦上，請另外開啟「另一台電腦在不同的網路」，並輸入這個 ID： | On the new computer, also turn on "The other computer is in another network", and enter this ID there: |
| `AddDone` | {name} 已經是你的裝置了。 | {name} is one of your devices now. |
| `AddAnother` | 再加入一台 | Add another device |
| `AddNewCode` | 取得新的配對碼 | Get a new code |
| `AddLater` | 以後再說 | Do this later |
| `AddFinish` | 完成 | Done |

#### 連線狀態與暫停

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `StateStarting` | rclinc 正在啟動 | rclinc is starting |
| `StateReconnecting` | 正在重新連線到背景服務 | Connecting to the background service again |
| `StateSetUp` | 尚未設定 rclinc | rclinc is not set up yet |
| `StateJoining` | 正在連接你的裝置 | Connecting to your devices |
| `StateJoiningHint` | 顯示配對碼的那台電腦需要保持開機。 | The computer that showed the code has to stay turned on for this. |
| `StateOne` | 已連線到 1 台裝置 | Connected to 1 device |
| `StateMany` | 已連線到 {count} 台裝置 | Connected to {count} devices |
| `StateNobody` | 沒有其他裝置在線上 | No other device is online |
| `StateNobodyHint` | 其他裝置開機之後，會自動連線。 | Your devices connect by themselves as soon as another one is turned on. |
| `StateAlone` | 目前只有這一台裝置 | This is your only device so far |
| `StateAloneHint` | 加入另一台電腦，就能共用複製的內容。 | Add another computer to share what you copy. |
| `StatePaused` | 已暫停，直到你恢復 | Paused until you resume |
| `StatePausedFor` | 已暫停，還有 {time} | Paused, {time} left |
| `StatePausedHint` | 暫停時不會分享你複製的內容，也不會收到其他裝置的內容。 | What you copy is not shared, and nothing arrives. |
| `StateOnlySends` | 這台電腦只傳送、不接收，可以在設定中更改。 | This computer only sends. You can change that in the settings. |
| `StateOnlyReceives` | 這台電腦只接收、不傳送，可以在設定中更改。 | This computer only receives. You can change that in the settings. |
| `PauseLabel` | 暫停 | Pause |
| `PauseFive` | 5 分鐘 | 5 minutes |
| `PauseHour` | 1 小時 | 1 hour |
| `PauseOpen` | 直到我恢復 | Until I resume |
| `Resume` | 恢復 | Resume |

#### 最近複製

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `RecentTitle` | 最近複製的內容 | Recent copies |
| `RecentHint` | 點選一項，就能再次複製。 | Choose one to copy it again. |
| `RecentEmpty` | 之後複製的文字會出現在這裡。 | What you copy from now on appears here. |
| `RecentNoMatch` | 沒有符合搜尋的內容。 | Nothing here matches your search. |
| `RecentSearch` | 搜尋 | Search |
| `EntryDetail` | {device}，{size} | {device}, {size} |
| `EntryAgain` | 再次複製：{text} | Copy again: {text} |
| `EntryHidden` | 隱藏的文字 | Hidden text |
| `EntryShow` | 顯示 | Show |
| `SizeOne` | 1 位元組 | 1 byte |
| `SizeBytes` | {count} 位元組 | {count} bytes |
| `SizeKilobytes` | {count} KB | {count} KB |
| `EntryCopied` | 已複製，現在可以貼上。 | Copied. You can paste it now. |
| `NotSharedOne` | 有 1 次複製沒有分享，因為內容被標記為機密，或是太大。 | 1 copy was not shared, because it was marked as confidential or is too large. |
| `NotSharedMany` | 有 {count} 次複製沒有分享，因為內容被標記為機密，或是太大。 | {count} copies were not shared, because they were marked as confidential or are too large. |

#### 裝置

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `DevicesTitle` | 你的裝置 | Your devices |
| `DeviceNear` | 直接連線，在同一個網路 | Connected directly, in the same network |
| `DeviceFar` | 直接連線，透過網際網路 | Connected directly, over the internet |
| `DeviceDirect` | 直接連線 | Connected directly |
| `DeviceRelay` | 透過中繼伺服器連線 | Connected through a relay server |
| `DeviceOnline` | 已連線 | Connected |
| `DeviceOffline` | 未連線 | Not connected |
| `DeviceMore` | 關於 {name} | More about {name} |
| `DeviceId` | 裝置 ID：{id} | ID: {id} |
| `DeviceFirst` | 這是第一台裝置。 | This was the first device. |
| `DeviceAddedBy` | 由 {device} 加入 | Added by {device} |
| `DeviceAddedByRemoved` | 由 {device} 加入，而那台裝置後來被移除了 | Added by {device}, which has been removed since |
| `DeviceRemove` | 移除 | Remove |
| `DeviceRemoveName` | 移除 {name} | Remove {name} |
| `RemoveTitle` | 要移除這台裝置嗎？ | Remove this device? |
| `RemoveWhat` | 所有裝置複製的內容都不會再送到 {device}。要再次使用它，必須在那台裝置上重新開始。 | {device} will no longer get what you copy, on any of your devices. To use it again, it has to start over. |
| `RemoveFinal` | 移除之後無法復原。 | This cannot be undone. |
| `RemoveDone` | 已移除 {name}。 | {name} has been removed. |

#### 安全事件

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `EventsTitle` | 最近的安全事件 | Recent security events |
| `EventsEmpty` | rclinc 啟動之後沒有任何事件。 | Nothing has happened since rclinc started. |
| `EventAdded` | {by} 加入了 {device}。 | {device} was added by {by}. |
| `EventAddedByRemoved` | {by} 加入了 {device}，但 {by} 已經被移除。如果不認得這台裝置，請移除它。 | {device} was added by {by}, which has been removed. If you do not know this device, remove it. |
| `EventRemoved` | {by} 移除了 {device}。 | {device} was removed by {by}. |
| `EventThisAdded` | 這台電腦已經是你的裝置。 | This computer is now one of your devices. |
| `EventThisRemoved` | 這台電腦被另一台裝置移除了。 | This computer was removed by another device. |
| `EventStranger` | {device} 不是你的裝置。它嘗試連線，已經拒絕。 | {device} is not one of your devices. It tried to connect and was refused. |
| `EventPairingFailed` | 加入 {device} 失敗，配對碼已經失效。 | Adding {device} failed. The pairing code is no longer valid. |
| `EventWrongCode` | {device} 輸入了錯誤的配對碼，配對碼已經失效。 | {device} entered a wrong pairing code. The code is no longer valid. |
| `EventJoinFailed` | 無法經由 {device} 連接你的裝置。 | Connecting to your devices through {device} failed. |
| `EventWrongDevice` | 為 {device} 設定的位址，回應的是另一台裝置。 | Another device answers at the address that was set for {device}. |
| `EventMisbehaved` | {device} 送來無法理解的資料，已經忽略。 | {device} sent something that makes no sense. It was ignored. |
| `EventExhausted` | 這台電腦無法再分享任何內容，請在這台電腦上重新開始。 | This computer cannot share anything any more. Start over on this computer. |
| `AgoNow` | 剛剛 | just now |
| `AgoMinutes` | {count} 分鐘前 | {count} min ago |
| `AgoHours` | {count} 小時前 | {count} h ago |
| `AgoDays` | {count} 天前 | {count} d ago |

#### 通知

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `NoticeAdded` | 有新裝置加入 | New device |
| `NoticeAddedByRemoved` | 警告：被移除的裝置加入了另一台裝置 | Warning: a removed device added another one |
| `NoticeRemoved` | 有裝置被移除 | A device was removed |
| `NoticeThisRemoved` | 這台電腦被移除了 | This computer was removed |
| `NoticeThisRemovedBody` | 另一台裝置移除了這台電腦，之後不會再分享任何內容。 | Another device removed it. Nothing is shared any more. |
| `NoticePairingFailed` | 無法加入裝置 | A device could not be added |
| `NoticeMore` | 還有其他事件 | More has happened |
| `NoticeMoreOne` | 另外有 1 個事件，可以在 rclinc 的「檢查」中查看。 | 1 more event. You find it in rclinc under "Check". |
| `NoticeMoreMany` | 另外有 {count} 個事件，可以在 rclinc 的「檢查」中查看。 | {count} more events. You find them in rclinc under "Check". |
| `NoticeClosed` | rclinc 仍在執行 | rclinc is still running |
| `NoticeClosedBody` | 只是關閉了視窗。要再次開啟，請使用 rclinc 的圖示，或再次啟動 rclinc。 | Only the window is closed. To open it again, use the icon of rclinc or start rclinc again. |

#### 檢查

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `CheckTitle` | 一切正常嗎？ | Is everything all right? |
| `CheckWhat` | 有東西不正常時，rclinc 會找出原因。檢查不會更改任何東西。 | rclinc looks for the reason if something does not work. This changes nothing. |
| `CheckRun` | 開始檢查 | Check now |
| `CheckRunning` | 檢查中… | Checking… |
| `CheckFine` | 一切正常 | Everything is all right |
| `CheckOne` | 有 1 項需要注意 | 1 thing needs your attention |
| `CheckMany` | 有 {count} 項需要注意 | {count} things need your attention |
| `CheckReport` | 不含名稱與位址的報告，可以提供給他人協助判斷 | Report without names and addresses, to ask others for help |
| `CheckOwnCopy` | 目前使用的是這個應用程式內附的背景服務。 | The background service of this app is in use. |
| `CheckOtherCopy` | 目前使用的是這台電腦上另外安裝的 rclinc。這個應用程式會與它一起運作，不會重複安裝。 | Another copy of rclinc on this computer is in use. This app works with it and does not install a second one. |
| `CheckVersionGood` | 這個應用程式與背景服務的版本相符。 | This app and the background service fit together. |
| `CheckVersionBad` | 這個應用程式與背景服務的版本不同。請重新啟動背景服務。 | This app and the background service are different versions. Restart the background service. |
| `CheckVersionCopy` | 這個應用程式與另外安裝的 rclinc 版本不同。請更新那一份，或改用這個應用程式內附的版本。 | This app and the copy of rclinc that was installed separately are different versions. Update that copy, or use the version in this app instead. |
| `CheckVersionManual` | 這個應用程式與執行中的 rclinc 版本不同，而且它是以其他方式啟動的。請先結束它，再從這裡啟動背景服務。 | This app and the running rclinc are different versions, and that one was started in another way. End it, then start the background service here. |
| `CheckServiceGood` | 背景服務正在執行。 | The background service is running. |
| `CheckServiceManual` | 背景服務正在執行，但不會自動啟動，可以在設定中更改。 | The background service is running, but does not start by itself. You can change that in the settings. |
| `CheckServiceBad` | 背景服務沒有執行。請在「最近複製」頁面啟動它。 | The background service is not running. Start it on the page "Recent". |
| `CheckKeyGood` | 這台電腦的金鑰受到保護。 | The secret key of this computer is protected. |
| `CheckKeyBad` | 這台電腦的金鑰有問題。如果不是剛還原備份造成的，請在這台電腦上重新開始。 | Something is wrong with the secret key of this computer. If that is not from a backup you just restored, start over on this computer. |
| `CheckControlGood` | 只有你能控制這台電腦上的 rclinc。 | Only you can control rclinc on this computer. |
| `CheckControlBad` | 其他人可能可以控制這台電腦上的 rclinc。請重新啟動電腦。 | Others may be able to control rclinc on this computer. Restart the computer. |
| `CheckSettingsGood` | 設定沒有問題。 | The settings are fine. |
| `CheckSettingsBad` | 設定有錯誤，或是還沒有生效。請重新啟動電腦；如果沒有改善，請看技術細節。 | The settings have a mistake or are not in use yet. Restart the computer. If that does not help, look at the details. |
| `CheckClipboardGood` | rclinc 可以讀取與寫入你複製的內容。 | rclinc can read and write what you copy. |
| `CheckClipboardBad` | rclinc 無法正常使用剪貼簿，技術細節會說明缺少什麼。 | rclinc cannot use the clipboard properly. The details tell what is missing. |
| `CheckExtensionGood` | GNOME 擴充套件運作正常。 | The extension for GNOME works. |
| `CheckExtensionBad` | GNOME 擴充套件沒有安裝、沒有啟用，或版本不同。請安裝這個應用程式附帶的版本，再登出並重新登入。 | The extension for GNOME is missing, turned off, or another version. Install the one that belongs to this app, then log out and in again. |
| `CheckSyncGood` | 會傳送與接收複製的內容。 | Copies are sent and received. |
| `CheckSyncBad` | 目前沒有雙向分享，因為已經暫停，或是設定為單向。 | Copies are not shared in both directions right now, because of a pause or the settings. |
| `CheckNetworkGood` | 這台電腦已經連上網路。 | This computer is connected to a network. |
| `CheckNetworkBad` | 這台電腦沒有網路，或是連不上中繼伺服器。同一個網路的裝置可能仍然找得到彼此。 | This computer has no network, or the relay server cannot be reached. Devices in the same network may still find each other. |
| `CheckLookupGood` | 你的裝置可以從其他網路找到這台電腦。 | Your devices can find this computer from other networks. |
| `CheckLookupOff` | 從其他網路尋找這台電腦的功能已經關閉。 | Finding this computer from other networks is turned off. |
| `CheckLookupUnknown` | 還不知道其他網路的裝置能不能找到這台電腦，請稍後再檢查一次。 | It is not known yet whether devices in other networks can find this computer. Check again in a moment. |
| `CheckLookupBad` | 其他網路的裝置可能找不到這台電腦。如果你的裝置都在同一個網路，可以在設定中開啟「只在區域網路使用」。 | Devices in other networks may not find this computer. If all your devices are in one network, turn on "Only use the local network" in the settings. |
| `CheckDeviceGood` | 有一台你的裝置已經連線。 | One of your devices is connected. |
| `CheckDeviceBad` | 有一台你的裝置沒有連線。請確認它已經開機，而且正在執行 rclinc。 | One of your devices is not connected. Look whether it is turned on and rclinc is running there. |
| `CheckFirewallGood` | 防火牆沒有造成阻礙。 | The firewall is not in the way. |
| `CheckFirewallBad` | 防火牆可能造成阻礙。如果你的裝置找不到彼此，請在防火牆的設定中允許 rclinc。 | A firewall may be in the way. If your devices do not find each other, allow rclinc in the settings of the firewall. |
| `CheckClockGood` | 這台電腦可以繼續分享。 | This computer can go on sharing. |
| `CheckClockBad` | 這台電腦即將無法分享，請在這台電腦上重新開始。 | This computer cannot share much longer. Start over on this computer. |
| `CheckOtherGood` | 另一項檢查沒有發現問題。 | Another check found nothing. |
| `CheckOtherBad` | 另一項檢查發現了問題，請看技術細節。 | Another check found something. Look at the details. |

#### 設定

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `SettingsLanguage` | 語言 | Language |
| `LanguageSystem` | 與系統相同 | Same as the system |
| `LanguageEnglish` | English | English |
| `LanguageChinese` | 繁體中文 | 繁體中文 |
| `SettingsLoginHint` | 關閉之後，只有在這個應用程式開啟時，你的裝置才會連線。 | Otherwise your devices are only connected while this app is open. |
| `SettingsLoginOther` | 另外安裝的那一份背景服務，無論如何都會自動啟動。 | The background service of the copy that was installed separately starts by itself in any case. |
| `SettingsLoginPlace` | 這個應用程式目前從磁碟映像檔或 AppImage 執行，下次登入時可能已經不在，所以無法改用它內附的版本。 | This app runs from a disk image or an AppImage, which may be gone after the next login. That is why the version in this app cannot be used instead. |
| `SettingsNotify` | 通知 | Notifications |
| `SettingsNotifyHint` | 有裝置加入或移除時通知你。 | Tells you when a device is added or removed. |
| `SettingsHide` | 隱藏複製的文字 | Hide copied texts |
| `SettingsHideHint` | 「最近複製的內容」只會顯示來源與長度，需要時再顯示文字。 | "Recent copies" then only shows where a text comes from and how long it is, until you ask for it. |
| `SettingsDirection` | 這台電腦的分享方式 | What this computer shares |
| `DirectionBoth` | 傳送與接收 | Send and receive |
| `DirectionSend` | 只傳送 | Only send |
| `DirectionReceive` | 只接收 | Only receive |
| `SettingsLocal` | 只在區域網路使用 | Only use the local network |
| `SettingsLocalHint` | 關閉協助不同網路的裝置找到彼此的公用伺服器。開啟之後，不同網路的裝置之間無法同步。 | Turns off the public servers that help devices in different networks find each other. While this is on, devices in different networks cannot share anything. |
| `SettingsRestart` | 更改最後三項設定時，背景服務會短暫重新啟動。 | Changes of the last three settings restart the background service for a moment. |

#### 在這台電腦上重新開始

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `StartOver` | 在這台電腦上重新開始 | Start over on this computer |
| `StartOverHint` | 適用於已經被移除，或要改為連接其他裝置的電腦。 | For a computer that has been removed, or that should belong to other devices. |
| `StartOverTitle` | 要在這台電腦上重新開始嗎？ | Start over on this computer? |
| `StartOverWhat` | 這台電腦會得到新的 ID，必須重新連接你的裝置，它最近複製的內容也會清除。你的其他裝置與設定都不受影響。 | This computer gets a new ID and has to be connected to your devices again. Its recent copies are cleared. Your other devices and the settings stay as they are. |
| `StartOverOld` | 其他裝置仍然會列出這台電腦（{device}），請在那裡移除它。 | Your other devices will still list this computer as {device}. Remove it there. |
| `StartOverFinal` | 重新開始之後無法復原。 | This cannot be undone. |
| `SettingsVersion` | 版本 {version} | Version {version} |

#### 圖示的選單與結束

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `TrayOpen` | 開啟 rclinc | Open rclinc |
| `TrayPauseFive` | 暫停 5 分鐘 | Pause for 5 minutes |
| `TrayPauseHour` | 暫停 1 小時 | Pause for 1 hour |
| `TrayPauseOpen` | 暫停直到恢復 | Pause until I resume |
| `TrayQuit` | 結束 | Quit |
| `QuitTitle` | 要結束 rclinc 嗎？ | Quit rclinc? |
| `QuitOwn` | 背景服務會一起結束。再次開啟 rclinc 之前，不會分享任何內容。 | The background service ends as well. Nothing is shared until you open rclinc again. |
| `QuitService` | 只會結束這個應用程式。背景服務會繼續執行，你的裝置也會保持連線。 | Only this app ends. The background service keeps running, and your devices stay connected. |
| `QuitConfirm` | 結束 | Quit |

#### 錯誤訊息旁的按鈕

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `FixStart` | 啟動背景服務 | Start the background service |
| `FixCheck` | 找出原因 | Find out why |
| `FixCode` | 輸入其他配對碼 | Enter another code |
| `FixOther` | 輸入 ID | Enter the ID |
| `FixSettings` | 開啟設定 | Open the settings |
| `FixRestart` | 重新啟動背景服務 | Restart the background service |
| `FixReplace` | 改用這個應用程式內附的版本 | Use the version in this app |

#### 改用這個應用程式內附的版本

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `ReplaceTitle` | 要改用這個應用程式內附的版本嗎？ | Use the version in this app? |
| `ReplaceWhat` | 背景服務會停止一下，接著改由這個應用程式內附的版本執行，之後每次登入也會啟動這一份。 | The background service stops for a moment. Then the version in this app takes over, now and at every login. |
| `ReplaceKeeps` | 這台電腦的 ID、設定與你的裝置都會保留，不需要重新連接。只有最近複製的內容會清除。 | The ID of this computer, the settings and your devices stay as they are, and nothing has to be connected again. Only the recent copies are cleared. |
| `ReplaceOther` | 另外安裝的那一份不會被刪除，但登入時不再啟動。如果不需要它，可以自行移除。 | The copy that was installed separately is not deleted, but does not start at login any more. If you do not need it, you can remove it yourself. |
| `ReplaceWhere` | 另外安裝的那一份：{program} | The other copy: {program} |
| `ReplaceDone` | 已經改用這個應用程式內附的版本。 | The version in this app is in use now. |

#### 錯誤訊息

依序是發生什麼、可能的原因、下一步。

| 名稱 | 繁體中文 | English |
| --- | --- | --- |
| `ServiceStopped` | 背景服務沒有執行<br>它已經結束，或從來沒有啟動。沒有它就無法分享任何內容。<br>請重新啟動它。 | The background service is not running<br>It has ended or was never started. Nothing is shared without it.<br>Start it again. |
| `ServiceFailed` | 背景服務無法啟動<br>原因可能列在技術細節中。<br>請再試一次。如果沒有改善，請重新啟動電腦。 | The background service does not start<br>The technical details may tell the reason.<br>Try again. If that does not help, restart the computer. |
| `ServiceOlder` | 背景服務的版本太舊<br>這個應用程式已經更新，但背景服務仍在執行更新之前的版本。<br>請重新啟動背景服務。 | The background service is too old for this app<br>This app was updated, but the background service still runs the version from before.<br>Restart the background service. |
| `ServiceOlderCopy` | 背景服務的版本太舊<br>登入時啟動的是另外安裝的 rclinc，它比這個應用程式舊。重新啟動之後，執行的仍然是那一份。<br>請改用這個應用程式內附的版本，或更新另外安裝的那一份。 | The background service is too old for this app<br>Another copy of rclinc, which was installed separately, starts at login and is older than this app. Restarting brings the same one back.<br>Use the version in this app instead, or update the other copy. |
| `ServiceOlderPlace` | 背景服務的版本太舊<br>登入時啟動的是另外安裝的 rclinc，它比這個應用程式舊。這個應用程式目前從磁碟映像檔或 AppImage 執行，下次登入時可能已經不在，所以無法取代那一份。<br>在 Mac 上，請把這個應用程式移到「應用程式」檔案夾再開啟。在 Linux 上，請改用安裝套件，不要使用 AppImage。也可以更新另外安裝的那一份。 | The background service is too old for this app<br>Another copy of rclinc, which was installed separately, starts at login and is older than this app. This app cannot take its place, because it runs from a disk image or an AppImage, which may be gone after the next login.<br>On a Mac, move this app to the "Applications" folder and open it from there. On Linux, install the package instead of using the AppImage. Or update the other copy. |
| `ServiceOlderManual` | 背景服務的版本太舊<br>執行中的是較舊的 rclinc，它是以其他方式啟動的，不是由這個應用程式，也不是在登入時啟動。<br>請在啟動它的地方結束它。之後這個應用程式會啟動內附的版本。 | The background service is too old for this app<br>An older rclinc is running that was started in another way, not by this app and not at login.<br>End it where it was started. After that, this app starts its own version. |
| `ReplaceFailed` | 無法改用內附的版本<br>舊的背景服務沒有結束，或是系統沒有接受這項變更。<br>請再試一次。技術細節會說明系統的回應。 | The version in this app could not take over<br>The old background service did not end, or the system did not accept the change.<br>Try again. The technical details tell what the system said. |
| `ServiceNewer` | 這個應用程式的版本太舊<br>這台電腦上另一份 rclinc 的版本比較新。<br>請更新這個應用程式。 | This app is too old for the background service<br>Another copy of rclinc on this computer is newer.<br>Update this app. |
| `ServiceForeign` | 無法從這裡重新啟動背景服務<br>它是以手動方式啟動的，不是由這個應用程式啟動。<br>請在啟動它的地方結束它，再從這裡啟動。 | The background service cannot be restarted from here<br>It was started by hand, not by this app.<br>End it where it was started. Then start it here. |
| `WrongPlace` | 無法從這個位置設定自動啟動<br>應用程式目前的位置在下次登入時可能不存在，例如磁碟映像檔。<br>在 Mac 上，請把它移到「應用程式」檔案夾再開啟。在 Linux 上，請改用安裝套件，不要使用 AppImage。 | rclinc cannot start by itself from here<br>This app runs from a place that may be gone after the next login, such as a disk image.<br>On a Mac, move it to the "Applications" folder and open it from there. On Linux, install the package instead of using the AppImage. |
| `LoginFailed` | 無法更改自動啟動<br>系統沒有接受這項變更。<br>請再試一次。技術細節會說明系統的回應。 | Starting by itself could not be changed<br>The system did not accept the change.<br>Try again. The technical details tell what the system said. |
| `Removed` | 這台電腦已被移除<br>你的另一台裝置移除了它，所以不會再分享任何內容。<br>如果要再次使用，請在這台電腦上重新開始。 | This computer has been removed<br>Another of your devices removed it, so nothing is shared any more.<br>If you want to use it again, start over on this computer. |
| `Clipboard` | rclinc 無法正常使用剪貼簿<br>系統或桌面不允許，或是缺少必要的元件。<br>請找出缺少什麼。 | rclinc cannot use the clipboard properly<br>The system or the desktop does not let it, or something is missing.<br>Find out what is missing. |
| `Exhausted` | 這台電腦無法再分享任何內容<br>內部的計數器已經用盡，正常使用不會發生這種情況。<br>請在這台電腦上重新開始。 | This computer cannot share anything any more<br>An internal counter has reached its end, which does not happen by itself.<br>Start over on this computer. |
| `NobodyFound` | 找不到其他裝置<br>這個網路中沒有其他使用 rclinc 的裝置，或是被防火牆擋住。<br>請確認另一台電腦已經開啟 rclinc。如果它在不同的網路，請輸入它的 ID。 | No other device was found<br>There is no other device with rclinc in this network, or a firewall hides it.<br>Look whether rclinc is open on the other computer. If it is in another network, enter its ID. |
| `NobodyReachable` | 找到了另一台裝置，但無法連線<br>其中一台電腦的防火牆可能擋住了連線。<br>請在兩台電腦的防火牆設定中允許 rclinc，再試一次。 | The other device was found, but does not answer<br>A firewall on one of the two computers may be in the way.<br>Allow rclinc in the settings of the firewall on both computers, then try again. |
| `NobodyOpen` | 另一台裝置目前不接受配對碼<br>配對碼只能使用一次，而且只有五分鐘有效。<br>請在那台裝置再選一次「加入新裝置」，並輸入新的配對碼。 | The other device does not expect a code<br>A code works only once and only for five minutes.<br>Choose "Add a device" there again and enter the new code. |
| `SearchOff` | 無法尋找另一台裝置<br>設定檔中關閉了在區域網路尋找裝置的功能。<br>請輸入另一台電腦的 ID。 | rclinc cannot look for the other device<br>Searching in the local network is turned off in the settings file.<br>Enter the ID of the other computer. |
| `Unreachable` | 這個 ID 的電腦沒有回應<br>它可能沒有開機、沒有連上網路，或是 ID 不正確。<br>請核對 ID，並確認另一台電腦已經連上網際網路，再試一次。 | The computer with this ID does not answer<br>It may be turned off or offline, or the ID is not right.<br>Compare the ID and look whether the other computer is connected to the internet. Then try again. |
| `WrongDevice` | 回應的是另一台裝置<br>這個位址通往 ID 不同的裝置。<br>請核對 ID，等一分鐘後再試一次。 | Another device answered<br>The address leads to a device with another ID.<br>Compare the ID, wait a minute, and try again. |
| `WrongCode` | 配對碼不正確<br>輸入的數字與另一台電腦上的不同。為了安全，那組配對碼已經失效。<br>請在另一台電腦取得新的配對碼，再輸入到這裡。 | The pairing code was wrong<br>The digits do not match those on the other computer. For your safety, the code is no longer valid.<br>Get a new code on the other computer and enter it here. |
| `Interrupted` | 連線中斷了<br>完成之前，與另一台電腦的連線就中斷了。<br>請在另一台電腦取得新的配對碼，再試一次。 | The connection broke off<br>The other computer was disconnected before both were done.<br>Get a new code on the other computer and try again. |
| `Refused` | 其他裝置不接受這台電腦<br>它之前已經從那些裝置中移除。<br>請在這台電腦上重新開始，再重新連接。 | The other devices do not accept this computer<br>It was removed from them before.<br>Start over on this computer, then connect it again. |
| `JoinImpossible` | 目前無法連接這台電腦<br>它可能已經屬於其他裝置，或是上一次的嘗試還沒有結束。<br>請等一分鐘後再試一次。 | This computer cannot be connected now<br>It may belong to other devices already, or another attempt is still running.<br>Wait a minute and try again. |
| `NameInvalid` | 無法使用這個名稱<br>名稱不能空白，也不能超過大約 20 個中文字。<br>請輸入其他名稱。 | This name cannot be used<br>A name must not be empty or longer than about 20 to 60 characters.<br>Enter another name. |
| `CodeInvalid` | 這不是配對碼<br>配對碼一定是六位數字。<br>請再看一次另一台電腦，輸入全部六位數字。 | This is no pairing code<br>A pairing code has exactly six digits.<br>Look at the other computer again and enter all six digits. |
| `IdInvalid` | 這不是 ID<br>ID 有 64 個字元，只包含數字與字母 a 到 f。<br>請從另一台電腦複製完整的 ID。 | This is no ID<br>An ID has 64 characters, only digits and the letters a to f.<br>Copy the whole ID from the other computer. |
| `CodeExpired` | 配對碼已經過期<br>五分鐘內沒有人輸入這組配對碼。<br>請取得新的配對碼，並在新的電腦上輸入。 | The code is no longer valid<br>Nobody entered it within five minutes.<br>Get a new code and enter it on the new computer. |
| `AddFailed` | 沒有加入裝置<br>配對碼不正確，或是連線中斷。為了安全，配對碼已經失效。<br>請取得新的配對碼，並在新的電腦上輸入。 | The device was not added<br>The code was wrong, or the connection broke off. For your safety, the code is no longer valid.<br>Get a new code and enter it on the new computer. |
| `EntryGone` | 無法再次複製這段文字<br>它已經不在最近複製的內容中。<br>請選擇其他項目。 | This text cannot be copied again<br>It is no longer among the recent copies.<br>Choose another one. |
| `RequestFailed` | 沒有成功<br>背景服務拒絕了這項操作，原因列在技術細節中。<br>請再試一次。 | This did not work<br>The background service refused it. The technical details tell the reason.<br>Try again. |
| `CheckFailed` | 無法完成檢查<br>負責檢查的程式沒有正確回應。<br>請再試一次。如果沒有改善，請重新安裝 rclinc。 | The check could not be completed<br>The program that does it did not answer properly.<br>Try again. If that does not help, install rclinc again. |
| `SettingsUnreadable` | 無法讀取設定<br>設定檔中有錯誤，技術細節會說明位置。<br>請修正檔案，或刪除它以恢復預設的設定。 | The settings cannot be read<br>The settings file has a mistake. The technical details tell where.<br>Correct the file, or delete it to use the normal settings. |
| `SettingsNotSaved` | 無法儲存設定<br>系統不允許 rclinc 更改設定檔。<br>請再試一次。技術細節會說明系統的回應。 | The settings could not be saved<br>The system did not let rclinc change the settings file.<br>Try again. The technical details tell what the system said. |
| `StartOverFailed` | 無法重新開始<br>有些資料沒有刪除成功。<br>請再試一次。技術細節會說明剩下什麼。 | Starting over did not work<br>Not everything could be deleted.<br>Try again. The technical details tell what is left. |

## 5. 「開發前必須確認」的結果

| 項目 | 結果 |
| --- | --- |
| 1. 版本 | `tauri` 2.13.1、`tauri-build` 2.8.1、`tauri-cli` 2.13.1，需要 Rust 1.92，與專案使用的 1.99.1 相容。外掛（autostart 2.7.0、notification 2.8.1、single-instance 2.5.5）的文件要求 1.94，也相容，但最後都沒有使用，見第 9 節 |
| 2. 內容安全政策 | `connect-src ipc: http://ipc.localhost`，其餘只有 `'self'` |
| 3. 只用 `cargo build` | 可以，前端檔案會包進執行檔（需要 `custom-protocol` 功能）。打包成安裝檔才需要 `cargo install tauri-cli` |
| 4. 能測到哪一層 | Tauri 的模擬環境可以測指令、權限與系統匣選單的處理，不會執行網頁。自我測試模式在真正的視窗中顯示每個畫面，由網頁以一個專用的指令 `report` 回報讀得到的文字，程式再逐一比對 |
| 5. 內含 daemon 的路徑 | 與主程式放在同一個目錄：macOS 是 `rclinc.app/Contents/MacOS/rclinc`，Linux 套件是 `/usr/bin/rclinc`，Windows 是安裝目錄。更新後路徑不變；使用者搬移 macOS 的應用程式之後會變。AppImage 每次執行都掛載在不同的位置，因此不提供自動啟動 |
| 6. 通知 | 外掛背後的函式庫在 macOS 上使用已過時的 `NSUserNotification`，需要系統認得應用程式的識別碼；Windows 上只有安裝過的應用程式才能以自己的名稱顯示。未簽章的 macOS 應用程式會怎麼顯示，沒有找到官方說明，列為驗收項目 |
| 7. 語言與電腦名稱 | `sys-locale` 與 `whoami`。Linux 不一定有「顯示名稱」，沒有時使用網路名稱 |
| 8. GNOME 的系統匣 | 沒有找到官方說明列出 GNOME 需要的條件，因此列為驗收項目。freedesktop.org 的規格只說桌面必須有程式負責顯示。圖形介面不依賴它：選單中的功能視窗裡都有，並有測試確認 |
| 9. Windows 簽章 | Tauri 的設定是 `certificateThumbprint`、`digestAlgorithm` 與 `timestampUrl`。以 `.pfx` 匯入的做法，官方文件說明只適用於 2023 年 6 月 1 日之前取得的 OV 憑證 |
| 10. CI 的虛擬顯示 | Tauri 的官方範例使用 `xvfb-run`。這裡是 `dbus-run-session -- xvfb-run`，三個平台的自我測試都在 CI 上通過 |
| 11. 保留 `config.toml` 的註解 | 可以，使用 `toml_edit`。測試確認註解與不認得的設定都還在 |

## 6. 測試結果

命令列、daemon 與畫面的邏輯（「Tests」步驟），基準是 `daad26f` 的 CI 執行 52040598517，現在是 52070632077：

| 平台 | 基準：通過／忽略 | 現在：通過／忽略 |
| --- | --- | --- |
| macOS | 340／9 | 436／9 |
| Linux | 337／11 | 433／11 |
| Windows | 320／12 | 416／12 |

圖形介面另有 21 項，三個平台都通過；加上 2 項會更改登入時啟動的程式，只在 CI 執行。沒有刪除或放寬既有的測試。

預設忽略的測試都是原本就有的，圖形介面只增加一種：需要螢幕的測試。

| 忽略的測試 | 原因 | 在哪裡執行 |
| --- | --- | --- |
| 真正的剪貼簿 | 會更改使用者的剪貼簿 | CI 的「Real clipboard」步驟 |
| 真正的服務 | 會更改登入時啟動的程式 | CI 的「Real service」步驟 |
| 真正的 D-Bus 通知（Linux） | 需要 D-Bus | CI 的「Notifications」步驟 |
| mDNS（3 項） | 需要多點傳播 | 只在開發機上手動執行，本階段沒有執行 |
| 位址錯誤（2 項） | 超過一分鐘 | 同上 |
| 圖形介面的視窗，以及使用真正 `rclinc` 的 2 項 | 需要螢幕，或需要先建置 `rclinc` | `scripts/check-gui.sh`，開發機與 CI |

每一項測試的說明在 [TEST-COVERAGE.md](TEST-COVERAGE.md)。

## 7. 安全不變量

| 不變量 | 靜態檢查 | 設定檢查 | 執行期檢查 |
| --- | --- | --- | --- |
| S20 不解讀外來的文字 | `invariant_s20_the_page_never_interprets_text`：網頁不使用會解讀 HTML 的功能 | `invariant_s20_the_policy_allows_nothing_but_our_own_files` | `invariant_s20_s21_the_window_shows_text_as_it_is_and_keeps_none`：視窗原樣顯示含有標記的文字。虛擬機中也以含 HTML 的文字看過 |
| S21 不保存剪貼簿內容 | `invariant_s21_the_page_keeps_nothing`：網頁不使用任何儲存功能 | 網頁元件的資料放在 rclinc 自己的目錄 | 同上一項：自我測試之後搜尋整個目錄，沒有找到內容 |
| S22 網頁只能使用列出的指令 | `invariant_s22_the_page_can_only_call_the_listed_commands` | `invariant_s22_no_plugin_offers_files_programs_or_the_network` | `invariant_s22_tauri_refuses_everything_else` |

其他不變量在本階段的延伸：

| 不變量 | 新增的測試 |
| --- | --- |
| S11 控制通道只限同一個使用者 | `invariant_s11_a_subscription_uses_the_private_channel` |
| S18 通知與說明不含剪貼簿內容 | `invariant_s18_the_interface_notifies_once_and_without_clipboard_text`、`invariant_s18_no_text_advises_to_open_the_system` |
| S19 其他裝置的名稱不會被當成控制碼 | `invariant_s19_nothing_shown_has_control_characters`、`invariant_s19_a_name_stays_in_the_details`、`invariant_s19_the_menu_shows_no_control_characters` |

S1 到 S17 與 S23 沒有改變，原有的測試都通過。

## 8. 行為變更

命令列與 daemon：

- 新指令 `rclinc service restart`、`rclinc service stop` 與 `rclinc service status --json`。
- **命令列與執行中的 daemon 版本不同時，會說明哪一邊要更新**，不再出現看不懂的錯誤。更新之後要重新啟動 daemon。
- `config.toml` 多了 `[gui]` 一節。daemon 只檢查它，不使用它。
- 圖形介面開啟而且能顯示通知時，daemon 不再重複顯示同一則。圖形介面結束或顯示失敗時，由 daemon 顯示。
- 控制通道可以訂閱變更。通知只說「哪一類資料變了」，不含內容。最多 8 個訂閱者。
- `rclinc events --json` 等輸出的既有欄位沒有改變。

沒有改變：裝置之間的協定（`rclinc/sync/1`、`rclinc/pair/1`）、`state` 的格式、既有指令的輸出，以及既有命令列測試的斷言。**可以與沒有更新的裝置繼續同步。**

## 9. 與本文件不同之處

擁有者的決定：

- **視窗固定使用淺色。** 規格寫的是跟隨系統的淺色或深色。

與規格不同：

- **沒有使用 Tauri 的外掛**（autostart、notification、single-instance）。直接使用前兩者背後的函式庫；第二次開啟時叫出視窗，使用專案原有的本機通道。這樣網頁沒有任何外掛的權限可以使用，也能為每個資料目錄分開。
- **`rclinc-gui` 是獨立的工作區，有自己的 `Cargo.lock`。** 只使用命令列的人不必下載圖形介面的相依套件。
- 多了 `rclinc service stop`、`restart` 與 `status --json`，以及 `rclinc-gui --quit`。圖形介面與安裝程式需要它們。
- 設定頁最下方多了「結束」。桌面不顯示圖示時，沒有別的方法可以結束。
- AppImage 沒有「登入時自動啟動」，因為它每次執行的位置都不同。

工作規則：

- **推送次數多於里程碑數。** 修正 CI 與虛擬機中發現的問題時另外推送。G2 之後，依您的指示沒有等 CI 通過就做下一個里程碑。
- **違反：測試留下執行中的程式。** 開發期間三個測試用的 daemon 沒有隨測試結束，發現後以 PID 結束，並修正了原因。它們使用暫存目錄，沒有碰到您的 rclinc。
- **違反：一個暫存檔寫到 `/tmp`。** 發現後已刪除。
- 9e25a24 沒有先執行完整的檢查就提交，clippy 因此在 CI 上失敗，已在 fec444f 修正。

## 10. 卡住的項目

無。

## 11. 未經執行驗證的部分

- **macOS：** Intel 的 Mac、更新、移除、重新開始、切換語言，以及區域網路的詢問與 Gatekeeper 的原文（沒有紀錄）。
- **Linux：** AppImage、GNOME 以外的桌面、其他 GNOME 電腦上的圖示，以及更新、移除、重新開始、切換語言。
- **Windows：** 實體電腦、x64 的 Windows、在 SmartScreen 按「仍要執行」、允許防火牆的詢問，以及與另一台實體電腦連線。
- 圖形介面經由公用的伺服器跨網路配對與同步。
- **簽章與公證。** 流程寫好了，但沒有憑證，所以從來沒有執行過。
- 發佈流程的整個執行。
- 螢幕報讀程式。只檢查了標籤與鍵盤操作。

## 12. 相依套件

| 套件 | 用途 |
| --- | --- |
| `toml_edit` 0.23 | 更改單一設定而保留註解。已經是 `toml` 的間接相依 |
| `tauri` 2.13、`tauri-build` 2.8 | 視窗、系統匣與打包。只有 `rclinc-gui` 使用 |
| `auto-launch` 0.6 | 登入時開啟圖形介面。與官方外掛使用的相同 |
| `notify-rust` 4.19 | 通知。與官方外掛使用的相同 |
| `sys-locale` 0.3、`whoami` 2.1 | 系統語言與電腦名稱 |
| `tempfile` 3.27 | 已經在使用，圖形介面用它安全地改寫檔案 |

- 命令列與 daemon 的 `Cargo.lock` 從 517 個套件變成 522 個，其中兩個是專案自己的 `rclinc-client` 與 `rclinc-ui-model`。
- 圖形介面有自己的 `Cargo.lock`，共 489 個套件，其中 170 個名稱是命令列沒有的。只安裝命令列的人不會編譯它們，也不需要任何圖形函式庫。

## 13. 建議的下一步

1. 發佈候選版 `v0.1.0-rc.1`，指令在 `docs/RELEASING.md` 的「候選版」。這也是發佈流程第一次真正執行。
2. 以候選版在一台實體的 Windows 電腦上做 `docs/VERIFY.md` 第 16 到 18 部分。
3. 校對第 4 節的文字，並把 README 中的截圖補上。
4. 決定是否購買 Apple 與 Windows 的憑證。沒有憑證時，每位使用者第一次開啟都會被系統擋下。需要的設定在 `docs/RELEASING.md`。

## 14. 發佈前的最後修正

2026-12-27，擁有者實測 `4bd71d7` 之後提出，都在 `phase-5` 分支。

| 項目 | 結果 |
| --- | --- |
| 背景服務的版本太舊 | 依登入時啟動的是哪一份給建議：自己的這一份是重新啟動；另一份是「改用這個應用程式內附的版本」；手動啟動的是在原處結束。從磁碟映像檔或 AppImage 執行時沒有這個按鈕，並說明原因 |
| 沒有版本編號的舊 daemon | 找到的錯誤：`service install --replace` 把它們當成「沒有在執行」，Windows 上因此停不下來。已修正，並以 `daad26f` 建置的舊版確認 |
| 在確認的問題中關閉視窗 | 找到的錯誤：再打開之後「取消」沒有作用。已修正，附測試 |
| commit 編號 | `rclinc --version` 的第四行、`doctor` 與設定頁。取不到時是 `unknown`，建置照常成功 |
| 文字 | 見第 4 節。`CheckLookup…` 除了「可以找到」與「已關閉」，多了「還不知道」：剛啟動時兩者都不是事實 |
| 候選版 | 標籤 `v0.1.0-rc.1` 原本會被拒絕，也不會標成 pre-release。已修正，附測試 |

**服務的實際替換：**

- **CI：** `the_switch_from_another_copy_keeps_this_device` 在三個平台上真的把服務從另一份換成內附的，並確認身分與設定不變。在 Linux 與 Windows 的 52070632077 通過。
- **Windows 虛擬機：** 另外安裝的是第四階段的版本，由它自己的 `service install` 設定，已和第二個裝置配對。安裝 `4a881ee` 之後出現「背景服務的版本太舊」。按「取消」什麼都沒變；確定之後，登入時啟動的是內附的那一份，`identity.key` 與 `config.toml` 的雜湊值不變，兩台裝置自動重新連線。
- 防火牆會為新的程式再詢問一次，所以確認頁也列出系統可能會詢問什麼。這是看到之後才加上的，在 `4a881ee` 的截圖中還沒有。

這次的 CI 執行 52070632077 找到兩個問題，已在之後修正：`service status --json` 的新欄位排在既有測試比對的兩個欄位之間，因此改名為 `starts` 與 `starts_this_program`；Windows 安裝程式的測試沒有等解除安裝結束就檢查資料，現在會等。

兩項既有的測試比對 `--version` 的完整輸出與 `doctor` 的版本那一行。因為擁有者要求顯示 commit，它們現在也檢查 commit，其餘的內容不變。
