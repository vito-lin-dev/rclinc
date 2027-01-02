//! Traditional Chinese, as used in Taiwan.

use super::{Text, Trouble};

pub(super) fn text(text: Text) -> &'static str {
    match text {
        // Everywhere
        Text::Back => "上一步",
        Text::Cancel => "取消",
        Text::Next => "下一步",
        Text::TryAgain => "再試一次",
        Text::Dismiss => "知道了",
        Text::Details => "技術細節",
        Text::Working => "請稍候…",
        Text::ThisComputer => "這台電腦",
        Text::Download => "前往下載",
        Text::Seconds => "{count} 秒",
        Text::MinuteOne => "1 分鐘",
        Text::Minutes => "{count} 分鐘",
        Text::Hours => "{hours} 小時 {minutes} 分鐘",
        // The parts of the main window
        Text::TabRecent => "最近複製",
        Text::TabDevices => "裝置",
        Text::TabCheck => "檢查",
        Text::TabSettings => "設定",
        // First setup
        Text::WelcomeTitle => "歡迎使用 rclinc",
        Text::WelcomeWhat => {
            "在一台電腦複製文字或圖片，就能在另一台貼上。rclinc 讓你自己的電腦共用複製的內容。"
        }
        Text::WelcomePrivacy => {
            "複製的內容只會送到你自己的裝置，傳送時全程加密，也不需要註冊帳號。預設會使用公用伺服器，協助不同網路的裝置找到彼此。這些伺服器看得到裝置 ID 與 IP 位址，但看不到內容。"
        }
        Text::WelcomeUpdates => {
            "rclinc 每天會到 github.com 查看一次有沒有新版本。你可以在設定中關閉。"
        }
        Text::WelcomeQuestions => "系統可能會詢問",
        Text::QuestionsMac => {
            "macOS 可能會詢問是否允許 rclinc 尋找區域網路上的裝置，以及是否接受傳入的網路連線。兩者都請選「允許」，否則你的裝置可能找不到彼此。"
        }
        Text::QuestionsWindows => {
            "Windows 可能會詢問「是否要允許公開和私人網路存取此應用程式?」。請按「顯示較多」，只勾選「私人網路」，再按「允許」，否則你的裝置可能找不到彼此。如果 Windows 把你家裡或辦公室的網路當成公用網路，請在 Windows 的網路設定中改成私人網路。"
        }
        Text::QuestionsLinux => {
            "如果這台電腦有開啟防火牆，可能要先允許 rclinc 通過，你的裝置才找得到彼此。"
        }
        Text::QuestionsAndroid => {
            "Android 可能會詢問是否允許 rclinc 尋找附近的裝置，以及是否允許顯示通知。每次詢問之前，rclinc 都會先說明原因。沒有允許時，你的裝置仍然可以透過網際網路連線。"
        }
        Text::WelcomeBegin => "開始設定",
        Text::NameTitle => "為這台電腦取名",
        Text::NameLabel => "這台電腦的名稱",
        Text::NameHint => "你的其他裝置會顯示這個名稱，之後無法更改。",
        Text::KindTitle => "這是你的第一台裝置嗎？",
        Text::KindHint => "如果已經在另一台電腦設定過 rclinc，請把這台連接過去。",
        Text::KindFirst => "是，這是第一台",
        Text::KindJoin => "不是，連接我的其他裝置",
        Text::KindLater => "選錯也沒關係，之後可以在「裝置」頁更改。",
        Text::JoinTitle => "連接你的裝置",
        Text::JoinHow => {
            "在已經設定好 rclinc 的電腦上，開啟「裝置」並選「加入新裝置」，再把那裡顯示的六位數字輸入到這裡。"
        }
        Text::CodeLabel => "配對碼",
        Text::JoinOther => "另一台電腦在不同的網路",
        Text::JoinOtherHow => {
            "另一台電腦的配對碼下方有一串很長的 ID，請輸入到這裡。最簡單的方法是用訊息傳給自己再貼上。"
        }
        Text::IdLabel => "另一台電腦的 ID",
        Text::JoinStart => "連接",
        Text::JoinRunning => "正在連接你的裝置，最多需要一分鐘。",
        Text::LoginTitle => "自動啟動",
        Text::LoginWhat => {
            "每次登入這台電腦時，rclinc 可以自動啟動。這樣不需要記得開啟它，你的裝置也會保持連線。"
        }
        Text::LoginSwitch => "登入時自動啟動",
        Text::ExtensionTitle => "在 GNOME 上還有一個步驟",
        Text::ExtensionWhat => {
            "在這個桌面環境，rclinc 需要 GNOME 擴充套件的協助才能知道你複製了什麼。安裝檔已經附帶這個擴充套件。"
        }
        Text::DoneTitle => "設定完成",
        Text::DoneMac => "rclinc 的圖示在螢幕上方的選單列。你可以從那裡開啟這個視窗、暫停或結束。",
        Text::DoneWindows => {
            "rclinc 的圖示在工作列的右側，可能收在箭頭裡面。你可以從那裡開啟這個視窗、暫停或結束。"
        }
        Text::DoneLinux => {
            "如果你的桌面會顯示執行中程式的圖示，可以在那裡找到 rclinc。沒有的話，需要這個視窗時，從應用程式清單再次開啟 rclinc 即可。"
        }
        Text::DoneAndroid => {
            "rclinc 開啟時，你在其他裝置複製的內容可以直接在這裡貼上。Android 不允許應用程式得知你複製了什麼，所以從這裡傳送時，需要你按一下。"
        }
        Text::DoneStart => "開始使用",
        // Adding a device
        Text::AddTitle => "加入新裝置",
        Text::AddHow => "在新的電腦開啟 rclinc，選「不是，連接我的其他裝置」，然後輸入這組配對碼：",
        Text::AddExpires => "配對碼還有 {time} 有效，只能使用一次。",
        Text::AddOther => "新的電腦在不同的網路",
        Text::AddOtherHow => "在新的電腦上，請另外開啟「另一台電腦在不同的網路」，並輸入這個 ID：",
        Text::AddDone => "{name} 已經是你的裝置了。",
        Text::AddAnother => "再加入一台",
        Text::AddNewCode => "取得新的配對碼",
        Text::AddLater => "以後再說",
        Text::AddFinish => "完成",
        Text::AddSetUp => {
            "如果那台電腦已經設定過 rclinc，請在它的「裝置」頁選「把這台連接到我的其他裝置」。"
        }
        // The same with a QR code
        Text::AddScan => "手機或平板可以改為掃描這個 QR code：",
        Text::ScanLabel => "連接其他裝置用的 QR code",
        Text::ScanHow => {
            "在已經設定好 rclinc 的裝置上，開啟「裝置」並選「加入新裝置」，再掃描那裡顯示的 QR code。"
        }
        Text::ScanStart => "掃描 QR code",
        Text::ScanAgain => "重新掃描",
        Text::AcceptTitle => "要連接到這台裝置嗎？",
        Text::AcceptWhat => "請確認你掃描的是自己的裝置上顯示的 QR code，那裡也會顯示這組配對碼：",
        Text::AcceptWarning => "加入別人的裝置，等於把你複製的內容交給對方。",
        Text::AcceptLeaves => "這台裝置會離開目前連接的其他裝置。",
        // Connecting to other devices than before
        Text::MoveStart => "把這台連接到我的其他裝置",
        Text::MoveTitle => "連接到我的其他裝置",
        Text::MoveWhat => {
            "只有這台電腦會移過去。它會得到新的 ID，最近複製的內容會清除，名稱與設定會保留。"
        }
        Text::MoveRemoved => {
            "這台電腦原本的 ID 已經被移除，不能再使用。它會得到新的 ID，最近複製的內容會清除，名稱與設定會保留。"
        }
        Text::MoveOthers => "這些裝置不會跟著過去，之後也不再與這台電腦同步：",
        Text::MoveHint => {
            "如果沒有連接其他裝置的是另一台電腦，在那台做比較簡單：在這台選「加入新裝置」，再到那台輸入配對碼。"
        }
        Text::MoveHow => {
            "在要連接過去的那台電腦，開啟「裝置」並選「加入新裝置」，再把那裡顯示的六位數字輸入到這裡。"
        }
        Text::MoveConfirm => "離開並連接",
        Text::MoveRunning => "正在取得新的 ID，接著會連接你的其他裝置，最多需要一分鐘。",
        Text::MoveLeft => {
            "這台已經離開原本的裝置，但還沒有連接成功。請在另一台取得新的配對碼，再試一次。"
        }
        Text::MoveFirst => "從這台開始",
        Text::MoveDone => "已經連接到你的其他裝置。",
        // The state in one sentence
        Text::StateStarting => "rclinc 正在啟動",
        Text::StateReconnecting => "正在重新連線到背景服務",
        Text::StateSetUp => "尚未設定 rclinc",
        Text::StateJoining => "正在連接你的裝置",
        Text::StateJoiningHint => "顯示配對碼的那台電腦需要保持開機。",
        Text::StateOne => "已連線到 1 台裝置",
        Text::StateMany => "已連線到 {count} 台裝置",
        Text::StateNobody => "沒有其他裝置在線上",
        Text::StateNobodyHint => "其他裝置開機之後，會自動連線。",
        Text::StateAlone => "目前只有這一台裝置",
        Text::StateAloneHint => "加入另一台電腦，就能共用複製的內容。",
        Text::StatePaused => "已暫停，直到你恢復",
        Text::StatePausedFor => "已暫停，還有 {time}",
        Text::StatePausedHint => "暫停時不會分享你複製的內容，也不會收到其他裝置的內容。",
        Text::StateOnlySends => "這台電腦只傳送、不接收，可以在設定中更改。",
        Text::StateOnlyReceives => "這台電腦只接收、不傳送，可以在設定中更改。",
        Text::PauseLabel => "暫停",
        Text::PauseFive => "5 分鐘",
        Text::PauseHour => "1 小時",
        Text::PauseOpen => "直到我恢復",
        Text::Resume => "恢復",
        // Recent copies
        Text::RecentTitle => "最近複製的內容",
        Text::RecentHint => "點選一項，就能再次複製。",
        Text::RecentEmpty => "之後複製的內容會出現在這裡。",
        Text::RecentNoMatch => "沒有符合搜尋的內容。",
        Text::RecentSearch => "搜尋",
        Text::ClearAll => "清除全部",
        Text::ClearTitle => "要清除所有最近複製的內容嗎？",
        Text::ClearWhat => "你的所有裝置上的「最近複製」都會清除。",
        Text::ClearLater => "目前不在線上的裝置，會在下次連線時清除。",
        Text::ClearNot => "各台電腦剪貼簿裡現在的內容不會清除，仍然可以貼上。",
        Text::ClearFinal => "清除之後無法復原。",
        Text::ClearDone => "最近複製的內容已全部清除。",
        Text::EntryDetail => "{device}，{size}",
        Text::EntryAgain => "再次複製：{text}",
        Text::EntryHidden => "隱藏的文字",
        Text::EntryShow => "顯示",
        Text::EntryImage => "圖片，{width} × {height}",
        Text::EntryArriving => "正在取得：{percent}%",
        Text::EntryElsewhere => "按一下以取得",
        Text::EntryNowhere => "這張圖片已經無法取得",
        Text::SizeOne => "1 位元組",
        Text::SizeBytes => "{count} 位元組",
        Text::SizeKilobytes => "{count} KB",
        Text::SizeMegabytes => "{count} MB",
        Text::EntryCopied => "已複製，現在可以貼上。",
        Text::EntryComing => "正在取得這張圖片，完成後就可以貼上。",
        Text::NotSharedOne => "有 1 次複製沒有分享，因為內容被標記為機密，或是太大。",
        Text::NotSharedMany => "有 {count} 次複製沒有分享，因為內容被標記為機密，或是太大。",
        // Devices
        Text::DevicesTitle => "你的裝置",
        Text::DeviceNear => "直接連線，在同一個網路",
        Text::DeviceFar => "直接連線，透過網際網路",
        Text::DeviceDirect => "直接連線",
        Text::DeviceRelay => "透過中繼伺服器連線",
        Text::DeviceOnline => "已連線",
        Text::DeviceOffline => "未連線",
        Text::DeviceOtherVersion => "這台裝置使用不同版本的 rclinc，請把所有裝置更新到最新版。",
        Text::DeviceOtherProgram => "如果版本相同，表示為這台裝置設定的位址上是另一個程式。",
        Text::DeviceNoImages => "這台裝置的 rclinc 版本較舊，不會收到圖片。",
        Text::DeviceImagesOff => "這台裝置關閉了圖片同步。",
        Text::DeviceMore => "關於 {name}",
        Text::DevicePhone => "手機",
        Text::DeviceTablet => "平板",
        Text::DeviceVersion => "版本：{version}",
        Text::DeviceId => "裝置 ID：{id}",
        Text::DeviceFirst => "這是第一台裝置。",
        Text::DeviceAddedBy => "由 {device} 加入",
        Text::DeviceAddedByRemoved => "由 {device} 加入，而那台裝置後來被移除了",
        Text::DeviceRemove => "移除",
        Text::DeviceRemoveName => "移除 {name}",
        Text::RemoveTitle => "要移除這台裝置嗎？",
        Text::RemoveWhat => {
            "所有裝置複製的內容都不會再送到 {device}。要再次使用它，必須在那台裝置上重新開始。"
        }
        Text::RemoveFinal => "移除之後無法復原。",
        Text::RemoveDone => "已移除 {name}。",
        // Security events
        Text::EventsTitle => "最近的安全事件",
        Text::EventsEmpty => "rclinc 啟動之後沒有任何事件。",
        Text::EventAdded => "{by} 加入了 {device}。",
        Text::EventAddedByRemoved => {
            "{by} 加入了 {device}，但 {by} 已經被移除。如果不認得這台裝置，請移除它。"
        }
        Text::EventRemoved => "{by} 移除了 {device}。",
        Text::EventThisAdded => "這台電腦已經是你的裝置。",
        Text::EventThisRemoved => "這台電腦被另一台裝置移除了。",
        Text::EventStranger => "{device} 不是你的裝置。它嘗試連線，已經拒絕。",
        Text::EventPairingFailed => "加入 {device} 失敗，配對碼已經失效。",
        Text::EventWrongCode => "{device} 輸入了錯誤的配對碼，配對碼已經失效。",
        Text::EventJoinFailed => "無法經由 {device} 連接你的裝置。",
        Text::EventWrongDevice => "為 {device} 設定的位址，回應的是另一台裝置。",
        Text::EventOtherVersion => "{device} 使用不同版本的 rclinc，請把所有裝置更新到最新版。",
        Text::EventNewerVersion => "{device} 使用較新版本的 rclinc，請把所有裝置更新到最新版。",
        Text::EventMisbehaved => "{device} 送來無法理解的資料，已經忽略。",
        Text::EventExhausted => "這台電腦無法再分享任何內容，請在這台電腦上重新開始。",
        Text::EventLargeImage => "圖片太大，沒有同步。",
        Text::EventNoImage => "沒有其他裝置能傳送這張圖片，你可以再試一次。",
        Text::AgoNow => "剛剛",
        Text::AgoMinutes => "{count} 分鐘前",
        Text::AgoHours => "{count} 小時前",
        Text::AgoDays => "{count} 天前",
        // Notifications of the system
        Text::NoticeAdded => "有新裝置加入",
        Text::NoticeAddedByRemoved => "警告：被移除的裝置加入了另一台裝置",
        Text::NoticeRemoved => "有裝置被移除",
        Text::NoticeThisRemoved => "這台電腦被移除了",
        Text::NoticeThisRemovedBody => "另一台裝置移除了這台電腦，之後不會再分享任何內容。",
        Text::NoticePairingFailed => "無法加入裝置",
        Text::NoticeOtherVersion => "有裝置使用不同版本的 rclinc",
        Text::NoticeUpdate => "rclinc 有新版本",
        Text::NoticeUpdateBody => "版本 {version} 已經推出。請開啟 rclinc 前往下載。",
        Text::NoticeMore => "還有其他事件",
        Text::NoticeMoreOne => "另外有 1 個事件，可以在 rclinc 的「檢查」中查看。",
        Text::NoticeMoreMany => "另外有 {count} 個事件，可以在 rclinc 的「檢查」中查看。",
        Text::NoticeClosed => "rclinc 仍在執行",
        Text::NoticeClosedBody => {
            "只是關閉了視窗。要再次開啟，請使用 rclinc 的圖示，或再次啟動 rclinc。"
        }
        // Finding out what is wrong
        Text::CheckTitle => "一切正常嗎？",
        Text::CheckWhat => "有東西不正常時，rclinc 會找出原因。檢查不會更改任何東西。",
        Text::CheckRun => "開始檢查",
        Text::CheckRunning => "檢查中…",
        Text::CheckFine => "一切正常",
        Text::CheckOne => "有 1 項需要注意",
        Text::CheckMany => "有 {count} 項需要注意",
        Text::CheckReport => "不含名稱與位址的報告，可以提供給他人協助判斷",
        Text::CheckOwnCopy => "目前使用的是這個應用程式內附的背景服務。",
        Text::CheckOtherCopy => {
            "目前使用的是這台電腦上另外安裝的 rclinc。這個應用程式會與它一起運作，不會重複安裝。"
        }
        Text::CheckVersionGood => "這個應用程式與背景服務的版本相符。",
        Text::CheckVersionBad => "這個應用程式與背景服務的版本不同。請重新啟動背景服務。",
        Text::CheckVersionCopy => {
            "這個應用程式與另外安裝的 rclinc 版本不同。請更新那一份，或改用這個應用程式內附的版本。"
        }
        Text::CheckVersionManual => {
            "這個應用程式與執行中的 rclinc 版本不同，而且它是以其他方式啟動的。請先結束它，再從這裡啟動背景服務。"
        }
        Text::CheckServiceGood => "背景服務正在執行。",
        Text::CheckServiceManual => "背景服務正在執行，但不會自動啟動，可以在設定中更改。",
        Text::CheckServiceBad => "背景服務沒有執行。請在「最近複製」頁面啟動它。",
        Text::CheckKeyGood => "這台電腦的金鑰受到保護。",
        Text::CheckKeyBad => {
            "這台電腦的金鑰有問題。如果不是剛還原備份造成的，請在這台電腦上重新開始。"
        }
        Text::CheckControlGood => "只有你能控制這台電腦上的 rclinc。",
        Text::CheckControlBad => "其他人可能可以控制這台電腦上的 rclinc。請重新啟動電腦。",
        Text::CheckSettingsGood => "設定沒有問題。",
        Text::CheckSettingsBad => {
            "設定有錯誤，或是還沒有生效。請重新啟動電腦；如果沒有改善，請看技術細節。"
        }
        Text::CheckClipboardGood => "rclinc 可以讀取與寫入你複製的內容。",
        Text::CheckClipboardBad => "rclinc 無法正常使用剪貼簿，技術細節會說明缺少什麼。",
        Text::CheckExtensionGood => "GNOME 擴充套件運作正常。",
        Text::CheckExtensionBad => {
            "GNOME 擴充套件沒有安裝、沒有啟用，或版本不同。請安裝這個應用程式附帶的版本，再登出並重新登入。"
        }
        Text::CheckSyncGood => "會傳送與接收複製的內容。",
        Text::CheckSyncBad => "目前沒有雙向分享，因為已經暫停，或是設定為單向。",
        Text::CheckNetworkGood => "這台電腦已經連上網路。",
        Text::CheckNetworkBad => {
            "這台電腦沒有網路，或是連不上中繼伺服器。同一個網路的裝置可能仍然找得到彼此。"
        }
        Text::CheckLookupGood => "你的裝置可以從其他網路找到這台電腦。",
        Text::CheckLookupOff => "從其他網路尋找這台電腦的功能已經關閉。",
        Text::CheckLookupUnknown => "還不知道其他網路的裝置能不能找到這台電腦，請稍後再檢查一次。",
        Text::CheckLookupBad => {
            "其他網路的裝置可能找不到這台電腦。如果你的裝置都在同一個網路，可以在設定中開啟「只在區域網路使用」。"
        }
        Text::CheckDeviceGood => "有一台你的裝置已經連線。",
        Text::CheckDeviceBad => "有一台你的裝置沒有連線。請確認它已經開機，而且正在執行 rclinc。",
        Text::CheckDeviceVersion => {
            "有一台你的裝置使用不同版本的 rclinc。請把所有裝置更新到最新版。"
        }
        Text::CheckFirewallGood => "防火牆沒有造成阻礙。",
        Text::CheckFirewallBad => {
            "防火牆可能造成阻礙。如果你的裝置找不到彼此，請在防火牆的設定中允許 rclinc。"
        }
        Text::CheckNearbyGood => "rclinc 可以與同一個網路的裝置連線。",
        Text::CheckNearbyBad => "rclinc 不能與同一個網路的裝置連線。",
        Text::SettingsKeep => "保持連線",
        Text::SettingsKeepHint => {
            "使用其他 app 時也會收到複製的內容。Android 會一直顯示一則通知，也會比較耗電。這台裝置重新開機後，請先開啟一次 rclinc。"
        }
        Text::SettingsSendOnOpen => "開啟 rclinc 時自動傳送",
        Text::SettingsSendOnOpenHint => {
            "一開啟 rclinc，就把剪貼簿的內容傳到你的其他裝置。Android 會顯示 rclinc 讀取了剪貼簿。"
        }
        Text::ClipNew => "你複製了其他裝置還沒有的內容。",
        Text::ClipSend => "傳送剪貼簿",
        Text::SentOne => "已傳送到 1 台裝置。",
        Text::SentMany => "已傳送到 {count} 台裝置。",
        Text::SentLater => "現在沒有連上其他裝置。",
        Text::SentLaterBody => {
            "連上之後會自動傳送。如果 Android 在那之前關閉了 rclinc，就需要再傳送一次。"
        }
        Text::SendSetUp => "請先連接你的其他裝置。",
        Text::SendSetUpBody => "剛才的內容沒有傳送。完成之後，請再傳送一次。",
        Text::SendStart => "開始設定",
        Text::SendAfterwards => {
            "剛才要傳送的內容還沒有送出。請先連接你的其他裝置，完成之後再傳送一次。"
        }
        Text::SendNothing => "沒有傳送任何內容。",
        Text::SendPrivate => "你複製的內容被來源 app 標記為私密，所以 rclinc 不會傳送。",
        Text::SendEmpty => "沒有可以傳送的內容。",
        Text::SettingsMetered => "使用行動網路時也取得圖片",
        Text::SettingsMeteredHint => {
            "關閉時，在可能要付費的網路上，圖片會等你按一下才取得。文字一律立即收到。"
        }
        Text::SettingsLarge => "太大的圖片",
        Text::LargeAsk => "每次詢問",
        Text::LargeShrink => "縮小後傳送",
        Text::LargeRefuse => "不要傳送",
        Text::LargeTitle => "這張圖片太大",
        Text::LargeBody => {
            "rclinc 能傳送的圖片最大是 16 MB，而照片轉成其他裝置都能用的格式後會變大。可以改為傳送縮小的版本，這台裝置上的圖片不會改變。"
        }
        Text::LargeRemember => "記住我的選擇",
        Text::SendImageTooLarge => "圖片太大。可以在 rclinc 的設定中選擇傳送縮小的版本。",
        Text::SendImagesOff => "rclinc 的設定中已關閉圖片的分享。",
        Text::SendTooLarge => "內容太大，rclinc 無法傳送。",
        Text::SendOther => "rclinc 只能傳送文字與圖片。",
        Text::SendPaused => "你已暫停 rclinc。請開啟 rclinc 來繼續。",
        Text::SendReceiveOnly => "這台裝置設定為只接收。可以在 rclinc 的設定中更改。",
        Text::SendFailed => "發生問題。請開啟 rclinc，到「檢查」了解原因。",
        Text::KeepTitle => "rclinc 保持連線中",
        Text::KeepStop => "停止",
        Text::ArrivedTitle => "其他裝置有新的內容",
        Text::ArrivedBody => "Android 不讓 rclinc 在背景放進剪貼簿。請按「複製」。",
        Text::ArrivedCopy => "複製",
        Text::ArrivedDone => "已複製，可以貼上了。",
        Text::ArrivedGone => "沒有新的內容可以複製。開啟 rclinc 可以看到最近的內容。",
        Text::CheckBackgroundGood => "使用其他 app 時，rclinc 可以照你的設定運作。",
        Text::CheckBackgroundBad => {
            "使用其他 app 時，Android 可能會中斷 rclinc 的連線。請開啟 rclinc 的系統設定，選「電池」，允許在背景使用。"
        }
        Text::CheckAsus => {
            "這是華碩的手機。要讓 rclinc 保持連線，請開啟系統的「設定」，依序選「電池」、「自啟動管理」，然後允許 rclinc。如果那裡開啟了「偵測異常耗電的應用程式」，它也可能停止 rclinc。"
        }
        Text::CheckNoticesGood => "Android 會顯示 rclinc 的通知。",
        Text::CheckNoticesBad => "Android 不會顯示 rclinc 的通知。",
        Text::CheckCameraGood => "掃描 QR code 沒有問題。",
        Text::CheckCameraBad => "相機無法掃描 QR code。你可以改為輸入配對碼與 ID。",
        Text::CheckSearchGood => "這台裝置會在同一個網路尋找你的其他裝置。",
        Text::CheckSearchBad => {
            "這台裝置沒有在同一個網路尋找其他裝置。仍然可以用 QR code 或 ID 連接。"
        }
        Text::CheckClockGood => "這台電腦可以繼續分享。",
        Text::CheckClockBad => "這台電腦即將無法分享，請在這台電腦上重新開始。",
        Text::CheckOtherGood => "另一項檢查沒有發現問題。",
        Text::CheckOtherBad => "另一項檢查發現了問題，請看技術細節。",
        // Settings
        Text::SettingsLanguage => "語言",
        Text::LanguageSystem => "與系統相同",
        Text::LanguageEnglish => "English",
        Text::LanguageChinese => "繁體中文",
        Text::SettingsLoginHint => "關閉之後，只有在這個應用程式開啟時，你的裝置才會連線。",
        Text::SettingsLoginOther => "另外安裝的那一份背景服務，無論如何都會自動啟動。",
        Text::SettingsLoginPlace => {
            "這個應用程式目前從磁碟映像檔或 AppImage 執行，下次登入時可能已經不在，所以無法改用它內附的版本。"
        }
        Text::SettingsNotify => "通知",
        Text::SettingsNotifyHint => "有裝置加入或移除時通知你。",
        Text::SettingsHide => "隱藏複製的內容",
        Text::SettingsHideHint => "「最近複製的內容」只會顯示來源與大小，需要時再顯示內容。",
        Text::SettingsImages => "同步圖片",
        Text::SettingsImagesHint => {
            "複製的圖片也會分享，每張最多 16 MB。使用舊版 rclinc 的裝置不會收到圖片。"
        }
        Text::SettingsDirection => "這台電腦的分享方式",
        Text::DirectionBoth => "傳送與接收",
        Text::DirectionSend => "只傳送",
        Text::DirectionReceive => "只接收",
        Text::SettingsLocal => "只在區域網路使用",
        Text::SettingsLocalHint => {
            "關閉協助不同網路的裝置找到彼此的公用伺服器。開啟之後，不同網路的裝置之間無法同步。"
        }
        Text::SettingsRestart => "更改最後四項設定時，背景服務會短暫重新啟動。",
        Text::StartOver => "在這台電腦上重新開始",
        Text::StartOverHint => {
            "這台電腦會像剛安裝時一樣重新設定。如果只是要連接其他裝置，請在「裝置」頁選「把這台連接到我的其他裝置」。"
        }
        Text::StartOverTitle => "要在這台電腦上重新開始嗎？",
        Text::StartOverWhat => {
            "這台電腦會得到新的 ID，必須重新連接你的裝置，它最近複製的內容也會清除。你的其他裝置與設定都不受影響。"
        }
        Text::StartOverOld => "其他裝置仍然會列出這台電腦（{device}），請在那裡移除它。",
        Text::StartOverFinal => "重新開始之後無法復原。",
        Text::SettingsUpdates => "自動檢查新版本",
        Text::SettingsUpdatesHint => {
            "每天最多連到 github.com 一次。GitHub 會看到這台電腦的 IP 位址，但不會送出任何關於你或裝置的資料。"
        }
        Text::SettingsUpdatesLocal => {
            "因為「只在區域網路使用」已經開啟，所以不會自動檢查。你仍然可以按下方的「立即檢查」。"
        }
        Text::SettingsAbout => "版本",
        Text::SettingsVersion => "目前的版本是 {version}。",
        // New versions
        Text::ImageTitle => "請先把 rclinc 移到「應用程式」",
        Text::ImageHow => "請先結束 rclinc，把它拖到「應用程式」，再從那裡開啟。",
        Text::ImageWhy => "從這裡開啟時，它無法在你登入時自動啟動，更新後也可能找不到。",
        Text::UpdateNew => "rclinc 有新版本 {version}",
        Text::UpdateHow => "安裝之前請先結束 rclinc。你的裝置與設定都會保留。",
        Text::UpdateSkip => "這一版不再提醒",
        Text::UpdateCheck => "立即檢查",
        Text::UpdateSearching => "正在檢查新版本…",
        Text::UpdateNone => "目前已經是最新版本。上次檢查：{time}。",
        Text::UpdateUnknown => "還不知道有沒有新版本。",
        Text::UpdateTooSoon => "不到一分鐘前才檢查過，請稍等一下。",
        // Icon and menu
        Text::TrayOpen => "開啟 rclinc",
        Text::TrayPauseFive => "暫停 5 分鐘",
        Text::TrayPauseHour => "暫停 1 小時",
        Text::TrayPauseOpen => "暫停直到恢復",
        Text::TrayQuit => "結束",
        Text::QuitTitle => "要結束 rclinc 嗎？",
        Text::QuitOwn => "背景服務會一起結束。再次開啟 rclinc 之前，不會分享任何內容。",
        Text::QuitService => "只會結束這個應用程式。背景服務會繼續執行，你的裝置也會保持連線。",
        Text::QuitConfirm => "結束",
        // Buttons that solve a problem
        Text::FixStart => "啟動背景服務",
        Text::FixCheck => "找出原因",
        Text::FixCode => "輸入其他配對碼",
        Text::FixOther => "輸入 ID",
        Text::FixSettings => "開啟設定",
        Text::FixRestart => "重新啟動背景服務",
        Text::FixReplace => "改用這個應用程式內附的版本",
        Text::FixRemoveExtension => "移除舊的擴充套件",
        Text::FixTurnOn => "啟用",
        Text::Allow => "允許",
        Text::OpenSystem => "開啟系統設定",
        Text::FixLogOut => "立即登出",
        // Using this app instead of another copy
        Text::ReplaceTitle => "要改用這個應用程式內附的版本嗎？",
        Text::ReplaceWhat => {
            "背景服務會停止一下，接著改由這個應用程式內附的版本執行，之後每次登入也會啟動這一份。"
        }
        Text::ReplaceKeeps => {
            "這台電腦的 ID、設定與你的裝置都會保留，不需要重新連接。只有最近複製的內容會清除。"
        }
        Text::ReplaceOther => {
            "另外安裝的那一份不會被刪除，但登入時不再啟動。如果不需要它，可以自行移除。"
        }
        Text::ReplaceWhere => "另外安裝的那一份：{program}",
        Text::ReplaceDone => "已經改用這個應用程式內附的版本。",
        // The extension for GNOME
        Text::RemoveExtensionTitle => "要移除舊的擴充套件嗎？",
        Text::RemoveExtensionWhat => "會刪除這個資料夾：{path}",
        Text::RemoveExtensionKeeps => {
            "你的裝置、設定與其他擴充套件都不受影響。新的擴充套件已經安裝好了。"
        }
        Text::RemoveExtensionThen => "移除之後，需要登出並重新登入一次，GNOME 才會使用新的。",
        Text::RemoveExtensionDone => "已經移除舊的擴充套件。",
        Text::AllowExtensionsTitle => "要讓 GNOME 重新執行擴充套件嗎？",
        Text::AllowExtensionsWhat => {
            "這台電腦關閉了所有的擴充套件，而 rclinc 需要自己的擴充套件才能運作。繼續之後，其他原本已啟用的擴充套件也會重新執行。"
        }
        Text::ExtensionTurnedOn => "已經啟用擴充套件。",
        Text::LogOutTitle => "要立即登出嗎？",
        Text::LogOutWhat => "登出會關閉所有開啟的程式，請先存檔再繼續。",
        Text::LogOutThen => {
            "系統會再詢問一次，你確認之後才會登出。重新登入後，rclinc 就會使用新的擴充套件。如果到時還缺少什麼，這個視窗會說明下一步。"
        }
    }
}

