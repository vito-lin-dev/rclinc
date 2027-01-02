# rclinc on Android

How the app is made, built and tested. What has only been seen in an emulator is marked as such.

## What it is made of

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

## Building it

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

### With 8 GB of memory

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

## Testing it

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

## Permissions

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
