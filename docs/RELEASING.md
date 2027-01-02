# 發佈 rclinc

寫給專案擁有者。以 `0.1.0` 為例，從頭做到使用者可以用 Homebrew 安裝。

**狀態：**

- **候選版的流程已經執行過。** 2026-12-27，`v0.1.0-rc.1`（`b04dcd7`）建立了 pre-release 與十個檔案。第一次執行沒有完成，重新執行失敗的工作後成功。
- **正式版的流程也執行過。** 2026-12-29，`v0.1.0`（`2f4fd2e`，與 `v0.1.0-rc.2` 相同）建立了 release 與十個檔案，九個校驗碼都正確。
- **formula 指向 `v0.2.1`。** 2026-12-31 在 CI 的 Mac（Apple 晶片）上照使用者的方式安裝 `v0.1.1` 成功；之後各版的結果見 Actions 頁面的「Homebrew」。這個 repository 本身就是 tap，見[第 4 節](#4-更新-homebrew-formula)。

發佈是公開的，而且標籤一旦被別人抓走就收不回來。版本號不要重複使用：發現問題時修正後發佈下一個版本。

## 候選版

正式發佈之前，先以候選版試一次整個流程。標籤是 `v<版本>-rc.<編號>`，例如 `v0.1.0-rc.1`，流程與正式版相同，差別只有：

- GitHub 上標成 pre-release，不會成為「Latest」。頁面說明這是測試用的候選版。
- 程式的版本仍是 `0.1.0`，檔名也與正式版相同。`rclinc --version` 的 `commit` 那一行可以分辨兩者。
- 不更新 Homebrew。`scripts/update-formula.sh` 會拒絕候選版的標籤。

**最後一個候選版與正式版要打在同一個 commit，** 這樣試用過的才是發佈出去的。所以 `CHANGELOG.md` 的日期與所有文件，在最後一個候選版之前就要改好；打了候選版之後只要再改任何檔案，就要再發佈一個候選版。

下面的指令都在 rclinc 的專案目錄執行，需要已登入的 `gh`。以 `v0.1.0-rc.2` 與分支 `release-0.1.0` 為例。切換分支用 `git checkout`；`git switch` 需要 git 2.23 以上，擁有者的電腦上沒有。

1. 把 `release-0.1.0` 合併進 `main`。`--ff-only` 保證沒有別的修改混進來；它拒絕時不要改用其他方式，先看 `main` 多了什麼。

   ```bash
   git fetch origin
   ```

   ```bash
   git checkout main
   ```

   ```bash
   git merge --ff-only origin/release-0.1.0
   ```

   ```bash
   git push origin main
   ```

2. 等 `main` 的 CI。預期：最後印出 `success`。被取消的工作在 Actions 頁面重新執行，不算通過。

   ```bash
   gh run watch "$(gh run list --workflow ci.yml --branch main --commit "$(git rev-parse HEAD)" --limit 1 --json databaseId --jq '.[0].databaseId')" --exit-status --interval 30 && echo success
   ```

3. 確認標籤符合版本。預期：印出 `0.1.0`。

   ```bash
   scripts/version.sh v0.1.0-rc.2
   ```

4. 建立並推送標籤。**推送之後就會公開發佈候選版。** 只推送這一個標籤，不要用 `git push --tags`。

   ```bash
   git tag -a v0.1.0-rc.2 -m "rclinc 0.1.0, candidate 2"
   ```

   ```bash
   git push origin v0.1.0-rc.2
   ```

   **`Release` 完成之前，不要在 GitHub 按「Create release from tag」。** 那會先建立一個空的 release，流程的最後一步就會因為 release 已經存在而失敗。

5. 等 `Release` 完成，大約 20 分鐘。剛推送時可能還查不到，過幾秒再執行一次。Mac 的工作分配不到機器時，見[流程失敗時](#流程失敗時)。

   ```bash
   gh run watch "$(gh run list --workflow release.yml --limit 1 --json databaseId --jq '.[0].databaseId')" --exit-status --interval 30 && echo success
   ```

6. 確認結果。預期：`true`，以及[第 3 節](#3-確認-release)列出的十個檔案。

   ```bash
   gh release view v0.1.0-rc.2 --json isPrerelease,assets --jq '.isPrerelease, .assets[].name'
   ```

7. 下載並核對校驗碼。預期：九行都是 `OK`。

   ```bash
   gh release download v0.1.0-rc.2 --dir target/rc.2
   ```

   ```bash
   (cd target/rc.2 && shasum -a 256 -c SHA256SUMS)
   ```

8. 用這些檔案做 [VERIFY.md](VERIFY.md) 第 10 部分的下載項目與第 16 部分。請用瀏覽器下載要試的那一個，系統才會像對待一般使用者一樣顯示警告。

發現問題時，在 `main` 修正，再從第 2 步開始發佈下一個編號，例如 `v0.1.0-rc.3`。不要移動已經推送的標籤。要收回一個候選版時，下面的指令會刪除它的 release 與 GitHub 上的標籤；已經下載的人仍然保有檔案。

```bash
gh release delete v0.1.0-rc.2 --cleanup-tag
```

## 1. 發佈之前

1. 要發佈的修改都已合併進 `main` 並推送，而且最後一個[候選版](#候選版)試用過，沒有需要修正的問題。正式版的標籤要打在**同一個 commit**。以候選版 `v0.1.0-rc.2` 為例，下面兩行必須相同：

   ```bash
   git rev-parse "v0.1.0-rc.2^{commit}" HEAD
   ```

2. 在 GitHub 的 Actions 頁面確認 `main` 最新的 commit **每一個工作**都是綠色，包含四個 `binary` 與四個 `installer` 工作。被取消的不算通過。
3. 依 [VERIFY.md](VERIFY.md) 至少在自己的電腦做完第 14 部分（升級）與第 11 部分（自動啟動）。
4. `CHANGELOG.md` 這一版的標題有日期，格式是 `(2026-12-28)`。這要在最後一個候選版之前做好。
5. 版本號在 `Cargo.toml` 的 `[workspace.package]`，以及 `crates/rclinc-gui/Cargo.toml`、`crates/rclinc-mobile/Cargo.toml`、`crates/rclinc-shell/Cargo.toml` 與 `crates/rclinc-mobile/tauri.conf.json`。`scripts/version.sh` 會拒絕不一致的版本。這次已經是 `0.1.0`；以後更改時，執行一次 `cargo build` 更新 `Cargo.lock`，一起 commit。
6. 第 4 與第 5 步若有修改，提交並推送，等 CI 通過，再發佈一個候選版。

7. 讓這一版與已經發佈的版本互相同步一次。它會先建置舊版，所以第一次要好幾分鐘；兩個角色各做一次，最後加上圖片的測試，印出 `interop with <版本>: ok`。它只使用暫存目錄，不會動到正在使用的 rclinc：

   ```bash
   scripts/interop.sh v0.1.1
   ```

   ```bash
   scripts/interop.sh v0.2.0
   ```

   ```bash
   scripts/interop.sh v0.2.1
   ```

   CI 在每次推送也會對每一版各執行一次，版本寫在 `.github/workflows/ci.yml` 的 `matrix.version`。目前是 `v0.1.1`（不會同步圖片）、`v0.2.0` 與 `v0.2.1`（會）。**不要刪除它指定的標籤，** 否則這個工作會失敗。`.github/workflows/desktops.yml` 也用到 `v0.1.1` 的擴充套件。

   - 每發佈一個正式版，加上使用者最可能還在用的那一版，並保留一個只有 `rclinc/sync/1` 的版本。協定改變、本來就不能互通的那一次，先決定要怎麼告訴使用者，再改這個值。

確認標籤與版本相符，也在工作目錄乾淨的情況下檢查一次：

```bash
scripts/version.sh v0.1.0
```

預期：印出 `0.1.0`。候選版的標籤也會通過這個檢查，所以請看清楚打的是哪一個。

```bash
scripts/check.sh
```

## 2. 推送標籤

**這一步會公開發佈。** 在 `main` 上執行：

```bash
git tag -a v0.1.0 -m "rclinc 0.1.0"
```

```bash
git push origin v0.1.0
```

只推送這一個標籤。不要用 `git push --tags`，本機有許多開發時留下的標籤。`Release` 完成之前，也不要在 GitHub 按「Create release from tag」，理由與候選版相同。

GitHub 會執行 `Release`：檢查標籤與版本、建置四個壓縮檔與五個安裝檔並各自試用一次、計算校驗碼、建立 release。標籤與版本不符時會在第一步停止，什麼都不會發佈。推送標籤只會執行 `Release`；`CI` 只在推送分支與 pull request 時執行，以免兩者互相搶 Mac 的機器。

## 3. 確認 release

1. 在 Actions 頁面等 `Release` 完成。
2. release 應該有十個檔案：下面的五個，以及「圖形介面的安裝檔」中的五個。已經放入 [Android 的簽章金鑰](#android-的簽章金鑰)時，再加上 `rclinc-0.1.0-android.apk`，以下的九與十也都多一。

   | 檔案 | 平台 |
   | --- | --- |
   | `rclinc-0.1.0-aarch64-apple-darwin.tar.gz` | macOS，Apple silicon |
   | `rclinc-0.1.0-x86_64-apple-darwin.tar.gz` | macOS，Intel |
   | `rclinc-0.1.0-x86_64-unknown-linux-gnu.tar.gz` | Linux |
   | `rclinc-0.1.0-x86_64-pc-windows-msvc.zip` | Windows |
   | `SHA256SUMS` | 校驗碼 |

3. 把十個檔案下載到同一個空資料夾，在裡面執行：

   ```bash
   shasum -a 256 -c SHA256SUMS
   ```

   預期：九行都是 `OK`。

4. 解壓縮符合自己電腦的檔案並執行 `rclinc --version`。macOS 會不會擋下、怎麼放行，見 [INSTALL.md](INSTALL.md)；請把結果記到 VERIFY.md 第 10 部分。

### 流程失敗時

- **Mac 的工作分配不到機器：** 等整個流程結束，在**同一次執行**按「Re-run failed jobs」。已經成功的工作會保留。不要刪除標籤，也不要重新推送。
- **還沒有建立 release，而需要改程式：** 先刪除標籤（`git push origin :refs/tags/v0.1.0`、`git tag -d v0.1.0`），修正後從第 1 節重來。
- **最後一步說 release 已經存在：** 有人先在 GitHub 上從標籤建立了 release。確認它是空的，在網頁上只刪除那個 release、保留標籤，再按「Re-run failed jobs」。
- **release 已經建立而有問題：** 不要更換檔案或移動標籤，因為 Homebrew 的校驗碼會對不上。把有問題的 release 標為 pre-release，修正後發佈下一個版本。

### 圖形介面的安裝檔

`Release` 也會產生五個安裝檔，內容與每次推送時 CI 做的相同：

| 檔案 | 平台 |
| --- | --- |
| `rclinc-0.1.0-mac-apple-silicon.dmg` | macOS，Apple silicon |
| `rclinc-0.1.0-mac-intel.dmg` | macOS，Intel |
| `rclinc-0.1.0-windows-setup.exe` | Windows |
| `rclinc-0.1.0-linux.deb` | Debian、Ubuntu |
| `rclinc-0.1.0-linux.AppImage` | 其他 Linux |

每一個都含有同一個 commit 建置的 `rclinc`，Windows 另含 `rclinc-background`。不必發佈也能先試用：在 Actions 頁面打開任何一次成功的執行，下載 `rclinc-installer-…`。

## 簽章：取得憑證之後才需要

沒有憑證時流程照樣成功，並在執行紀錄的最上方寫出「未簽章」。使用者第一次開啟時會看到系統的警告，見 [INSTALL.md](INSTALL.md)。

**狀態：簽章與公證從來沒有執行過，因為沒有憑證。** 第一次請先在自己的分支試。

在 GitHub 的 Settings → Secrets and variables → Actions 新增下列機密值。只有 `Release` 會使用，一般推送的 CI 讀不到。

| 名稱 | 內容 | 說明 |
| --- | --- | --- |
| `APPLE_CERTIFICATE` | 「Developer ID Application」憑證的 `.p12` 檔，以 base64 編碼 | [Tauri：macOS](https://v2.tauri.app/distribute/sign/macos/) |
| `APPLE_CERTIFICATE_PASSWORD` | 匯出 `.p12` 時設定的密碼 | 同上 |
| `APPLE_ID` | Apple 帳號的電子郵件，用於公證 | 同上 |
| `APPLE_PASSWORD` | 這個帳號的「App 專用密碼」，不是登入密碼 | 同上 |
| `APPLE_TEAM_ID` | 開發者團隊的代號 | 同上 |
| `WINDOWS_CERTIFICATE` | `.pfx` 憑證，以 base64 編碼 | [Tauri：Windows](https://v2.tauri.app/distribute/sign/windows/) |
| `WINDOWS_CERTIFICATE_PASSWORD` | 匯出 `.pfx` 時設定的密碼 | 同上 |

- macOS 需要付費的 Apple Developer 帳號。五個都設定時會簽章並送交公證；只設定前兩個時只簽章，紀錄中會寫出沒有公證。
- Windows 的方式只適用於能匯出成 `.pfx` 的憑證。Tauri 的文件說明這只包含 2023 年 6 月 1 日之前取得的 OV 憑證；之後的憑證要使用發行單位提供的工具或 Azure，那時要修改 `scripts/package-gui.sh`。
- 有簽章也不保證 Windows 立刻不再警告，它還看檔案與憑證累積的信譽。
- 不要把憑證或密碼放進這個 repository、commit 訊息或 issue。

## Android 的簽章金鑰

**沒有金鑰時，release 就沒有 Android 的檔案，** 其他都照舊；執行紀錄的最上方會寫出「This release has no app for Android」。CI 上的 `rclinc-android-debug` 只供您自己測試，`scripts/publish.sh` 會拒絕它，也拒絕任何沒有簽章、以測試用金鑰簽章或版本不符的 APK。

### 為什麼金鑰不能遺失

Android 只在新舊兩個 APK 以**同一把金鑰**簽章時才允許更新。**金鑰或密碼遺失後，再也無法更新已經安裝的 app**：每個人都要移除再重新安裝，而移除會刪除那支手機的身分，必須重新配對。Google 也說明，遺失金鑰的套件名稱無法完成開發者驗證的登記。應用程式 ID `io.github.vito_lin_dev.rclinc` 發佈後同樣不能更改。

金鑰外洩的後果更嚴重：拿到的人可以做出您的使用者會接受的「更新」。

### 產生金鑰

**只能由您自己執行，** 開發過程中沒有產生過。在這個 repository **之外**的資料夾執行；需要 JDK 的 `keytool`。

```bash
mkdir -p ~/rclinc-android-key && cd ~/rclinc-android-key
```

```bash
"$(/usr/libexec/java_home -v 17)/bin/keytool" -genkeypair -keystore rclinc.p12 -storetype PKCS12 -alias rclinc -keyalg RSA -keysize 4096 -validity 20000 -dname "CN=rclinc"
```

它會請您輸入兩次新的密碼。以密碼管理程式產生一個長的密碼並存在那裡。這種格式只有一個密碼，所以下面的兩個密碼相同。`CN=` 的內容每個人都看得到，不要填您的姓名或電子郵件。

確認可以讀取，並記下 `SHA256:` 那一行。它不是機密，之後用來核對發佈的 APK：

```bash
"$(/usr/libexec/java_home -v 17)/bin/keytool" -list -v -keystore rclinc.p12 -alias rclinc
```

**保存至少兩份** `rclinc.p12`，放在不同的地方，例如密碼管理程式的附件與一個離線的隨身碟。GitHub 的 Secrets **不是備份**：放進去之後就再也讀不出來。

### 放進 GitHub

在 repository 的 Settings → Secrets and variables → Actions 新增四個機密值。只有 `Release` 會使用。

| 名稱 | 內容 |
| --- | --- |
| `ANDROID_KEYSTORE` | `rclinc.p12` 以 base64 編碼，見下面的指令 |
| `ANDROID_KEYSTORE_PASSWORD` | 剛才的密碼 |
| `ANDROID_KEY_ALIAS` | `rclinc` |
| `ANDROID_KEY_PASSWORD` | 同一個密碼 |

下面的指令把第一個值放進剪貼簿。**先暫停 rclinc，** 否則金鑰會傳到您所有的裝置，也會出現在「最近複製」：

```bash
rclinc pause
```

```bash
base64 -i rclinc.p12 | pbcopy
```

貼到 GitHub 之後清空剪貼簿，再恢復：

```bash
printf '' | pbcopy
```

```bash
rclinc resume
```

只設定了一部分時，流程會失敗並說明缺了哪一個，不會發佈。

### 確認

- release 會有十一個檔案，`SHA256SUMS` 有十行，包含 `rclinc-<版本>-android.apk`。
- `Release` 中「android (signed)」這個工作印出 `certificate SHA-256 digest`。它必須與您記下的相同，也必須與前一版相同。
- **安裝簽章版之前要先移除測試版，** 兩者的簽章不同。移除會刪除這支手機的身分，需要重新配對，並在電腦的「裝置」頁移除舊的那一個。

**狀態：** CI 在每次推送以一把臨時產生、用完即丟的金鑰執行同一支腳本，並在模擬器上安裝與開啟產生的 APK。以真正的金鑰從來沒有執行過。

### 開發者驗證

Google 要求在通過認證的 Android 裝置上安裝的 app 必須來自已登記的開發者，不在 Google Play 上的也一樣。以下是 [Google 的說明](https://developer.android.com/developer-verification)與[常見問答](https://developer.android.com/developer-verification/guides/faq)在 2027-01-03 的內容：

- 2026 年 9 月 30 日起在巴西、印尼、新加坡與泰國實施，2027 年擴大到全球，沒有寫確切的日期。**台灣屬於 2027 年。**
- 以 adb 安裝不受影響，所以您自己測試時永遠可以使用。

您有三個選擇。程式不需要因此修改，所以可以晚一點再決定：

| 選擇 | 需要 | 對使用者的影響 |
| --- | --- | --- |
| 完整的開發者帳號 | 25 美元與身分證明文件；組織另需 D-U-N-S 編號 | 照一般方式安裝 |
| 給學生與業餘開發者的有限帳號 | 免費，不需要身分證明文件 | 最多 50 台裝置。之後可以改成完整的帳號，但不能改回來 |
| 不登記 | 無 | 使用者必須做一次「進階流程」：開啟開發人員模式、重新開機、等待一天、再確認一次。release 的說明與 [ANDROID.md](ANDROID.md#when-android-refuses-to-install-it) 已經寫進這個選擇 |

登記之後，請修改 `scripts/release-notes.sh` 中「rclinc is not registered」那一段，以及 ANDROID.md 的同一節。登記時要證明您擁有套件名稱的簽章金鑰，所以先產生金鑰。

## 4. 更新 Homebrew formula

tap 就是 rclinc 自己的 repository，不必另外建立。Homebrew 會在 `Formula/` 找到 `rclinc.rb`。名稱不是 `homebrew-` 開頭，所以使用者第一次要在 `brew tap` 後面寫出網址（[Homebrew 的說明](https://docs.brew.sh/Taps)），指令在 [INSTALL.md](INSTALL.md#homebrew)。

1. release 完成後，在 rclinc 的專案目錄更新 formula。它會從 GitHub 下載這個標籤的原始碼來計算校驗碼，只修改 `Formula/rclinc.rb`：

   ```bash
   scripts/update-formula.sh v0.1.0
   ```

   ```bash
   git diff
   ```

   預期：只有 `url` 與 `sha256` 兩行不同。

2. 提交並推送到 `main`。**推送之後，使用者的 `brew upgrade` 就會看到新版本，** 所以要在 release 完成之後才做。
3. 等 CI 的「formula with the released version」成功。失敗時先還原 formula 並推送，再找原因。

### CI 如何檢查 formula

`.github/workflows/homebrew.yml` 只在 formula 或它的腳本改變時執行，也可以在 Actions 頁面選「Homebrew」→「Run workflow」手動執行（這個檔案合併進 `main` 之後才會出現）。三個工作：

| 工作 | 做什麼 |
| --- | --- |
| is there a version to install | 看 formula 有沒有指向一個存在的 `vX.Y.Z` 標籤。沒有時留下警告，說明原因 |
| formula with the released version | 照 INSTALL.md 的方式，從 GitHub 加入這個 repository 作為 tap，執行 `brew install`、`brew test`、`brew audit --strict`，並比對 `rclinc --version`。沒有可安裝的版本時顯示 **skipped，這不算通過** |
| formula with the source code of this commit | 相同，但使用臨時的 tap 與這個 commit 的原始碼。它能發現 formula 本身的錯誤，不能證明使用者下載得到正式版 |

## 介紹頁

`site/` 是兩頁沒有建置步驟的 HTML 與 CSS，不載入任何外部的東西。`main` 上的 `site/` 有改變時，`.github/workflows/pages.yml` 會發佈它，而且只發佈這個目錄，`docs/` 不會公開成網站。2026-12-29 第一次發佈在 <https://vito-lin-dev.github.io/rclinc/>。

1. **先啟用 Pages，否則這個工作會失敗：** GitHub 上的 Settings → Pages → Source 選「GitHub Actions」。
2. 把 `site/` 合併進 `main`。如果合併時還沒有啟用，啟用之後在 Actions 頁面選「Site」→「Run workflow」，分支選 `main`。
3. 工作完成後，網址顯示在 `deploy` 上。開啟兩種語言各一次，點每一個連結。
4. 想要的話，把網址填進 repository 首頁的「About」與 README。

修改 `site/` 之後先執行：

```bash
scripts/check-site.py
```

預期：印出 `site: ok`。兩頁的內容必須一起改，結構不同時檢查會失敗。頁面不寫版本號，所以發佈新版本時不必修改。圖片是用應用程式自己的 HTML 與 CSS 加上虛構的內容畫出來的，不是視窗的截圖；畫面有明顯改變時才需要重做。

## 5. 之後的每個版本

1. 更改 `Cargo.toml` 與 `crates/rclinc-gui/Cargo.toml` 的版本，兩者必須相同，`CHANGELOG.md` 加上一節。`0.1` 到 `0.2` 才可以改變協定或 `state` 的格式，見 CHANGELOG 開頭。
2. `state` 的格式有改變時，先以舊版產生夾具：`scripts/make-state-fixture.sh`。
3. 重複第 1 到 3 節，再執行 `scripts/update-formula.sh <標籤>`，推送，並等 CI 的「formula with the released version」成功。
4. **擴充套件有改變時，** 在 release 的說明中請 GNOME 的使用者更新後登出再登入。`0.2.0` 就是這樣：登出之前只能同步文字。`0.2.1` 的擴充套件只有一項修正，介面的版本沒有改變，所以程式不會提示重新登入，要靠 release 的說明。
5. **介紹頁在合併進 `main` 時就會發佈，** 所以頁面提到新版本才有的功能時，合併之後請盡快發佈，或等到要發佈時再合併。`0.2.1` 沒有修改介紹頁。
6. **發佈正式版的那一刻，使用者就會開始收到更新提醒**（從 0.1.1 起，每天最多查一次）。提醒的按鈕開啟 Releases 頁面的最新版，所以安裝檔要齊全才能發佈。候選版是 pre-release，不會觸發提醒。0.1.0 沒有這個功能，要在 release 的說明中請那些使用者手動更新一次。
