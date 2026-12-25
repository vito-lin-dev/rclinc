# 發佈 rclinc

寫給專案擁有者。以 `0.1.0` 為例，從頭做到使用者可以用 Homebrew 安裝。

**狀態：發佈流程與 Homebrew formula 都沒有執行過。** 建置的部分與每次推送的 CI 使用同一個 `build.yml`，所以 Linux 與 Windows 執行過；macOS 請先確認最近一次 CI 的兩個 `binary` 工作是綠色。建立 release 的那一步從來沒有執行過。第一次請預留時間處理意外。

發佈是公開的，而且標籤一旦被別人抓走就收不回來。版本號不要重複使用：發現問題時修正後發佈 `0.1.1`。

## 1. 發佈之前

1. `phase-4` 已合併進 `main` 並推送。
2. 在 GitHub 的 Actions 頁面確認 `main` 最新的 commit **每一個工作**都是綠色，包含四個 `binary` 工作。被取消的不算通過。
3. 依 [VERIFY.md](VERIFY.md) 至少在自己的電腦做完第 14 部分（升級）與第 11 部分（自動啟動）。
4. `CHANGELOG.md` 把 `(not released yet)` 換成日期。README「Known limitations」中的「There is no release yet」與 INSTALL.md 開頭的狀態說明也要改。
5. 版本號在 `Cargo.toml` 的 `[workspace.package]`。這次已經是 `0.1.0`；以後更改時，執行一次 `cargo build` 更新 `Cargo.lock`，一起 commit。
6. 提交並推送這些修改，再等一次 CI。

確認標籤與版本相符，也在工作目錄乾淨的情況下檢查一次：

```bash
scripts/version.sh v0.1.0
```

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

GitHub 會執行 `Release`：檢查標籤與版本、建置四個檔案並各自執行一次、計算校驗碼、建立 release。標籤與版本不符時會在第一步停止，什麼都不會發佈。

## 3. 確認 release

1. 在 Actions 頁面等 `Release` 完成。
2. release 應該有五個檔案：

   | 檔案 | 平台 |
   | --- | --- |
   | `rclinc-0.1.0-aarch64-apple-darwin.tar.gz` | macOS，Apple silicon |
   | `rclinc-0.1.0-x86_64-apple-darwin.tar.gz` | macOS，Intel |
   | `rclinc-0.1.0-x86_64-unknown-linux-gnu.tar.gz` | Linux |
   | `rclinc-0.1.0-x86_64-pc-windows-msvc.zip` | Windows |
   | `SHA256SUMS` | 校驗碼 |

3. 把五個檔案下載到同一個空資料夾，在裡面執行：

   ```bash
   shasum -a 256 -c SHA256SUMS
   ```

   預期：四行都是 `OK`。

4. 解壓縮符合自己電腦的檔案並執行 `rclinc --version`。macOS 會不會擋下、怎麼放行，見 [INSTALL.md](INSTALL.md)；請把結果記到 VERIFY.md 第 10 部分。

### 流程失敗時

- **還沒有建立 release：** 可以在 Actions 頁面重新執行失敗的工作，macOS 分配不到機器時就是這樣處理。若要改程式，先刪除標籤（`git push origin :refs/tags/v0.1.0`、`git tag -d v0.1.0`），修正後從第 1 節重來。
- **release 已經建立：** 不要更換檔案或移動標籤，因為 Homebrew 的校驗碼會對不上。把有問題的 release 標為 pre-release，修正後發佈下一個版本。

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

1. 更改 `Cargo.toml` 的版本，`CHANGELOG.md` 加上一節。`0.1` 到 `0.2` 才可以改變協定或 `state` 的格式，見 CHANGELOG 開頭。
2. `state` 的格式有改變時，先以舊版產生夾具：`scripts/make-state-fixture.sh`。
3. 重複第 1 到 3 節，再執行 `scripts/update-formula.sh <標籤>`，把 formula 複製到 tap。
