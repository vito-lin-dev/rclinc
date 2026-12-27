# 發佈 rclinc

寫給專案擁有者。以 `0.1.0` 為例，從頭做到使用者可以用 Homebrew 安裝。

**狀態：發佈流程與 Homebrew formula 都沒有執行過。** 建置的部分與每次推送的 CI 使用同一個 `build.yml`，所以執行過；建立 release 的那一步從來沒有執行過。第一次請預留時間處理意外。

發佈是公開的，而且標籤一旦被別人抓走就收不回來。版本號不要重複使用：發現問題時修正後發佈 `0.1.1`。

## 候選版

正式發佈之前，先以候選版試一次整個流程。標籤是 `v<版本>-rc.<編號>`，例如 `v0.1.0-rc.1`，流程與正式版相同，差別只有：

- GitHub 上標成 pre-release，不會成為「Latest」。頁面說明這是測試用的候選版。
- 程式的版本仍是 `0.1.0`，檔名也與正式版相同。`rclinc --version` 的 `commit` 那一行可以分辨兩者。
- 不更新 Homebrew。`scripts/update-formula.sh` 會拒絕候選版的標籤。
- `CHANGELOG.md` 的 `(not released yet)` 先不改。

**狀態：標籤的檢查與 `--prerelease` 有測試（`scripts/test-scripts.sh`，以替身代替 `gh`），但真正建立 release 的那一步還沒有執行過。**

下面的指令都在 rclinc 的專案目錄執行，需要已登入的 `gh`。

1. 把 `phase-5` 合併進 `main`。`--ff-only` 保證沒有別的修改混進來；它拒絕時不要改用其他方式，先看 `main` 多了什麼。

   ```bash
   git fetch origin
   ```

   ```bash
   git switch main
   ```

   ```bash
   git merge --ff-only origin/phase-5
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
   scripts/version.sh v0.1.0-rc.1
   ```

4. 建立並推送標籤。**推送之後就會公開發佈候選版。** 只推送這一個標籤，不要用 `git push --tags`。

   ```bash
   git tag -a v0.1.0-rc.1 -m "rclinc 0.1.0, candidate 1"
   ```

   ```bash
   git push origin v0.1.0-rc.1
   ```

5. 等 `Release` 完成，大約 20 分鐘。剛推送時可能還查不到，過幾秒再執行一次。

   ```bash
   gh run watch "$(gh run list --workflow release.yml --limit 1 --json databaseId --jq '.[0].databaseId')" --exit-status --interval 30 && echo success
   ```

