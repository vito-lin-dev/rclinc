//! What is said in another way on a phone or a tablet: there, "this computer" is none, nobody
//! logs in, and the background service is a part of the app.

use super::{Text, Trouble};

/// A text for phones in English and in Chinese, if it differs from that for computers.
pub(super) fn text(text: Text) -> Option<[&'static str; 2]> {
    Some(match text {
        Text::ThisComputer => ["This device", "這台裝置"],
        Text::WelcomeWhat => [
            "Copy a text or an image on one device and paste it on another. rclinc shares what you copy between your own computers, phones and tablets.",
            "在一台裝置複製文字或圖片，就能在另一台貼上。rclinc 讓你自己的電腦、手機與平板共用複製的內容。",
        ],
        Text::NameTitle => ["Name this device", "為這台裝置取名"],
        Text::NameLabel => ["Name of this device", "這台裝置的名稱"],
        Text::KindHint => [
            "If you have set up rclinc on a computer already, connect this device to it.",
            "如果已經在電腦上設定過 rclinc，請把這台連接過去。",
        ],
        Text::JoinHow => [
            "On a device where rclinc is set up already, open \"Devices\" and choose \"Add a device\". Then enter the six digits shown there.",
            "在已經設定好 rclinc 的裝置上，開啟「裝置」並選「加入新裝置」，再把那裡顯示的六位數字輸入到這裡。",
        ],
        Text::JoinOther => [
            "The other device is in another network",
            "另一台裝置在不同的網路",
        ],
        Text::JoinOtherHow => [
            "The other device shows a long ID below the pairing code. Enter it here. The easiest way is to send it to yourself in a message.",
            "另一台裝置的配對碼下方有一串很長的 ID，請輸入到這裡。最簡單的方法是用訊息傳給自己再貼上。",
        ],
        Text::IdLabel => ["ID of the other device", "另一台裝置的 ID"],
        Text::AddHow => [
            "Open rclinc on the new device, choose \"No, connect to my other devices\", and enter this code:",
            "在新的裝置開啟 rclinc，選「不是，連接我的其他裝置」，然後輸入這組配對碼：",
        ],
        Text::AddOther => [
            "The new device is in another network",
            "新的裝置在不同的網路",
        ],
        Text::AddOtherHow => [
            "On the new device, also turn on the switch that says the other one is in another network, and enter this ID there:",
            "在新的裝置上，請另外開啟「在不同的網路」的開關，並輸入這個 ID：",
        ],
        Text::AddSetUp => [
            "If rclinc is set up on that device already, open \"Devices\" there and choose to connect it to your other devices.",
            "如果那台裝置已經設定過 rclinc，請在它的「裝置」頁選「把這台連接到我的其他裝置」。",
        ],
        Text::MoveStart => [
            "Connect this device to my other devices",
            "把這台連接到我的其他裝置",
        ],
        Text::MoveWhat => [
            "Only this device moves. It gets a new ID, and its recent copies are cleared. Its name and the settings stay.",
            "只有這台裝置會移過去。它會得到新的 ID，最近複製的內容會清除，名稱與設定會保留。",
        ],
        Text::MoveRemoved => [
            "The ID this device had has been removed and cannot be used again. It gets a new one, and its recent copies are cleared. Its name and the settings stay.",
            "這台裝置原本的 ID 已經被移除，不能再使用。它會得到新的 ID，最近複製的內容會清除，名稱與設定會保留。",
        ],
        Text::MoveOthers => [
            "These devices do not come along, and no longer share anything with this one:",
            "這些裝置不會跟著過去，之後也不再與這台裝置同步：",
        ],
        Text::MoveHint => [
            "If it is the other device that has no other devices, it is easier to do this there: choose \"Add a device\" here, and enter the code on that one.",
            "如果沒有連接其他裝置的是另一台，在那台做比較簡單：在這台選「加入新裝置」，再到那台輸入配對碼。",
        ],
        Text::MoveHow => [
            "On the device you want to connect to, open \"Devices\" and choose \"Add a device\". Then enter the six digits shown there.",
            "在要連接過去的那台裝置，開啟「裝置」並選「加入新裝置」，再把那裡顯示的六位數字輸入到這裡。",
        ],
        Text::MoveLeft => [
            "This device has left the devices it had, but is not connected to the others yet. Get a new code on the other device and try again.",
            "這台已經離開原本的裝置，但還沒有連接成功。請在另一台取得新的配對碼，再試一次。",
        ],
        Text::MoveFirst => ["Start with this device", "從這台裝置開始"],
        Text::StateReconnecting => ["rclinc is starting again", "rclinc 正在重新啟動"],
        Text::StateJoiningHint => [
            "The device that showed the code has to stay turned on for this.",
            "顯示配對碼的那台裝置需要保持開機。",
        ],
        Text::StateAloneHint => [
            "Add another device to share what you copy.",
            "加入另一台裝置，就能共用複製的內容。",
        ],
        Text::StateOnlySends => [
            "This device only sends. You can change that in the settings.",
            "這台裝置只傳送、不接收，可以在設定中更改。",
        ],
        Text::StateOnlyReceives => [
            "This device only receives. You can change that in the settings.",
            "這台裝置只接收、不傳送，可以在設定中更改。",
        ],
        Text::ClearNot => [
            "What is in the clipboard of each device at the moment stays there. It can still be pasted.",
            "各台裝置剪貼簿裡現在的內容不會清除，仍然可以貼上。",
        ],
        Text::EventThisAdded => [
            "This device is now one of your devices.",
            "這台手機或平板已經是你的裝置。",
        ],
        Text::EventThisRemoved => [
            "This device was removed by another one.",
            "這台裝置被另一台移除了。",
        ],
        Text::EventExhausted => [
            "This device cannot share anything any more. Start over on it.",
            "這台裝置無法再分享任何內容，請在這台裝置上重新開始。",
        ],
        Text::EventLargeImage => [
            "The image is too large. It stays on this device.",
            "圖片太大，沒有傳送。",
        ],
        Text::NoticeThisRemoved => ["This device was removed", "這台裝置被移除了"],
        Text::NoticeThisRemovedBody => [
            "Another of your devices removed this one. Nothing is shared any more.",
            "另一台裝置移除了這台裝置，之後不會再分享任何內容。",
        ],
        Text::CheckVersionGood => [
            "All parts of this app have the same version.",
            "這個應用程式的各個部分版本相同。",
        ],
        Text::CheckServiceGood => ["rclinc is running.", "rclinc 正在執行。"],
        Text::CheckServiceManual => [
            "rclinc is running, but something is wrong with it. The details say more.",
            "rclinc 正在執行，但有些問題，技術細節會說明。",
        ],
        Text::CheckServiceBad => [
            "rclinc is not running. Start it on the page \"Recent\".",
            "rclinc 沒有執行。請在「最近複製」頁面啟動它。",
        ],
        Text::CheckKeyGood => [
            "The secret key of this device is protected.",
            "這台裝置的金鑰受到保護。",
        ],
        Text::CheckKeyBad => [
            "Something is wrong with the secret key of this device. Start over on it.",
            "這台裝置的金鑰有問題，請在這台裝置上重新開始。",
        ],
        Text::CheckControlGood => [
            "No other app can control rclinc.",
            "沒有其他應用程式能控制 rclinc。",
        ],
        Text::CheckSettingsBad => [
            "The settings have a mistake or are not in use yet. End rclinc and open it again. If that does not help, look at the details.",
            "設定有錯誤，或是還沒有生效。請結束 rclinc 再重新開啟；如果沒有改善，請看技術細節。",
        ],
        Text::CheckNetworkGood => [
            "This device is connected to a network.",
            "這台裝置已經連上網路。",
        ],
        Text::CheckNetworkBad => [
            "This device has no network, or the relay server cannot be reached. Devices in the same network may still find each other.",
            "這台裝置沒有網路，或是連不上中繼伺服器。同一個網路的裝置可能仍然找得到彼此。",
        ],
        Text::CheckLookupGood => [
            "Your devices can find this one from other networks.",
            "你的裝置可以從其他網路找到這台。",
        ],
        Text::CheckLookupOff => [
            "Finding this device from other networks is turned off.",
            "從其他網路尋找這台裝置的功能已經關閉。",
        ],
        Text::CheckLookupUnknown => [
            "It is not known yet whether devices in other networks can find this one. Check again in a moment.",
            "還不知道其他網路的裝置能不能找到這台，請稍後再檢查一次。",
        ],
        Text::CheckLookupBad => [
            "Devices in other networks may not find this one. If all your devices are in one network, turn on \"Only use the local network\" in the settings.",
            "其他網路的裝置可能找不到這台。如果你的裝置都在同一個網路，可以在設定中開啟「只在區域網路使用」。",
        ],
        Text::CheckClockGood => ["This device can go on sharing.", "這台裝置可以繼續分享。"],
        Text::CheckClockBad => [
            "This device cannot share much longer. Start over on it.",
            "這台裝置即將無法分享，請在這台裝置上重新開始。",
        ],
        Text::SettingsDirection => ["What this device shares", "這台裝置的分享方式"],
        Text::SettingsRestart => [
            "Changes of the last four settings interrupt the connection for a moment.",
            "更改最後四項設定時，連線會短暫中斷。",
        ],
        Text::StartOver => ["Start over on this device", "在這台裝置上重新開始"],
        Text::StartOverHint => [
            "Sets this device up again as if rclinc were new here. If you only want to connect it to other devices, open \"Devices\" and choose \"Connect this device to my other devices\".",
            "這台裝置會像剛安裝時一樣重新設定。如果只是要連接其他裝置，請在「裝置」頁選「把這台連接到我的其他裝置」。",
        ],
        Text::StartOverTitle => ["Start over on this device?", "要在這台裝置上重新開始嗎？"],
        Text::StartOverWhat => [
            "This device gets a new ID and has to be connected to your other devices again. Its recent copies are cleared. Your other devices and the settings stay as they are.",
            "這台裝置會得到新的 ID，必須重新連接你的裝置，它最近複製的內容也會清除。你的其他裝置與設定都不受影響。",
        ],
        Text::StartOverOld => [
            "Your other devices will still list this one as {device}. Remove it there.",
            "其他裝置仍然會列出這台（{device}），請在那裡移除它。",
        ],
        Text::SettingsUpdatesHint => [
            "Contacts github.com at most once a day. GitHub sees the IP address of this device. Nothing about you or your devices is sent.",
            "每天最多連到 github.com 一次。GitHub 會看到這台裝置的 IP 位址，但不會送出任何關於你或裝置的資料。",
        ],
        Text::UpdateHow => [
            "Download the file and open it to install the new version over this one. Your devices and settings stay as they are.",
            "下載檔案並開啟它，就會直接更新這個版本。你的裝置與設定都會保留。",
        ],
        Text::FixStart => ["Start rclinc", "啟動 rclinc"],
        Text::FixRestart => ["Restart rclinc", "重新啟動 rclinc"],
        _ => return None,
    })
}

