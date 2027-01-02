# rclinc 0.2.1 報告：修正版

日期：2027-01-01。分支：`fix-0.2.1`，接在 `main` 的 `ffb4bef` 之後，是線性的歷史。

本報告只寫實際執行過並看到結果的事。沒有驗證的列在[第 9 節](#9-沒有做到或沒有驗證的部分)，查不到的寫「未確認」。

## 1. 總覽

| 項目 | 結果 |
| --- | --- |
| A. GNOME 擴充套件 | 完成。「家目錄有舊版 → 移除 → 新版被使用」在 CI 上真正的 GNOME Shell 46 通過。登出的對話框沒有真的試過 |
| B. 連續收到兩張圖片後再複製第一張 | 修正。先有會失敗的測試 |
| C. `rclinc --version` | 加上 `rclinc/sync/2` |
| D. `rclinc copy` 對傳送中的圖片顯示 `copied` | 0.2.0 已經沒有這個問題，只補上測試 |
| E. 跨版本測試 | 同時涵蓋 `v0.1.1` 與 `v0.2.0` |
| F. 實機上的其他問題 | 沒有項目。您的測試結果中，除了 A 沒有列出別的問題 |

- 完成 A 到 F 時只推送了 `fix-0.2.1`，沒有推送 `main` 或標籤，沒有 force push，沒有建立 release 或 pull request。之後依您的同意合併進 `main`，包含[第 7 節](#7-合併之後找到的問題)的修正。
- `rclinc/sync/1`、`rclinc/sync/2`、`rclinc/pair/1` 與 `state` 的格式沒有改變。
- 除了 C 允許的那一項，沒有更動任何既有測試的斷言。
- 開發機上沒有啟用、停用、安裝或移除任何 GNOME 擴充套件，也沒有登出。

## 2. A：GNOME 擴充套件

### 原因

GNOME Shell 先看使用者的資料目錄，再看系統的，同一個擴充套件只用先找到的那一份。您的家目錄留著 0.1 時手動安裝的一份，所以安裝檔放在 `/usr/share` 的新版從來沒有被使用。0.2.0 只比較執行中的版本，因此只會說「請登出再重新登入」。

### 現在怎麼判斷

程式比較兩件事：磁碟上每一個位置的擴充套件，以及 GNOME Shell 透過 D-Bus 說它載入了哪一份、是否啟用。

| 情況 | 說明與按鈕 |
| --- | --- |
| 更新後還沒重新登入 | 「立即登出」 |
| 家目錄舊的一份蓋過新的 | 「移除舊的擴充套件」 |
| 同上，但那一份不得移除 | 說明原因與位置，沒有移除的按鈕 |
| 沒有啟用 | 「啟用」 |
| 沒有安裝，或只有舊的 | 「前往下載」 |
| 已啟用但無法運作（例如不適用於這一版 GNOME） | 說明，並可再檢查一次 |

- **移除**會先列出資料夾、說明不影響裝置與設定，確認後才執行。只移除擴充套件自己的檔案，再移除空的資料夾。下列情況都會拒絕，而且在執行的當下重新檢查：不在家目錄、路徑的任何一段是符號連結、uuid 或內容不是 rclinc 的擴充套件、資料夾裡有別的檔案，以及沒有新版被它蓋住。
- **啟用**立刻生效，不需要重新登入。之後程式會重新啟動背景服務，因為它只在啟動時尋找擴充套件。如果整台電腦的擴充套件都被關閉，啟用也會讓其他擴充套件重新執行，所以會先說明並詢問。
- **登出**先說明會關閉所有開啟的程式、請先存檔，再交給 GNOME 自己的對話框。程式只使用會詢問的那一種登出。
- **首次設定**在「登入時自動啟動」之後多一個步驟，只在需要時出現，也可以稍後再做。
- **「檢查」頁**把剪貼簿與擴充套件合併成一項，修正的按鈕在那一項裡，兩者原本的細節都留在「技術細節」。
- **`rclinc doctor`** 說明是哪一種情況與那一份的路徑。
- **S22：** 新的動作都不帶參數。頁面與模型只能說「移除」「啟用」「登出」，對象由後端決定；帶有路徑的訊息會被拒絕，有測試。前端的指令仍然是原本的四個。

### 官方的做法（第 7 點）

來源是 GNOME Shell 的原始碼標籤 `46.0`，並對照 `42.9` 與 `48.0`，以及 gnome-session 的原始碼。

| 問題 | 結果 | 來源 |
| --- | --- | --- |
| 以程式啟用 | `org.gnome.Shell.Extensions` 的 `EnableExtension`。`gnome-extensions enable` 使用同一個介面。GNOME Shell 還不知道的擴充套件會回答 `false` | `js/ui/shellDBus.js`、`data/dbus-interfaces/org.gnome.Shell.Extensions.xml` |
| 以程式移除 | 有 `UninstallExtension`，**沒有採用**。它會連同所有內容刪除 GNOME Shell 載入的資料夾，不檢查連結或內容，不符合您的要求 | `js/ui/extensionSystem.js` |
| 以程式登出 | `org.gnome.SessionManager` 的 `Logout(0)`。`0` 會顯示系統的對話框，`gnome-session-quit --logout` 也是這樣呼叫 | gnome-session 的 `org.gnome.SessionManager.xml` |
| 先使用哪一份 | 使用者的資料目錄優先，之後的同名擴充套件不載入 | `js/misc/fileUtils.js`、`js/ui/extensionSystem.js` |
| Wayland 上是否必須重新登入 | **是。** 擴充套件只在 GNOME Shell 啟動時尋找一次，同一個擴充套件的程式只載入一次，而 Wayland 上不能重新啟動 GNOME Shell。CI 也證實：更新檔案後停用再啟用，執行的仍是舊版 | `js/ui/extensionSystem.js`、`js/ui/runDialog.js` |

沒有新的套件。D-Bus 使用既有的 zbus。`rclinc-clipboard` 多了一個對 `serde_json` 的直接相依，用來讀 `metadata.json`；專案本來就使用同一版。

### 怎麼確認

- **真正的 GNOME Shell 46（CI，`Desktops`）：** 同一個測試用的使用者連續登入六次，每次都是新的 GNOME Shell，家目錄是暫存的。舊的擴充套件取自已發佈的 `v0.1.1`。
  1. 沒有擴充套件；放進系統目錄之後，判斷為需要重新登入，啟用被拒絕。
  2. 登入後是未啟用；啟用後立刻可以使用圖片。
  3. 家目錄有舊版：登入後使用的是舊版，判斷正確並指出路徑；移除後只有那個資料夾消失，文字照常同步，並判斷為需要重新登入。
  4. 登入後使用新版。關閉全部的擴充套件後，判斷正確並可以重新啟用。
  5. 系統目錄原地更新：判斷為需要重新登入，停用再啟用沒有用。
  6. 登入後使用新版。沒有工作階段可以登出時，登出會回報錯誤，不會改變任何東西。

  另一個使用者自己的擴充套件全程沒有被更動。
- **以替身測試：** 每一種情況的判斷、不該移除的路徑（連結、家目錄之外、其他內容、別的 uuid）、登出只使用會詢問的那一種、沒有回應與拒絕。
- **圖形介面：** 每一個確認頁按「取消」或關閉視窗都不會產生任何動作，畫面與之前完全相同；沒有經過確認頁的動作不會執行；「檢查」頁在每一種情況都只有一項；兩種語言的每一頁都檢查過。370 個畫面在開發機真正的視窗中顯示並讀回文字（使用虛構的內容與暫存的資料目錄）。

## 3. B：連續收到兩張圖片後再複製第一張

原因：程式寫入圖片之後會等剪貼簿回報那一次寫入，好把它排除。但多數系統不會回報自己寫入的圖片，所以這個等待一直留著，您真的複製第一張時就被當成遲來的回報。

現在剪貼簿會在自己的圖片真的就緒時告訴程式，之後的都算使用者的複製。S28 沒有變弱：目前這張圖片的指紋仍然會被排除，另外新增了 S28 的測試，包含在 CI 的真正剪貼簿上執行的一項。新的測試在修正之前失敗，修正之後通過。

剩下的極小可能：在 GNOME 上，如果另一個程式正好在同一瞬間重新提供較舊的那張圖片，仍可能被當成遲來的回報。沒有觀察到。

## 4. C：`rclinc --version`

```text
rclinc 0.2.1
synchronisation protocol rclinc/sync/1
synchronisation protocol rclinc/sync/2
pairing protocol rclinc/pair/1
commit …
```

固定這幾行的那一項測試一起更新，其他斷言沒有更動。

## 5. D：`rclinc copy`

0.2.0 已經會等：圖片到了才說 `copied`，沒有裝置能傳送時失敗，15 秒沒有收到資料或總共超過 10 分鐘就放棄。這是 0.2.0 開發期間在 `5488f3f` 修正的，`PROGRESS.md` 的那一行寫於修正之前。這次只補上測試，程式沒有改變。

## 6. E：跨版本測試

CI 對 `v0.1.1` 與 `v0.2.0` 各執行一次 `scripts/interop.sh`。與 `v0.2.0` 的那一次多了一項測試：圖片在兩個版本之間雙向傳遞，`0.2.0` 那一台使用 CI 虛擬螢幕上真正的剪貼簿。與 `v0.1.1` 的那一次維持原樣：文字互通，圖片不會傳給舊版，也沒有協定違規。

## 7. 合併之後找到的問題

合併進 `main` 後，GNOME 的一項文字測試失敗一次（執行編號 53158040776），重跑後通過。在 CI 上真正的 GNOME Shell 重複量測後，找到兩個原因，都發生在**前一個程式剛關閉**的時候：

1. **GNOME 自己的行為。** 程式關閉後，GNOME 會把它的文字放回剪貼簿，可能蓋掉另一個程式差不多同時複製的內容。720 次中遺失 8 次，每一次貼上的都是舊的文字；沒有程式關閉的 1100 次，一次也沒有遺失。不論有沒有使用 rclinc，那一次複製都貼不出來，rclinc 無法避免。測試改為讓其他程式一直執行，斷言沒有更動。
2. **rclinc 擴充套件的錯誤，已修正。** rclinc 在那個時刻寫入的文字，也被當成「GNOME 放回去的舊文字」而沒有回報。修正前 1600 次中有 33 次，修正後 1600 次中有 0 次。影響與 B 相同，但發生在文字：您之後再複製同一段文字，第一次可能不會傳出去。先寫了會失敗的測試，再修正。

修正在擴充套件裡，所以更新後要重新登入才會生效。擴充套件的介面沒有改變，版本仍然是 2。**因此從 0.2.0 更新到 0.2.1 時，畫面不會提示重新登入**；在那之前只是少了這一項修正，其他功能不受影響。

## 8. 新畫面的文字

| 位置 | English | 繁體中文 |
| --- | --- | --- |
| 首次設定 | One more step for GNOME | 在 GNOME 上還有一個步驟 |
| 首次設定 | On this desktop, rclinc can only notice what you copy with the help of an extension for GNOME, which comes with the installer. | 在這個桌面環境，rclinc 需要 GNOME 擴充套件的協助才能知道你複製了什麼。安裝檔已經附帶這個擴充套件。 |
| 按鈕 | Remove the old extension | 移除舊的擴充套件 |
| 按鈕 | Turn on | 啟用 |
| 按鈕 | Log out now | 立即登出 |
| 移除前的說明 | Remove the old extension? | 要移除舊的擴充套件嗎？ |
| 移除前的說明 | This folder will be deleted: {path} | 會刪除這個資料夾：{path} |
| 移除前的說明 | Your devices, your settings and other extensions stay as they are. The new extension is already installed. | 你的裝置、設定與其他擴充套件都不受影響。新的擴充套件已經安裝好了。 |
| 移除前的說明 | After that, you have to log out and log in again once, so that GNOME uses the new one. | 移除之後，需要登出並重新登入一次，GNOME 才會使用新的。 |
| 移除後 | The old extension has been removed. | 已經移除舊的擴充套件。 |
| 啟用前的說明（全部的擴充套件都關閉時） | Let GNOME run extensions again? | 要讓 GNOME 重新執行擴充套件嗎？ |
| 啟用前的說明（全部的擴充套件都關閉時） | All extensions are turned off on this computer, and rclinc cannot work without its own. If you go on, other extensions that were turned on before will run again, too. | 這台電腦關閉了所有的擴充套件，而 rclinc 需要自己的擴充套件才能運作。繼續之後，其他原本已啟用的擴充套件也會重新執行。 |
| 啟用後 | The extension is turned on. | 已經啟用擴充套件。 |
| 登出前的說明 | Log out now? | 要立即登出嗎？ |
| 登出前的說明 | Logging out closes all open programs. Save your work before you go on. | 登出會關閉所有開啟的程式，請先存檔再繼續。 |
| 登出前的說明 | The system will ask you once more, and only then log you out. After you log in again, rclinc uses the new extension. If anything is still missing then, this window tells you the next step. | 系統會再詢問一次，你確認之後才會登出。重新登入後，rclinc 就會使用新的擴充套件。如果到時還缺少什麼，這個視窗會說明下一步。 |

每一個問題都依序說明發生了什麼、為什麼、現在怎麼辦：

| 情況 | English | 繁體中文 |
| --- | --- | --- |
| 還沒重新登入 | You need to log in again to use the new extension<br>The new extension for GNOME is installed, but GNOME only loads it when you log in. Until then, images are not shared, and some texts may be missed.<br>Save your work, log out, and log in again. | 需要重新登入，才能使用新的擴充套件<br>新的 GNOME 擴充套件已經安裝好了，但 GNOME 只在登入時載入它。在那之前無法同步圖片，也可能漏掉部分文字。<br>請先存檔，再登出並重新登入。 |
| 舊的蓋過新的 | An old extension is used instead of the new one<br>Your home folder still contains an extension for GNOME from an earlier version of rclinc, and GNOME prefers it to the new one. Logging in again is not enough to change that.<br>Remove the old extension. Your devices and settings stay as they are. | 目前使用的是舊的擴充套件，不是新的<br>你的家目錄裡還留著舊版 rclinc 的 GNOME 擴充套件，GNOME 會優先使用它。只重新登入不會改善。<br>請移除舊的擴充套件。你的裝置與設定不受影響。 |
| 舊的蓋過新的，但不得移除 | An old extension is used instead of the new one<br>rclinc does not remove it, because its folder is a link, is not in your home folder, or contains something else. The technical details show where it is.<br>Move that folder somewhere else with the Files app, which shows hidden folders after you press Ctrl+H. Then run the check again. | 目前使用的是舊的擴充套件，不是新的<br>rclinc 不會移除它，因為它的資料夾是連結、不在你的家目錄裡，或是含有其他內容。技術細節會說明它的位置。<br>請用「檔案」應用程式把那個資料夾移到別的地方，按 Ctrl+H 可以顯示隱藏的資料夾。完成後再檢查一次。 |
| 沒有啟用 | The extension for GNOME is not turned on<br>On this desktop, rclinc needs it to notice what you copy.<br>Turn it on. You do not have to log in again for this. | GNOME 擴充套件還沒有啟用<br>在這個桌面環境，rclinc 需要它才能知道你複製了什麼。<br>請啟用它，不需要重新登入。 |
| 沒有安裝，或只有舊的 | The right extension for GNOME is not installed<br>On this desktop, rclinc needs it to notice what you copy. The installer for Ubuntu and Debian contains it, but the AppImage does not.<br>On Ubuntu or Debian, download the installer and open it. Then log out and log in again. | 沒有安裝適用的 GNOME 擴充套件<br>在這個桌面環境，rclinc 需要它才能知道你複製了什麼。Ubuntu 與 Debian 的安裝檔附帶這個擴充套件，AppImage 則沒有。<br>在 Ubuntu 或 Debian 上，請下載安裝檔並開啟它，再登出並重新登入。 |
| 已啟用但無法運作 | The extension for GNOME does not work<br>It is turned on, but GNOME does not run it. Perhaps it does not fit your version of GNOME.<br>Log out and log in again, then run the check. If that does not help, the report there helps others to help you. | GNOME 擴充套件無法運作<br>它已經啟用，但 GNOME 沒有執行它，可能是它不適用於你的 GNOME 版本。<br>請登出並重新登入，再檢查一次。如果沒有改善，可以把檢查的報告提供給他人協助判斷。 |
| 移除失敗 | The old extension could not be removed<br>The system did not allow it, or something has changed in the meantime.<br>Try again. The technical details tell what the system said. | 無法移除舊的擴充套件<br>系統不允許，或是在這段時間內有了變動。<br>請再試一次。技術細節會說明系統的回應。 |
| 啟用失敗 | The extension could not be turned on<br>GNOME did not accept this, or has a problem with the extension.<br>Log out and log in again, then try again. | 無法啟用擴充套件<br>GNOME 沒有接受，或是這個擴充套件有問題。<br>請登出並重新登入，再試一次。 |
| 登出沒有開始 | Logging out did not start<br>The system did not answer, or does not allow it on this computer.<br>Save your work. Then open the menu at the top right of the screen and log out there. | 沒有開始登出<br>系統沒有回應，或是這台電腦不允許這樣登出。<br>請先存檔，再開啟螢幕右上角的選單，從那裡登出。 |

取代的：在 GNOME 上，「檢查」頁原本的「無法正常使用剪貼簿」與「擴充套件版本不同」兩項，現在是一項，標題是上表第一句。問不到 GNOME Shell 的狀態時，仍然使用 0.2.0 的說明。

## 9. 沒有做到或沒有驗證的部分

- **有螢幕的 GNOME。** 2027-01-02 您在 Ubuntu 上按過「啟用」，複製恢復正常。其他按鈕沒有人在實機上按過。步驟在 [VERIFY.md 第 21 部分的第十節](VERIFY.md#21-圖片同步)。
- **「立即登出」之後 GNOME 自己的對話框：未確認。** CI 沒有可以登出的工作階段，只以假的服務確認送出的要求正確。
- **在 GNOME 46 以外的版本：未確認。** 擴充套件本身也只支援 46。
- **安裝 `.deb` 之後到啟用的完整過程：** CI 分別測試了安裝檔與擴充套件，沒有把兩者連在一起。
- **Windows 實機與虛擬機沒有試過這一版，** 只有 CI。
- 您在 2027-01-01 的實測結果已填入 VERIFY 第 21 部分。2027-01-02 再以候選版確認了每張圖片在「最近複製」只多出一個項目。沒有提到的項目都維持「未確認」。

## 10. 檢查結果

CI 執行編號 53152036654（commit `9bb5f66`）：17 個工作全部通過，沒有重跑，沒有被取消。之後程式只有第 7 節的修正。

| 平台 | 通過 | 預設忽略 | 失敗 |
| --- | --- | --- | --- |
| macOS | 654 | 18 | 0 |
| Linux | 650 | 27 | 0 |
| Windows | 610 | 20 | 0 |
| 圖形介面（每個平台） | 38 | 13 | 0 |

- 預設忽略的測試需要真正的剪貼簿、服務或視窗，大部分在 CI 的其他步驟執行。
- 桌面測試，執行編號 53152036391：Sway 與 GNOME 都通過，包含六次登入。
- 跨版本：`v0.1.1` 與 `v0.2.0` 在 CI 上都通過。開發機上在 A 完成之前也各執行過一次，沒有使用剪貼簿。
- 開發機：`scripts/check.sh`、`scripts/check-gui.sh` 與 `scripts/cross-check.sh`（Linux 與 Windows 的靜態檢查）都通過。