6. 確認結果。預期：`true`，以及[第 3 節](#3-確認-release)列出的十個檔案。

   ```bash
   gh release view v0.1.0-rc.1 --json isPrerelease,assets --jq '.isPrerelease, .assets[].name'
   ```

7. 下載並核對校驗碼。預期：九行都是 `OK`。

   ```bash
   gh release download v0.1.0-rc.1 --dir target/rc.1
   ```

   ```bash
   (cd target/rc.1 && shasum -a 256 -c SHA256SUMS)
   ```

8. 用這些檔案做 [VERIFY.md](VERIFY.md) 第 10 部分的下載項目與第 16 部分。請用瀏覽器下載要試的那一個，系統才會像對待一般使用者一樣顯示警告。

發現問題時，在 `main` 修正，再從第 2 步開始發佈 `v0.1.0-rc.2`。不要移動已經推送的標籤。要收回一個候選版時，下面的指令會刪除它的 release 與 GitHub 上的標籤；已經下載的人仍然保有檔案。

```bash
gh release delete v0.1.0-rc.1 --cleanup-tag
```

## 1. 發佈之前

1. 要發佈的修改都已合併進 `main` 並推送，而且[候選版](#候選版)試用過，沒有需要修正的問題。
2. 在 GitHub 的 Actions 頁面確認 `main` 最新的 commit **每一個工作**都是綠色，包含四個 `binary` 與四個 `installer` 工作。被取消的不算通過。
3. 依 [VERIFY.md](VERIFY.md) 至少在自己的電腦做完第 14 部分（升級）與第 11 部分（自動啟動）。
4. `CHANGELOG.md` 把 `(not released yet)` 換成日期。README「Known limitations」中的「There is no release yet」與 INSTALL.md 開頭的狀態說明也要改。
5. 版本號在 `Cargo.toml` 的 `[workspace.package]`。這次已經是 `0.1.0`；以後更改時，執行一次 `cargo build` 更新 `Cargo.lock`，一起 commit。
6. 提交並推送這些修改，再等一次 CI。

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

只推送這一個標籤。不要用 `git push --tags`，本機有許多開發時留下的標籤。

GitHub 會執行 `Release`：檢查標籤與版本、建置四個壓縮檔與五個安裝檔並各自試用一次、計算校驗碼、建立 release。標籤與版本不符時會在第一步停止，什麼都不會發佈。

## 3. 確認 release

1. 在 Actions 頁面等 `Release` 完成。
2. release 應該有十個檔案：下面的五個，以及「圖形介面的安裝檔」中的五個。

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

- **還沒有建立 release：** 可以在 Actions 頁面重新執行失敗的工作，macOS 分配不到機器時就是這樣處理。若要改程式，先刪除標籤（`git push origin :refs/tags/v0.1.0`、`git tag -d v0.1.0`），修正後從第 1 節重來。
- **release 已經建立：** 不要更換檔案或移動標籤，因為 Homebrew 的校驗碼會對不上。把有問題的 release 標為 pre-release，修正後發佈下一個版本。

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

## 4. 建立 Homebrew tap

第一次發佈時做一次。tap 是一個公開的 repository，名稱必須是 `homebrew-` 開頭，使用者才能用短的名稱安裝（[Homebrew 的說明](https://docs.brew.sh/How-to-Create-and-Maintain-a-Tap)）。

1. 在 GitHub 建立公開的 repository `vito-lin-dev/homebrew-rclinc`。
2. 在 rclinc 的專案目錄更新 formula。它會從 GitHub 下載這個標籤的原始碼來計算校驗碼，只修改 `packaging/homebrew/rclinc.rb`：

   ```bash
   scripts/update-formula.sh v0.1.0
   ```

   ```bash
   git diff
   ```

   預期：只多出 `url` 與 `sha256` 兩行。提交到 rclinc 的 `main`。

3. 把這個檔案放進 tap 的 `Formula` 目錄並推送：

   ```bash
   git clone https://github.com/vito-lin-dev/homebrew-rclinc.git ../homebrew-rclinc
   ```

   ```bash
   mkdir -p ../homebrew-rclinc/Formula && cp packaging/homebrew/rclinc.rb ../homebrew-rclinc/Formula/
   ```

4. 在 tap 裡 commit 並推送，然後確認真的裝得起來：

   ```bash
   brew install vito-lin-dev/rclinc/rclinc
   ```

   ```bash
   brew test rclinc
   ```

   ```bash
   brew audit --strict --online vito-lin-dev/rclinc/rclinc
   ```

   這台電腦若已經有以其他方式安裝的 rclinc，先以 `command -v rclinc` 確認執行的是哪一個。

5. 都成功之後，把 INSTALL.md 中 Homebrew 的 (*) 拿掉。

## 5. 之後的每個版本

1. 更改 `Cargo.toml` 與 `crates/rclinc-gui/Cargo.toml` 的版本，兩者必須相同，`CHANGELOG.md` 加上一節。`0.1` 到 `0.2` 才可以改變協定或 `state` 的格式，見 CHANGELOG 開頭。
2. `state` 的格式有改變時，先以舊版產生夾具：`scripts/make-state-fixture.sh`。
3. 重複第 1 到 3 節，再執行 `scripts/update-formula.sh <標籤>`，把 formula 複製到 tap。