/// What happened, why, and what to do about it.
pub(super) fn trouble(trouble: Trouble) -> [&'static str; 3] {
    match trouble {
        Trouble::ServiceStopped => [
            "背景服務沒有執行",
            "它已經結束，或從來沒有啟動。沒有它就無法分享任何內容。",
            "請重新啟動它。",
        ],
        Trouble::ServiceFailed => [
            "背景服務無法啟動",
            "原因可能列在技術細節中。",
            "請再試一次。如果沒有改善，請重新啟動電腦。",
        ],
        Trouble::KeyLost => [
            "這台裝置的金鑰已經遺失",
            "保護金鑰的資料由系統保管，但系統已經沒有那份資料，而且無法復原。",
            "請在這台裝置上重新開始，再重新連接你的其他裝置。",
        ],
        Trouble::LocalNetworkOpen => [
            "還不能與同一個網路的裝置連線",
            "系統會先徵求你的同意。在那之前，你的裝置只能透過網際網路連線。",
            "請選「允許」，並在系統詢問時同意。系統把這些裝置稱為「鄰近裝置」。",
        ],
        Trouble::LocalNetworkRefused => [
            "沒有與同一個網路的裝置連線的權限",
            "這項權限沒有被允許，所以你的裝置只能透過網際網路連線。",
            "請開啟 rclinc 的系統設定，選「權限」中的「鄰近裝置」，然後允許。",
        ],
        Trouble::NotificationsOpen => [
            "還不能顯示通知",
            "系統會先徵求你的同意。沒有通知時 rclinc 仍然可以運作，只是你看不到目前是否連線。",
            "請選「允許」，並在系統詢問時同意。",
        ],
        Trouble::NotificationsRefused => [
            "沒有顯示通知的權限",
            "這項權限沒有被允許。沒有通知時 rclinc 仍然可以運作，只是你看不到目前是否連線。",
            "請開啟 rclinc 的系統設定，選「通知」，然後允許。",
        ],
        Trouble::CameraOpen => [
            "還不能使用相機",
            "相機只用來掃描 QR code，但剛才沒有允許。",
            "請選「重新掃描」，並在系統詢問時同意；也可以改為輸入六位數配對碼。",
        ],
        Trouble::CameraRefused => [
            "沒有使用相機的權限",
            "相機只用來掃描 QR code。這項權限沒有被允許，系統也不會再詢問。",
            "請開啟 rclinc 的系統設定，選「權限」中的「相機」，然後允許；也可以改為輸入六位數配對碼。",
        ],
        Trouble::CameraFailed => [
            "無法使用相機",
            "可能有其他 app 正在使用相機，或這台裝置沒有相機。",
            "請關閉其他使用相機的 app 再試一次，或改為輸入六位數配對碼。",
        ],
        Trouble::ScanForeign => [
            "這不是 rclinc 的 QR code",
            "它屬於別的用途，rclinc 沒有使用它。",
            "請在你的另一台裝置開啟 rclinc 的「裝置」，選「加入新裝置」，再掃描那裡顯示的 QR code。",
        ],
        Trouble::ScanNewer => [
            "這個 QR code 來自較新版的 rclinc",
            "這個版本看不懂它的內容。",
            "請更新這台裝置上的 rclinc，或改為輸入六位數配對碼。",
        ],
        Trouble::ScanDamaged => [
            "這個 QR code 無法使用",
            "它看起來是 rclinc 的 QR code，但內容不完整或有錯。",
            "請在另一台裝置取得新的配對碼再掃描，或改為輸入六位數配對碼。",
        ],
        Trouble::ScanOwn => [
            "這是這台裝置自己的 QR code",
            "裝置不能連接到自己。",
            "請掃描另一台裝置上顯示的 QR code。",
        ],
        Trouble::ServiceOlder => [
            "背景服務的版本太舊",
            "這個應用程式已經更新，但背景服務仍在執行更新之前的版本。",
            "請重新啟動背景服務。",
        ],
        Trouble::ServiceOlderCopy => [
            "背景服務的版本太舊",
            "登入時啟動的是另外安裝的 rclinc，它比這個應用程式舊。重新啟動之後，執行的仍然是那一份。",
            "請改用這個應用程式內附的版本，或更新另外安裝的那一份。",
        ],
        Trouble::ServiceOlderPlace => [
            "背景服務的版本太舊",
            "登入時啟動的是另外安裝的 rclinc，它比這個應用程式舊。這個應用程式目前從磁碟映像檔或 AppImage 執行，下次登入時可能已經不在，所以無法取代那一份。",
            "在 Mac 上，請把這個應用程式移到「應用程式」檔案夾再開啟。在 Linux 上，請改用安裝套件，不要使用 AppImage。也可以更新另外安裝的那一份。",
        ],
        Trouble::ServiceOlderManual => [
            "背景服務的版本太舊",
            "執行中的是較舊的 rclinc，它是以其他方式啟動的，不是由這個應用程式，也不是在登入時啟動。",
            "請在啟動它的地方結束它。之後這個應用程式會啟動內附的版本。",
        ],
        Trouble::ReplaceFailed => [
            "無法改用內附的版本",
            "舊的背景服務沒有結束，或是系統沒有接受這項變更。",
            "請再試一次。技術細節會說明系統的回應。",
        ],
        Trouble::ServiceNewer => [
            "這個應用程式的版本太舊",
            "這台電腦上另一份 rclinc 的版本比較新。",
            "請更新這個應用程式。",
        ],
        Trouble::ServiceForeign => [
            "無法從這裡重新啟動背景服務",
            "它是以手動方式啟動的，不是由這個應用程式啟動。",
            "請在啟動它的地方結束它，再從這裡啟動。",
        ],
        Trouble::WrongPlace => [
            "無法從這個位置設定自動啟動",
            "應用程式目前的位置在下次登入時可能不存在，例如磁碟映像檔。",
            "在 Mac 上，請把它移到「應用程式」檔案夾再開啟。在 Linux 上，請改用安裝套件，不要使用 AppImage。",
        ],
        Trouble::LoginFailed => [
            "無法更改自動啟動",
            "系統沒有接受這項變更。",
            "請再試一次。技術細節會說明系統的回應。",
        ],
        Trouble::Removed => [
            "這台電腦已被移除",
            "你的另一台裝置移除了它，所以不會再分享任何內容。",
            "如果要再次使用，請把它連接到你的其他裝置，或在這台電腦上重新開始。",
        ],
        Trouble::Clipboard => [
            "rclinc 無法正常使用剪貼簿",
            "系統或桌面不允許，或是缺少必要的元件。",
            "請找出缺少什麼。",
        ],
        Trouble::Exhausted => [
            "這台電腦無法再分享任何內容",
            "內部的計數器已經用盡，正常使用不會發生這種情況。",
            "請在這台電腦上重新開始。",
        ],
        Trouble::NobodyFound => [
            "找不到其他裝置",
            "這個網路中沒有其他使用 rclinc 的裝置，或是被防火牆擋住。",
            "請確認另一台電腦已經開啟 rclinc。如果它在不同的網路，請輸入它的 ID。",
        ],
        Trouble::NobodyReachable => [
            "找到了另一台裝置，但無法連線",
            "其中一台電腦的防火牆可能擋住了連線。",
            "請在兩台電腦的防火牆設定中允許 rclinc，再試一次。",
        ],
        Trouble::NobodyOpen => [
            "另一台裝置目前不接受配對碼",
            "配對碼只能使用一次，而且只有五分鐘有效。",
            "請在那台裝置再選一次「加入新裝置」，並輸入新的配對碼。",
        ],
        Trouble::SearchOff => [
            "無法尋找另一台裝置",
            "設定檔中關閉了在區域網路尋找裝置的功能。",
            "請輸入另一台電腦的 ID。",
        ],
        Trouble::Unreachable => [
            "這個 ID 的電腦沒有回應",
            "它可能沒有開機、沒有連上網路，或是 ID 不正確。",
            "請核對 ID，並確認另一台電腦已經連上網際網路，再試一次。",
        ],
        Trouble::WrongDevice => [
            "回應的是另一台裝置",
            "這個位址通往 ID 不同的裝置。",
            "請核對 ID，等一分鐘後再試一次。",
        ],
        Trouble::WrongCode => [
            "配對碼不正確",
            "輸入的數字與另一台電腦上的不同。為了安全，那組配對碼已經失效。",
            "請在另一台電腦取得新的配對碼，再輸入到這裡。",
        ],
        Trouble::Interrupted => [
            "連線中斷了",
            "完成之前，與另一台電腦的連線就中斷了。",
            "請在另一台電腦取得新的配對碼，再試一次。",
        ],
        Trouble::Refused => [
            "其他裝置不接受這台電腦",
            "它之前已經從那些裝置中移除。",
            "請在這台電腦上重新開始，再重新連接。",
        ],
        Trouble::JoinImpossible => [
            "目前無法連接這台電腦",
            "它可能已經屬於其他裝置，或是上一次的嘗試還沒有結束。",
            "請等一分鐘後再試一次。",
        ],
        Trouble::NameInvalid => [
            "無法使用這個名稱",
            "名稱不能空白，也不能超過大約 20 個中文字。",
            "請輸入其他名稱。",
        ],
        Trouble::CodeInvalid => [
            "這不是配對碼",
            "配對碼一定是六位數字。",
            "請再看一次另一台電腦，輸入全部六位數字。",
        ],
        Trouble::IdInvalid => [
            "這不是 ID",
            "ID 有 64 個字元，只包含數字與字母 a 到 f。",
            "請從另一台電腦複製完整的 ID。",
        ],
        Trouble::CodeExpired => [
            "配對碼已經過期",
            "五分鐘內沒有人輸入這組配對碼。",
            "請取得新的配對碼，並在新的電腦上輸入。",
        ],
        Trouble::AddFailed => [
            "沒有加入裝置",
            "配對碼不正確，或是連線中斷。為了安全，配對碼已經失效。",
            "請取得新的配對碼，並在新的電腦上輸入。",
        ],
        Trouble::EntryGone => [
            "無法再次複製這個項目",
            "它已經不在最近複製的內容中。",
            "請選擇其他項目。",
        ],
        Trouble::ImageGone => [
            "無法取得這張圖片",
            "目前連線的裝置都無法傳送它。",
            "請再試一次，或開啟當初複製它的電腦。",
        ],
        Trouble::OldExtension => [
            "這台電腦還無法同步圖片",
            "目前使用的 GNOME 擴充套件來自舊版的 rclinc。文字的同步不受影響。",
            "請登出再重新登入。如果沒有改善，請安裝這個版本附帶的擴充套件。",
        ],
        Trouble::ExtensionLogin => [
            "需要重新登入，才能使用新的擴充套件",
            "新的 GNOME 擴充套件已經安裝好了，但 GNOME 只在登入時載入它。在那之前無法同步圖片，也可能漏掉部分文字。",
            "請先存檔，再登出並重新登入。",
        ],
        Trouble::ExtensionCovered => [
            "目前使用的是舊的擴充套件，不是新的",
            "你的家目錄裡還留著舊版 rclinc 的 GNOME 擴充套件，GNOME 會優先使用它。只重新登入不會改善。",
            "請移除舊的擴充套件。你的裝置與設定不受影響。",
        ],
        Trouble::ExtensionKept => [
            "目前使用的是舊的擴充套件，不是新的",
            "rclinc 不會移除它，因為它的資料夾是連結、不在你的家目錄裡，或是含有其他內容。技術細節會說明它的位置。",
            "請用「檔案」應用程式把那個資料夾移到別的地方，按 Ctrl+H 可以顯示隱藏的資料夾。完成後再檢查一次。",
        ],
        Trouble::ExtensionOff => [
            "GNOME 擴充套件還沒有啟用",
            "在這個桌面環境，rclinc 需要它才能知道你複製了什麼。",
            "請啟用它，不需要重新登入。",
        ],
        Trouble::ExtensionMissing => [
            "沒有安裝適用的 GNOME 擴充套件",
            "在這個桌面環境，rclinc 需要它才能知道你複製了什麼。Ubuntu 與 Debian 的安裝檔附帶這個擴充套件，AppImage 則沒有。",
            "在 Ubuntu 或 Debian 上，請下載安裝檔並開啟它，再登出並重新登入。",
        ],
        Trouble::ExtensionFails => [
            "GNOME 擴充套件無法運作",
            "它已經啟用，但 GNOME 沒有執行它，可能是它不適用於你的 GNOME 版本。",
            "請登出並重新登入，再檢查一次。如果沒有改善，可以把檢查的報告提供給他人協助判斷。",
        ],
        Trouble::ExtensionNotRemoved => [
            "無法移除舊的擴充套件",
            "系統不允許，或是在這段時間內有了變動。",
            "請再試一次。技術細節會說明系統的回應。",
        ],
        Trouble::ExtensionNotTurnedOn => [
            "無法啟用擴充套件",
            "GNOME 沒有接受，或是這個擴充套件有問題。",
            "請登出並重新登入，再試一次。",
        ],
        Trouble::LogoutFailed => [
            "沒有開始登出",
            "系統沒有回應，或是這台電腦不允許這樣登出。",
            "請先存檔，再開啟螢幕右上角的選單，從那裡登出。",
        ],
        Trouble::RequestFailed => [
            "沒有成功",
            "背景服務拒絕了這項操作，原因列在技術細節中。",
            "請再試一次。",
        ],
        Trouble::CheckFailed => [
            "無法完成檢查",
            "負責檢查的程式沒有正確回應。",
            "請再試一次。如果沒有改善，請重新安裝 rclinc。",
        ],
        Trouble::SettingsUnreadable => [
            "無法讀取設定",
            "設定檔中有錯誤，技術細節會說明位置。",
            "請修正檔案，或刪除它以恢復預設的設定。",
        ],
        Trouble::SettingsNotSaved => [
            "無法儲存設定",
            "系統不允許 rclinc 更改設定檔。",
            "請再試一次。技術細節會說明系統的回應。",
        ],
        Trouble::StartOverFailed => [
            "無法重新開始",
            "有些資料沒有刪除成功。",
            "請再試一次。技術細節會說明剩下什麼。",
        ],
        Trouble::NoBrowser => [
            "瀏覽器沒有開啟",
            "系統無法顯示下載頁。",
            "請自行在瀏覽器中開啟 github.com/vito-lin-dev/rclinc/releases/latest。",
        ],
        Trouble::StillOpen => [
            "另一個版本的 rclinc 還開著",
            "已經請它結束，好讓這個版本啟動，但它還在執行。",
            "請從它的圖示結束它，或重新啟動電腦，再開啟 rclinc。",
        ],
        Trouble::UpdateOffline => [
            "無法連到 GitHub",
            "可能沒有網路連線，或是連線受到阻擋。",
            "請稍後再試，或直接開啟下載頁。",
        ],
        Trouble::UpdateSlow => [
            "GitHub 沒有回應",
            "連線速度可能很慢，或是 GitHub 發生問題。",
            "請稍後再試，或直接開啟下載頁。",
        ],
        Trouble::UpdateLimit => [
            "GitHub 暫時不回應",
            "你的網路在過去一小時內送出太多請求。",
            "請一小時後再試，或直接開啟下載頁。",
        ],
        Trouble::UpdateNone => [
            "沒有可以比較的版本",
            "GitHub 上還沒有 rclinc 的正式版本。",
            "請稍後再試，或直接開啟下載頁。",
        ],
        Trouble::UpdateStrange => [
            "無法確定有沒有新版本",
            "GitHub 的回應與預期不同。",
            "請稍後再試，或直接開啟下載頁。",
        ],
    }
}
