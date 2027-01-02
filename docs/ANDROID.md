# rclinc on Android

For phones and tablets with Android 10 or later. **This is new in 0.3.0, and so far it has only run in
emulators, never on a real device.** What this page says about the behaviour of Android comes from its
documents or from the emulator, and says so where it matters.

- [Installing](#installing)
- [Connecting it with your other devices](#connecting-it-with-your-other-devices)
- [Sending](#sending) and [Receiving](#receiving)
- [What does not work, and why](#what-does-not-work-and-why)
- [Staying connected, and the battery](#staying-connected-and-the-battery)
- [Permissions](#permissions)
- [If something does not work](#if-something-does-not-work)
- [For developers](#for-developers)

## Installing

rclinc is not in Google Play. You need a phone or tablet with Android 10 or later and a 64-bit processor, which
nearly all of them have.

1. On the phone, open the [newest release](https://github.com/vito-lin-dev/rclinc/releases/latest) in the browser.
   If there is a file called `rclinc-….apk`, download it. A release without one has no app for Android.
2. Open the downloaded file.
3. Android says that your browser may not install apps. Choose **Settings** in that message, allow it for this
   source, and go back. You can take that back afterwards.
4. Choose **Install**. Play Protect, the scanner of Google, may warn that it does not know the app. The wording
   differs from phone to phone.

To update, do the same with the newer file. Your devices and settings stay. Android refuses a file that was signed
with another key; in that case, it is not from us.

If you had the **build for tests** before, remove it first: it is signed with another key. Removing it also removes the
identity of the phone, so you have to connect it again, and remove the old one on the page **Devices** of a
computer.

### When Android refuses to install it

Google wants to know who makes an app, also outside of Google Play. Devices with Google services that run Android
8 or later check whether the developer is registered. According to
[Google](https://developer.android.com/developer-verification), this started on 30 September 2026 in Brazil,
Indonesia, Singapore and Thailand, and the rest of the world follows in 2027. **rclinc is not registered.**

Apps that are not registered can still be installed, after something that you only have to do once. Google
[describes](https://developer.android.com/developer-verification/guides/faq) it like this: turn on the developer
mode, confirm that nobody is telling you to do this, restart the phone and unlock it, wait one day, and confirm again
with your fingerprint or PIN. After that, such apps can be installed for seven days or without a limit, and
Android still warns each time. We have not tried this.

## Connecting it with your other devices

1. On a computer that has rclinc 0.3.0, open **Devices** and choose **Add a device**. It shows a QR code.
2. Open rclinc on the phone, give the phone a name, and choose that you have other devices already.
3. Choose **Scan the QR code**. Android asks whether rclinc may use the camera.
4. The phone shows the ID of the device it has found. Compare the beginning with the one on the computer and agree.

Only the scanner inside rclinc reads this code. The camera app of the phone shows a text that does nothing.

Without a camera, enter the six digits instead. If both devices are in different networks, also enter the ID. A
computer with an older version of rclinc shows no QR code, but the digits and the ID work with all versions since
0.1.1.

The QR code contains the addresses of the computer, so this does not depend on finding devices in the network. Both
only have to be in the same network, or both have to reach the internet.

Android 17 asks whether rclinc may reach devices in your network. Without that, your devices meet over the
internet. *Only tried in the emulator.*

## Sending

**Android lets no app notice what you copy in other apps** (since
[Android 10](https://developer.android.com/about/versions/10/privacy/changes)). So you say what to send:

| How | When it is useful |
| --- | --- |
| **Share**: choose *Share* in any app, and then *Send to my devices* | texts, links and images, without copying them first |
| **Selected text**: select a text, and choose *Send to my devices* in the menu that appears. It may be behind the three dots | a part of a page or a message |
| **Tile**: pull down the quick settings and tap *Send clipboard*. Add the tile once with the pencil there | what you have just copied, from anywhere |
| **In rclinc**: open it and tap *Send clipboard* | the same |

A small window says whether it has arrived at your other devices, and closes by itself. If no device is connected, the
copy stays in rclinc and is sent as soon as one is. It is only in memory, so it is lost if Android closes rclinc
before.

With the setting **Send when opening rclinc**, opening the app is enough. This is off at first.

Android shows a short message when rclinc reads the clipboard. That only happens when you ask for it in one of these
ways. What other apps mark as private, such as passwords, is not sent from the clipboard.

## Receiving

| Where rclinc is | What happens with a new copy from another device |
| --- | --- |
| in front | It is in the clipboard at once |
| in the background, *Stay connected* is off | The newest one is in the clipboard as soon as you open rclinc |
| in the background, *Stay connected* is on | It is in the clipboard at once, if the phone allows that. If not, a notification appears: tap it, and then paste |

Whether a phone lets an app write to the clipboard from the background is not in the documents of Android. rclinc
finds out by itself: when you open it again, it looks whether its last copy is there. The page **Check** shows what
it has found.

Images work like texts, with these differences:

- Photos are converted, and can become larger than the 16 MB that rclinc can share. Then it asks whether to send a
  smaller copy.
- In networks that may cost money, an image waits until you tap it. The setting **Get images over mobile data**
  changes that.
- An image in the clipboard is gone as soon as Android closes rclinc. rclinc never writes images to the storage,
  so there is nothing left to paste. Tap the image in rclinc to get it again.

## What does not work, and why

| What | Why |
| --- | --- |
| Copying on the phone and pasting on the computer, without anything in between | Android hides the clipboard from apps that are not in front. Only keyboards may see it. A keyboard could read everything you type, so rclinc is none, and it does not use the services for people with disabilities or windows above other apps for that either |
| Receiving while rclinc is closed | There is no server that could wake up the phone. The copy comes when you open rclinc |
| Starting by itself after restarting the phone | You would have a notification all the time without having asked for it. Open rclinc once |
| Copying files | Like on computers, rclinc only shares texts and images |
| Scanning the QR code with another app | Any app could then open rclinc with a code of its own |

## Staying connected, and the battery

With **Stay connected** in the settings, rclinc keeps its connections while you use other apps. Android shows a
notification for that all the time; its button **Stop** ends it. It is off at first, because it needs power. How much has
not been measured on a real phone.

Android saves power on its own while the phone lies still with the screen off: it then
[cuts off the network](https://developer.android.com/training/monitoring-device-state/doze-standby) of apps most of the
time. Copies arrive late then, or when you pick up the phone. rclinc does not ask you to turn that off.

If the connection ends all the same, open the settings of Android for rclinc, choose **Battery** (or *App battery
usage*), and allow use in the background.

### Phones from ASUS

They have a switch of their own. This is what ASUS says; whether rclinc needs it, for example on a Zenfone 9, is
**not confirmed**:

- Open the settings of the phone, choose **Battery**, then **Auto-start Manager**, and allow rclinc
  ([ASUS](https://www.asus.com/support/faq/1054036/)). In Traditional Chinese, it is 「電池」 and 「自啟動管理」.
  ASUS says that denying it can delay the notifications of an app.
- In **Battery**, there may also be **Detect battery-draining apps** (「偵測異常耗電的應用程式」), with a second switch
  that stops such apps automatically ([ASUS, in Chinese](https://www.asus.com/TW/support/FAQ/1041329)). If rclinc
  stops now and then, turn off the second one.

The names may differ with the version of the system. The page **Check** of rclinc says the same if *Stay connected* is
on.

## Permissions

| Android asks about | When | If you refuse |
| --- | --- | --- |
| Camera | When you tap *Scan the QR code* | Enter the six digits instead |
| Devices in your network (Android 17) | While connecting the first devices. The page explains it before | Your devices meet over the internet. Without internet, they do not |
| Notifications (Android 13) | When you turn on *Stay connected* | It works, but you do not see that it does, and there is no notification for copies that the phone does not accept |

The others are given without a question, and none of them lets rclinc see what you do in other apps. All of them are
in the [list for developers](#what-the-app-may-do).

## If something does not work

Open **Check** in rclinc and tap **Check now**. It looks at the network, the search for devices, the camera, the clipboard
in the background and more, and says for each what to do. The report at the end of the page contains no names, no
addresses and nothing that you have copied. You can copy it and pass it on.

| Problem | What to do |
| --- | --- |
| The phone does not find the computer after scanning | Is rclinc running on the computer, and are both in the same network or online? Guest networks often keep devices apart. Get a new code: each is valid for five minutes and for one device |
| It was connected, and after opening rclinc again it is not | The phone looks for the computer in the network and over the internet, and some networks block the first. With internet on both sides, wait a minute |
| Nothing arrives in the background | See [Staying connected](#staying-connected-and-the-battery) |
| *The secret key of this device is lost* | The system has lost what protects it, for example after moving to another phone. Start over, and remove the old one on a computer |
| The screen stays black in a screenshot | That is on purpose: the window shows what you have copied |

Two devices that were connected with a QR code in a network **without internet** find each other again only if the
network lets them search for each other. rclinc does not keep the address from the code.

## Removing it

Uninstall the app, and remove the phone on the page **Devices** of a computer. Uninstalling deletes the identity of the
phone. It is not in backups either, so a new phone has to be connected like any other new device.

## For developers

### What it is made of

- `crates/rclinc-mobile` is the app. The node of `crates/rclinc-node` runs inside its process (D86), and the
  pages are the same as on computers: `crates/rclinc-ui-model` decides what they show,
  `crates/rclinc-gui/ui` shows it, and `crates/rclinc-shell` connects the two.
- `crates/rclinc-mobile/gen/android` is the project for Android. `cargo tauri android init` has made it, and
  it has been changed since, so do not run that again.
- What only the system can do is written in Kotlin in
  `gen/android/app/src/main/java/io/github/vito_lin_dev/rclinc`. Rust calls it through the trait `System` in
  `src/system.rs`. Tests on a computer use a stand-in for it.
- The application ID is `io.github.vito_lin_dev.rclinc`, and it never changes (D90).
- Android 10 (API 29) is the oldest version that can install it. It is built for API 37.

### Building it

Install, for example with the SDK manager of Android Studio:

- the platform `android-37.0`, the build tools `36.0.0` and the NDK `30.0.16248370`,
- a JDK 17,
- the targets of Rust: `rustup target add aarch64-linux-android x86_64-linux-android`,
- the tool of Tauri: `cargo install tauri-cli --version 2.13.1 --locked`.

Gradle installs the platform `android-36` itself, because a part of Tauri is built for it. npm is not needed.

```bash
export ANDROID_HOME="$HOME/Library/Android/sdk"
export NDK_HOME="$ANDROID_HOME/ndk/30.0.16248370"
export JAVA_HOME="$(/usr/libexec/java_home -v 17)"
scripts/check-android.sh aarch64
```

This builds the APK for tests, runs the lints of Kotlin, Android and Rust, and the unit tests in Kotlin.
Without an argument, the APK also has the part for emulators on x86-64. It is at
`crates/rclinc-mobile/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk`.

Nobody needs any of this to build or test rclinc for computers.

#### With 8 GB of memory

- Gradle is limited in `gen/android/gradle.properties`: 1.5 GB, two workers, no second process for Kotlin, and
  nothing that stays in the background.
- Limit Rust as well. Each compiler can take more than 1 GB:

  ```bash
  export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
  ```

- Build for one kind of processor only, as above. The first build takes about a quarter of an hour, and
  the directory `crates/rclinc-gui/target` then has about 4 GB.
- Close Android Studio and every emulator before. Do not build anything else at the same time.
- Leave the tests in the emulator to the CI.

### Testing it

| What | Where | How |
| --- | --- | --- |
| Everything in Rust but the connection with Kotlin | any computer | `cargo test` in `crates/rclinc-mobile` |
| The functions in Kotlin that need no phone | any computer | `scripts/check-android.sh` |
| The app in Android 14, 15 and 17 | the CI, or an emulator | `scripts/emulator.sh 34 scripts/test-android.sh` |

`scripts/emulator.sh` starts an emulator of its own without a window, called `rclinc-test`, runs the command
and ends it. Every command for it names its serial number, so a phone that is connected is left alone. It
downloads the image of the system if there is none, which is about 1.5 GB.

The app can test itself: started with the extra `self_test`, it carries out the test with that name, writes
the result to the log of the system and ends. Only builds for tests can do that. `src/trial.rs` has these
tests.

### What the app may do

Each one in the manifest has a reason:

| Permission | Reason |
| --- | --- |
| `INTERNET` | talking to the other devices |
| `ACCESS_NETWORK_STATE` | noticing another network, to connect again at once and to use its servers for names |
| `CHANGE_WIFI_MULTICAST_STATE` | hearing other devices in the same network, while the app is in front |
| `ACCESS_LOCAL_NETWORK` | talking to them. Android 17 asks the user. Without it, devices still meet over the internet |
| `CAMERA` | scanning a QR code for pairing. The user is asked when pressing the button for that |
| `FOREGROUND_SERVICE` | staying connected while another app is in front. Only if the user turns that on |
| `FOREGROUND_SERVICE_CONNECTED_DEVICE` | the same: says what kind of work this is |
| `POST_NOTIFICATIONS` | showing that the phone stays connected, and telling about new and removed devices. Android 13 asks the user |