/// The same for what went wrong.
pub(super) fn trouble(trouble: Trouble) -> Option<[[&'static str; 3]; 2]> {
    Some(match trouble {
        Trouble::ServiceStopped => [
            [
                "rclinc is not running",
                "The part that talks to your other devices has ended. Nothing is shared without it.",
                "Start it again.",
            ],
            [
                "rclinc 沒有執行",
                "負責與其他裝置連線的部分已經結束。沒有它就無法分享任何內容。",
                "請重新啟動它。",
            ],
        ],
        Trouble::ServiceFailed => [
            [
                "rclinc does not start",
                "The technical details may tell the reason.",
                "Try again. If that does not help, restart the device.",
            ],
            [
                "rclinc 無法啟動",
                "原因可能列在技術細節中。",
                "請再試一次。如果沒有改善，請重新啟動這台裝置。",
            ],
        ],
        Trouble::Removed => [
            [
                "This device has been removed",
                "Another of your devices removed it, so nothing is shared any more.",
                "If you want to use it again, connect it to your other devices, or start over on it.",
            ],
            [
                "這台裝置已被移除",
                "你的另一台裝置移除了它，所以不會再分享任何內容。",
                "如果要再次使用，請把它連接到你的其他裝置，或在這台裝置上重新開始。",
            ],
        ],
        Trouble::Clipboard => [
            [
                "rclinc cannot use the clipboard properly",
                "The system did not accept what arrived from your other devices.",
                "Choose the entry below to copy it again, or find out what is wrong.",
            ],
            [
                "rclinc 無法正常使用剪貼簿",
                "系統沒有接受從其他裝置收到的內容。",
                "請點選下方的項目再次複製，或找出原因。",
            ],
        ],
        Trouble::Exhausted => [
            [
                "This device cannot share anything any more",
                "An internal counter has reached its end, which does not happen by itself.",
                "Start over on this device.",
            ],
            [
                "這台裝置無法再分享任何內容",
                "內部的計數器已經用盡，正常使用不會發生這種情況。",
                "請在這台裝置上重新開始。",
            ],
        ],
        Trouble::NobodyFound => [
            [
                "No other device was found",
                "There is no other device with rclinc in this network, or a firewall hides it.",
                "Look whether rclinc is open on the other device. If it is in another network, enter its ID.",
            ],
            [
                "找不到其他裝置",
                "這個網路中沒有其他使用 rclinc 的裝置，或是被防火牆擋住。",
                "請確認另一台裝置已經開啟 rclinc。如果它在不同的網路，請輸入它的 ID。",
            ],
        ],
        Trouble::NobodyReachable => [
            [
                "The other device was found, but does not answer",
                "A firewall on the other device may be in the way.",
                "Allow rclinc in the settings of its firewall, then try again.",
            ],
            [
                "找到了另一台裝置，但無法連線",
                "另一台裝置的防火牆可能擋住了連線。",
                "請在它的防火牆設定中允許 rclinc，再試一次。",
            ],
        ],
        Trouble::SearchOff => [
            [
                "rclinc cannot look for the other device",
                "Searching in the local network is turned off or did not start.",
                "Enter the ID of the other device.",
            ],
            [
                "無法尋找另一台裝置",
                "在區域網路尋找裝置的功能已經關閉，或是沒有成功啟動。",
                "請輸入另一台裝置的 ID。",
            ],
        ],
        Trouble::Unreachable => [
            [
                "The device with this ID does not answer",
                "It may be turned off or offline, or the ID is not right.",
                "Compare the ID and look whether the other device is connected to the internet. Then try again.",
            ],
            [
                "這個 ID 的裝置沒有回應",
                "它可能沒有開機、沒有連上網路，或是 ID 不正確。",
                "請核對 ID，並確認另一台裝置已經連上網際網路，再試一次。",
            ],
        ],
        Trouble::WrongCode => [
            [
                "The pairing code was wrong",
                "The digits do not match those on the other device. For your safety, the code is no longer valid.",
                "Get a new code on the other device and enter it here.",
            ],
            [
                "配對碼不正確",
                "輸入的數字與另一台裝置上的不同。為了安全，那組配對碼已經失效。",
                "請在另一台裝置取得新的配對碼，再輸入到這裡。",
            ],
        ],
        Trouble::Interrupted => [
            [
                "The connection broke off",
                "The other device was disconnected before both were done.",
                "Get a new code on the other device and try again.",
            ],
            [
                "連線中斷了",
                "完成之前，與另一台裝置的連線就中斷了。",
                "請在另一台裝置取得新的配對碼，再試一次。",
            ],
        ],
        Trouble::Refused => [
            [
                "The other devices do not accept this one",
                "It was removed from them before.",
                "Start over on this device, then connect it again.",
            ],
            [
                "其他裝置不接受這台裝置",
                "它之前已經從那些裝置中移除。",
                "請在這台裝置上重新開始，再重新連接。",
            ],
        ],
        Trouble::JoinImpossible => [
            [
                "This device cannot be connected now",
                "It may belong to other devices already, or the last attempt is not over yet.",
                "Wait a minute and try again.",
            ],
            [
                "目前無法連接這台裝置",
                "它可能已經屬於其他裝置，或是上一次的嘗試還沒有結束。",
                "請等一分鐘後再試一次。",
            ],
        ],
        Trouble::CodeInvalid => [
            [
                "This is not a pairing code",
                "A pairing code has exactly six digits.",
                "Look at the other device again and enter all six digits.",
            ],
            [
                "這不是配對碼",
                "配對碼一定是六位數字。",
                "請再看一次另一台裝置，輸入全部六位數字。",
            ],
        ],
        Trouble::IdInvalid => [
            [
                "This is not an ID",
                "An ID has 64 characters, only digits and the letters a to f.",
                "Copy the whole ID from the other device.",
            ],
            [
                "這不是 ID",
                "ID 有 64 個字元，只包含數字與字母 a 到 f。",
                "請從另一台裝置複製完整的 ID。",
            ],
        ],
        Trouble::CodeExpired => [
            [
                "The pairing code has expired",
                "Nobody entered it within five minutes.",
                "Get a new code and enter it on the new device.",
            ],
            [
                "配對碼已經過期",
                "五分鐘內沒有人輸入這組配對碼。",
                "請取得新的配對碼，並在新的裝置上輸入。",
            ],
        ],
        Trouble::AddFailed => [
            [
                "No device was added",
                "The code was wrong, or the connection broke off. For your safety, the code is no longer valid.",
                "Get a new code and enter it on the new device.",
            ],
            [
                "沒有加入裝置",
                "配對碼不正確，或是連線中斷。為了安全，配對碼已經失效。",
                "請取得新的配對碼，並在新的裝置上輸入。",
            ],
        ],
        Trouble::ImageGone => [
            [
                "The image could not be fetched",
                "None of the devices that are connected now could send it.",
                "Try again, or turn on the device where it was copied.",
            ],
            [
                "無法取得這張圖片",
                "目前連線的裝置都無法傳送它。",
                "請再試一次，或開啟當初複製它的裝置。",
            ],
        ],
        Trouble::RequestFailed => [
            [
                "This did not work",
                "rclinc refused it. The technical details tell the reason.",
                "Try again.",
            ],
            [
                "沒有成功",
                "rclinc 拒絕了這項操作，原因列在技術細節中。",
                "請再試一次。",
            ],
        ],
        _ => return None,
    })
}
