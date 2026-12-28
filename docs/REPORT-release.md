# rclinc 0.1.0 正式版發佈準備報告

日期：2026-12-28。分支：`release-0.1.0`，接在 `main` 的 `b04dcd7` 之後，是線性的歷史。

本報告只寫實際執行過並看到結果的事。沒有做到的列在[第 6 節](#6-沒有做到與沒有驗證的)。

## 1. 總覽

規格第 3 節的五個部分都完成了。版本仍是 `0.1.0`，協定、`state` 格式與相依套件都沒有改變。沒有推送 `main` 或標籤，沒有 force push，沒有建立 release 或 pull request。

**本機檢查全部通過，但寫這份報告時，CI 還沒有全部通過。** 對含有所有程式修改的 `28f8c51`，14 個工作中 12 個通過；`gui (macos-latest)` 與 `build / installer (aarch64-apple-darwin)` 兩次都分配不到 Mac，沒有執行。這份報告的 commit 會再完整執行一次，結果在[分支的執行紀錄](https://github.com/vito-lin-dev/rclinc/actions?query=branch%3Arelease-0.1.0)，也會在對話中回報。**這兩個工作通過之前，請不要打標籤。**

**您接下來要知道的三件事：**

1. `CHANGELOG.md` 的日期是 `2026-12-28`。如果 `v0.1.0-rc.2` 不是這一天發佈，請先改日期再打標籤，因為正式版要打在同一個 commit。
2. 新功能在 Windows 虛擬機中操作過（第 4 節），但沒有人在實體的電腦上試過，macOS 與 Linux 的視窗也沒有人操作過。試用 `v0.1.0-rc.2` 時，請做 [VERIFY.md 第 19 部分](VERIFY.md#19-把使用中的電腦連接到其他裝置)。
3. 這個版本之後，推送標籤不再執行 `CI`，只執行 `Release`。

## 2. 改了什麼

| 部分 | 檔案 | 內容 |
| --- | --- | --- |
| 3.1 功能 | `crates/rclinc-ui-model`：新的 `src/model/moving.rs`，以及 `model.rs`、`effect.rs`、`screens.rs`、`text/`、`samples.rs` | 「裝置」頁多了「把這台連接到我的其他裝置」。輸入配對碼之後才重設，再以同一個名稱加入 |
| | `crates/rclinc-daemon/src/daemon.rs` | `rclinc pair join` 在已有群組時的錯誤訊息，說明要先執行 `rclinc reset` |
| 3.1 測試 | `rclinc-ui-model/tests/steps.rs`、`pages.rs`，`rclinc-gui/tests/driver.rs`，`rclinc-daemon/tests/pairing.rs`，`scripts/check-multicast.sh` | 見第 4 節 |
| 3.2 安裝說明 | `README.md`、`docs/GUI.md`、`docs/images/macos-not-opened.png` | Releases 頁面、macOS 的步驟與截圖、Windows 標成實驗性支援、`--reinstall` |
| 3.3 過時的內容 | `CHANGELOG.md`、`README.md`、`docs/INSTALL.md`、`docs/GUI.md`、`docs/RELEASING.md`、`docs/VERIFY.md` | 依規格逐項修改。另外修正了規格沒有列到的 `docs/PROTOCOL.md` 與 `docs/DECISIONS.md` 各一句 |
| 3.4 發佈說明 | 新的 `scripts/release-notes.sh`，以及 `scripts/publish.sh`、`scripts/test-scripts.sh` | 說明獨立成一個腳本，不必發佈就能先看到內容 |
| 3.5 CI | `.github/workflows/ci.yml` | 只在推送分支與 pull request 時執行 |

`rclinc-gui` 的程式沒有改變，只多了測試：畫面由 `rclinc-ui-model` 決定，重設與加入都用原有的功能。

**3.5 的依據：** GitHub 的文件〈Workflow syntax for GitHub Actions〉說明，只定義 `branches` 時，「the workflow won't run for events affecting the undefined Git ref」，也就是標籤不會觸發（[on.push 的段落](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#onpushbranchestagesbranches-ignoretags-ignore)）。樣式 `**` 包含名稱有斜線的分支（[樣式的說明](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#filter-pattern-cheat-sheet)）。沒有實際推送標籤來確認，因為規定不得推送。

## 3. 新的頁面

裝置與名稱都是虛構的。**這兩張圖是把程式實際產生的內容，用應用程式自己的 HTML 與 CSS 在瀏覽器中畫出來的，不是應用程式視窗的截圖。** 視窗本身由自我測試在三個平台顯示過每一頁並讀回文字。

輸入配對碼之前：

![中英文的新頁面：說明只有這台電腦會移過去、列出不會跟著過去的裝置、配對碼的欄位，以及「取消」與「離開並連接」](images/connect-other-devices.jpg)

配對碼錯誤之後：

![中英文的失敗頁面：說明這台已經離開原本的裝置但還沒有連接成功、配對碼不正確，以及「從這台開始」與「連接」](images/connect-failed.jpg)

### 還沒有離開時的失敗

每一格依序是畫面上的三句話：發生什麼、可能的原因、怎麼做。前兩種情況什麼都沒有改變，仍可按「取消」。無法重設時也停在這一頁；如果舊的身分其實已經不在，頁面會改成下一節「離開之後」的說明。

| 情況 | 中文 | 英文 |
| --- | --- | --- |
| 配對碼不是六位數 | **這不是配對碼**<br>配對碼一定是六位數字。<br>請再看一次另一台電腦，輸入全部六位數字。 | **This is no pairing code**<br>A pairing code has exactly six digits.<br>Look at the other computer again and enter all six digits. |
| ID 的格式不對 | **這不是 ID**<br>ID 有 64 個字元，只包含數字與字母 a 到 f。<br>請從另一台電腦複製完整的 ID。 | **This is no ID**<br>An ID has 64 characters, only digits and the letters a to f.<br>Copy the whole ID from the other computer. |
| 無法重設 | **無法重新開始**<br>有些資料沒有刪除成功。<br>請再試一次。技術細節會說明剩下什麼。 | **Starting over did not work**<br>Not everything could be deleted.<br>Try again. The technical details tell what is left. |

### 離開之後的失敗

頁面最上方一定先顯示：

> 這台已經離開原本的裝置，但還沒有連接成功。請在另一台取得新的配對碼，再試一次。
>
> This computer has left the devices it had, but is not connected to the others yet. Get a new code on the other computer and try again.

接著是下面其中一種。每一種都可以在同一頁再試，或選「從這台開始」（Start with this computer），以這台建立新的群組。只有「輸入了 ID，但沒有回應」會先自動重試，最多一分鐘，因為這時配對碼還沒有送出，不會失效。

| 情況 | 中文 | 英文 |
| --- | --- | --- |
| 區域網路中找不到裝置 | **找不到其他裝置**<br>這個網路中沒有其他使用 rclinc 的裝置，或是被防火牆擋住。<br>請確認另一台電腦已經開啟 rclinc。如果它在不同的網路，請輸入它的 ID。 | **No other device was found**<br>There is no other device with rclinc in this network, or a firewall hides it.<br>Look whether rclinc is open on the other computer. If it is in another network, enter its ID. |
| 找到但連不上 | **找到了另一台裝置，但無法連線**<br>其中一台電腦的防火牆可能擋住了連線。<br>請在兩台電腦的防火牆設定中允許 rclinc，再試一次。 | **The other device was found, but does not answer**<br>A firewall on one of the two computers may be in the way.<br>Allow rclinc in the settings of the firewall on both computers, then try again. |
| 對方沒有開放配對，或配對碼已過期 | **另一台裝置目前不接受配對碼**<br>配對碼只能使用一次，而且只有五分鐘有效。<br>請在那台裝置再選一次「加入新裝置」，並輸入新的配對碼。 | **The other device does not expect a code**<br>A code works only once and only for five minutes.<br>Choose "Add a device" there again and enter the new code. |
| 設定檔關閉了 mDNS | **無法尋找另一台裝置**<br>設定檔中關閉了在區域網路尋找裝置的功能。<br>請輸入另一台電腦的 ID。 | **rclinc cannot look for the other device**<br>Searching in the local network is turned off in the settings file.<br>Enter the ID of the other computer. |
| 輸入了 ID，但沒有回應 | **這個 ID 的電腦沒有回應**<br>它可能沒有開機、沒有連上網路，或是 ID 不正確。<br>請核對 ID，並確認另一台電腦已經連上網際網路，再試一次。 | **The computer with this ID does not answer**<br>It may be turned off or offline, or the ID is not right.<br>Compare the ID and look whether the other computer is connected to the internet. Then try again. |
| 位址通往別的裝置 | **回應的是另一台裝置**<br>這個位址通往 ID 不同的裝置。<br>請核對 ID，等一分鐘後再試一次。 | **Another device answered**<br>The address leads to a device with another ID.<br>Compare the ID, wait a minute, and try again. |
| 配對碼錯誤 | **配對碼不正確**<br>輸入的數字與另一台電腦上的不同。為了安全，那組配對碼已經失效。<br>請在另一台電腦取得新的配對碼，再輸入到這裡。 | **The pairing code was wrong**<br>The digits do not match those on the other computer. For your safety, the code is no longer valid.<br>Get a new code on the other computer and enter it here. |
| 途中斷線 | **連線中斷了**<br>完成之前，與另一台電腦的連線就中斷了。<br>請在另一台電腦取得新的配對碼，再試一次。 | **The connection broke off**<br>The other computer was disconnected before both were done.<br>Get a new code on the other computer and try again. |
| 對方拒絕 | **其他裝置不接受這台電腦**<br>它之前已經從那些裝置中移除。<br>請在這台電腦上重新開始，再重新連接。 | **The other devices do not accept this computer**<br>It was removed from them before.<br>Start over on this computer, then connect it again. |
| 目前不能加入 | **目前無法連接這台電腦**<br>它可能已經屬於其他裝置，或是上一次的嘗試還沒有結束。<br>請等一分鐘後再試一次。 | **This computer cannot be connected now**<br>It may belong to other devices already, or another attempt is still running.<br>Wait a minute and try again. |
| 其他，例如背景服務中途結束 | **沒有成功**<br>背景服務拒絕了這項操作，原因列在技術細節中。<br>請再試一次。 | **This did not work**<br>The background service refused it. The technical details tell the reason.<br>Try again. |

## 4. 3.1 的測試

| 規格的要求 | 測試 |
| --- | --- |
| 正常流程 | `a_computer_moves_to_other_devices_in_one_go`、`the_news_of_having_moved_may_come_before_the_answer` |
| 取消 | `nothing_has_changed_after_a_move_was_cancelled`、`only_the_button_leaves_the_devices` |
| 格式錯誤時沒有重設 | `a_move_with_a_wrong_format_changes_nothing` |
| 重設失敗 | `a_computer_that_could_not_leave_does_not_join`、`a_computer_that_has_left_in_spite_of_an_error_says_so` |
| 配對失敗後重試 | `after_leaving_each_failure_has_a_way_out_and_the_name_stays`、`a_device_that_does_not_answer_right_after_the_start_is_tried_again_for_a_minute`、`a_background_service_that_ends_while_joining_is_a_failure`、`whoever_has_left_can_also_start_with_this_computer` |
| 有沒有連接其他裝置時的說明，兩種語言 | `moving_tells_what_happens_to_this_computer`、`a_failure_after_leaving_says_that_the_devices_have_been_left` |
| 被移除的電腦 | `a_computer_that_was_removed_can_move_as_well`、`only_a_computer_that_is_set_up_can_move` |
| 途中的狀態更新不會跳到歡迎頁 | 正常流程的測試在每一步都檢查；另有 `closing_the_window_does_not_stop_a_move`、`a_device_set_up_elsewhere_ends_the_move`、`a_list_that_does_not_come_is_not_waited_for_without_end` |
| 真正的背景服務：兩個群組、雙向同步、名稱保留、舊的裝置沒有跟著過去 | `the_interface_connects_a_computer_to_other_devices_than_before`，以 ID 與位址連接 |
| 同上，只用配對碼，經由 mDNS | `the_interface_finds_other_devices_right_after_the_start`。CI 沒有 multicast，只在開發機以 `scripts/check-multicast.sh` 執行 |
| 真正的背景服務：錯誤的配對碼之後再試一次 | `the_interface_goes_on_after_a_wrong_code` |
| 真正的背景服務：重設途中結束程式 | `the_interface_can_be_ended_while_it_leaves_the_devices` |
| 命令列的訊息 | `rclinc-daemon/tests/pairing.rs` 中原有的測試，加上對 `rclinc reset` 的檢查 |

- 全部以暫存的資料目錄執行，沒有碰到您正在使用的 rclinc。
- 在開發機上，整個移動用了 3.3 秒（以位址連接）與 3.5 到 4.9 秒（重設後立刻以 mDNS 尋找）。
- 為了確認測試真的有效，暫時把程式改壞五種方式，每一種都有測試失敗。發佈說明的測試也以五種錯誤確認過：錯誤的版本、指向 `main` 或錯誤的標籤、不存在的段落、少一個檔案。

### 在 Windows 虛擬機中操作

以 CI 從 `28f8c51` 做出的安裝檔，在 Windows 11 ARM64 虛擬機（x64 程式，模擬執行）中操作圖形介面。「Old laptop」與「Desk PC」是同一台虛擬機裡的另外兩個背景服務，沒有剪貼簿。防火牆的詢問按了「取消」。

| 操作 | 結果 |
| --- | --- |
| 開啟新頁面 | 列出不會跟著過去的「Old laptop」 |
| 輸入五位數，按「離開並連接」 | 說明「這不是配對碼」，`rclinc id` 不變 |
| 按「取消」 | 回到「裝置」，`rclinc id` 與裝置清單不變 |
| 輸入錯誤的六位數 | 說明已經離開但還沒有連接成功，以及「配對碼不正確」 |
| 在同一頁輸入新的配對碼，不輸入 ID | 顯示「已經連接到你的其他裝置。」，ID 是新的，名稱仍是「Work PC」 |
| 兩個方向各送一段文字 | 都到了；「Old laptop」什麼都沒收到，並把舊項目顯示為離線 |
| 從「Desk PC」移除這台，再連接一次 | 說明原本的 ID 已被移除；一次就連接成功，文字再次雙向送達 |

12 張截圖在專案外的 `~/VMs/windows-rclinc/screenshots-release/`。測試後已解除安裝、刪除測試資料並關閉虛擬機；虛擬機裡留下兩條封鎖 `rclinc.exe` 的防火牆規則，是按「取消」時由 Windows 建立的。

## 5. 驗收

| 項目 | 結果 |
| --- | --- |
| 1. 沒有修改 `rclinc-core`、`rclinc-net` 與 `Cargo.lock` | 通過，`git diff --stat origin/main` 對這三者沒有輸出 |
| 2. 三個檢查腳本與 3.1 的測試 | 通過。`scripts/check.sh`（454 項通過、0 項失敗、9 項預設忽略）、`scripts/check-gui.sh`、`scripts/test-scripts.sh`，另外執行了 `scripts/check-multicast.sh`。3.1 的測試都在第 4 節的表中 |
| 3. 沒有其他「還沒有發佈」的句子 | 通過，以 `git grep` 搜尋中英文的幾種說法，沒有結果。Homebrew 的段落寫的是 tap 還沒有建立 |
| 4. 相對連結、錨點與圖片都存在 | 通過，以腳本逐一檢查 |
| 5. CI 每個工作都是綠色 | **寫報告時還沒有達成。** [執行 52278719392](https://github.com/vito-lin-dev/rclinc/actions/runs/52278719392)，commit `28f8c51`：第一次 11 個通過、3 個被取消；重跑這 3 個之後，12 個通過、2 個被取消，見下面的說明 |

CI 的細節：

- 沒有任何測試失敗。被取消的工作都是 Apple silicon 的 Mac，GitHub 給的原因是「The job was not acquired by Runner of type hosted even after multiple attempts」。
- 沒有通過的是 `gui (macos-latest)`（圖形介面的檢查）與 `build / installer (aarch64-apple-darwin)`（製作並測試 Apple silicon 的 `.dmg`）。前者的內容 `scripts/check-gui.sh` 在開發機（Apple silicon）通過；後者沒有在別處執行過。Intel 版的 `.dmg` 已在 CI 做出並通過測試。
- 三個平台的 `Tests` 都通過：macOS 454 項、Linux 451 項、Windows 434 項，差異見 [TEST-COVERAGE.md](TEST-COVERAGE.md)。

## 6. 沒有做到與沒有驗證的

- **新功能沒有在實體的電腦上試過。** 沒有兩台不同的電腦互相連接，也沒有試過不同的網路與登入後自動啟動（[VERIFY.md 第 19 部分](VERIFY.md#19-把使用中的電腦連接到其他裝置)的第 9 與第 10 步）。
- **沒有實際推送標籤**，所以「推送標籤時不執行 CI」只依據 GitHub 的文件，新的發佈說明也還沒有出現在真正的 release 頁面上。
- **macOS 與 Linux 的新頁面**只由自我測試顯示並讀回文字，沒有人看過或操作過。
- 規格第 2 節的實機結果來自您的操作，我沒有重做。
- 實體 Windows、Intel Mac 的實機、AppImage 與命令列壓縮檔的實機安裝，以及 Homebrew，仍然沒有驗證。

## 7. 正式版 release 說明的完整內容

這是 `v0.1.0` 的頁面會顯示的內容，由 `scripts/release-notes.sh v0.1.0` 產生。**標籤推送之前，裡面的連結還打不開**，因為它們指向那個標籤。

候選版的最上方多一段：

> A candidate for 0.1.0, for testing. The files are named like those of 0.1.0. `rclinc --version` shows the commit it was built from.

隨時可以再看一次：

```bash
GITHUB_REPOSITORY=vito-lin-dev/rclinc scripts/release-notes.sh v0.1.0
```

---

## Which file do I need?

**The app**, with a window. It contains the command line as well:

| System | File |
| --- | --- |
| macOS 12 or later, Apple silicon | `rclinc-0.1.0-mac-apple-silicon.dmg` |
| macOS 12 or later, Intel | `rclinc-0.1.0-mac-intel.dmg` |
| Windows 10 or 11, **experimental** | `rclinc-0.1.0-windows-setup.exe` |
| Debian 12, Ubuntu 22.04 or later | `rclinc-0.1.0-linux.deb` |
| Other Linux | `rclinc-0.1.0-linux.AppImage` |

**Only the command line**, for a terminal:

| System | File |
| --- | --- |
| macOS, Apple silicon | `rclinc-0.1.0-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `rclinc-0.1.0-x86_64-apple-darwin.tar.gz` |
| Linux, x86-64 | `rclinc-0.1.0-x86_64-unknown-linux-gnu.tar.gz` |
| Windows, x86-64 | `rclinc-0.1.0-x86_64-pc-windows-msvc.zip` |

`SHA256SUMS` has the checksums of all of them.

## Before you install

- **macOS and Windows will warn you**, because rclinc is not signed. Here is what you see and how to go on: [macOS](https://github.com/vito-lin-dev/rclinc/blob/v0.1.0/docs/GUI.md#what-macos-says-about-an-app-that-is-not-signed), [Windows](https://github.com/vito-lin-dev/rclinc/blob/v0.1.0/docs/GUI.md#what-windows-says-about-an-app-that-is-not-signed). On a Mac, choose Done in the warning, not Move to Trash.
- **Windows support is experimental.** It has only been tried in a virtual machine, never on a physical computer. Please [report problems](https://github.com/vito-lin-dev/rclinc/issues).
- Use the same version on all your devices.

[What is new](https://github.com/vito-lin-dev/rclinc/blob/v0.1.0/CHANGELOG.md) · [Installing the app](https://github.com/vito-lin-dev/rclinc/blob/v0.1.0/docs/GUI.md#installing) · [Installing the command line](https://github.com/vito-lin-dev/rclinc/blob/v0.1.0/docs/INSTALL.md)

---

## 8. 發現但沒有修改的程式問題

依規定只記錄，沒有改。

1. **舊版還在執行時開啟新版，看到的是舊版的視窗。** 這是您在 Mac 上遇到的第三個問題。第二次開啟時，新的程式只會請已經在執行的那一個顯示視窗，不比較兩者的版本（`crates/rclinc-gui/src/instance.rs`），畫面上也沒有提示。Windows 的安裝程式會先關閉舊的視窗，macOS 與 Linux 沒有這一步。目前只在文件中提醒更新前先結束 rclinc。
2. **從磁碟映像檔直接開啟時，沒有明確提醒要先拖到 Applications。** 這是第二個問題。程式知道自己在映像檔裡（`crates/rclinc-gui/src/system.rs`），但只用來避免設定登入時啟動。
3. **兩個候選版的版本號相同。** 檔名與「設定」都顯示 `0.1.0`，要用 `rclinc --version` 的 commit 才分得出 `rc.1`、`rc.2` 與正式版。最後一個候選版與正式版在同一個 commit，所以兩者本來就沒有差別。
4. **測試 `the_doctor_looks_at_a_real_daemon` 在執行期間不能建立 commit。** 測試用的程式會記錄建置時的 commit；中途建立 commit 時，先後建置的程式不一致，測試就失敗。我遇到一次，不建立 commit 重跑後通過。CI 不受影響。
