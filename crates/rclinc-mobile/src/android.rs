//! The connection with the part in Kotlin.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock, PoisonError},
};

use jni::{
    Env, JValue, JavaVM, jni_sig, jni_str, native_method,
    objects::{Global, JByteArray, JObject, JString},
    strings::JNIStr,
    sys::jlong,
};
use rclinc_clipboard::CopiedImage;
use rclinc_core::ImageData;
use rclinc_shell::SelfTest;
use rclinc_ui_model::{Action, Fields, Input, LargeImages, Notice, Permit, Platform, Receipt};
use rclinc_update::Checker;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tauri::{AppHandle, RunEvent, WebviewWindowBuilder, Wry};

use zeroize::Zeroizing;

use crate::{
    About, App, Facts, Glance, System, Test, Unreadable, WINDOW, build,
    scanner::{self, Picture},
    send::{Content, Parcel},
};

/// Starts with the process and ends with it.
static APP: OnceLock<App> = OnceLock::new();

/// Which self-test the activity was started for.
static SELF_TEST: Mutex<Option<String>> = Mutex::new(None);

/// `Phone.kt`.
struct Phone(Global<JObject<'static>>);

impl Phone {
    /// Calls a method that gets texts. It returns nothing, or what has gone wrong.
    fn call(&self, method: &JNIStr, texts: &[&str]) -> Result<(), String> {
        let call = |env: &mut Env<'_>| {
            let texts: Result<Vec<_>, _> = texts.iter().map(|text| env.new_string(text)).collect();
            let texts = texts?;
            let values: Vec<_> = texts.iter().map(|text| JValue::Object(text)).collect();
            let problem = match values.len() {
                0 => env.call_method(&self.0, method, jni_sig!(() -> JString), &values),
                1 => env.call_method(&self.0, method, jni_sig!((a: JString) -> JString), &values),
                2 => {
                    let signature = jni_sig!((a: JString, b: JString) -> JString);
                    env.call_method(&self.0, method, signature, &values)
                }
                _ => {
                    let signature = jni_sig!((a: JString, b: JString, c: JString) -> JString);
                    env.call_method(&self.0, method, signature, &values)
                }
            };
            let problem = env.cast_local::<JString>(problem?.l()?)?;
            let problem = (!problem.is_null()).then(|| problem.try_to_string(env));
            problem.transpose()
        };
        let problem = JavaVM::singleton().and_then(|vm| vm.attach_current_thread(call));
        match problem {
            Ok(None) => Ok(()),
            Ok(Some(problem)) => Err(problem),
            Err(error) => Err(error.to_string()),
        }
    }
}

impl Phone {
    /// Calls a method that describes something.
    fn ask_for<T: DeserializeOwned>(&self, method: &JNIStr) -> Result<T, String> {
        let call = |env: &mut Env<'_>| {
            let answer = env.call_method(&self.0, method, jni_sig!(() -> JString), &[]);
            env.cast_local::<JString>(answer?.l()?)?.try_to_string(env)
        };
        let answer = JavaVM::singleton().and_then(|vm| vm.attach_current_thread(call));
        let answer = answer.map_err(|error| error.to_string())?;
        // The message of this error would quote what it cannot read (S34).
        serde_json::from_str(&answer).map_err(|_| "the answer makes no sense".to_owned())
    }

    /// Calls a method that turns bytes into others. The first one of the answer says whether that
    /// has worked, and the rest is the result or the reason.
    fn convert(&self, method: &JNIStr, bytes: &[u8]) -> Result<Zeroizing<Vec<u8>>, Unreadable> {
        let call = |env: &mut Env<'_>| {
            let bytes = env.byte_array_from_slice(bytes)?;
            let signature = jni_sig!((bytes: jbyte[]) -> jbyte[]);
            let answer = env.call_method(&self.0, method, signature, &[(&bytes).into()])?;
            let answer = env.cast_local::<JByteArray>(answer.l()?)?;
            env.convert_byte_array(answer).map(Zeroizing::new)
        };
        let answer = JavaVM::singleton().and_then(|vm| vm.attach_current_thread(call));
        let answer = answer.map_err(|error| Unreadable::Failed(error.to_string()))?;
        let reason = |text| String::from_utf8_lossy(text).into_owned();
        match answer.split_first() {
            Some((b'+', result)) => Ok(Zeroizing::new(result.to_vec())),
            Some((b'!', text)) => Err(Unreadable::Lost(reason(text))),
            Some((_, text)) => Err(Unreadable::Failed(reason(text))),
            None => Err(Unreadable::Failed("no answer".to_owned())),
        }
    }
}

impl System for Phone {
    fn seal(&self, key: &[u8]) -> Result<Vec<u8>, String> {
        match self.convert(jni_str!("seal"), key) {
            Ok(sealed) => Ok(sealed.to_vec()),
            Err(Unreadable::Lost(reason) | Unreadable::Failed(reason)) => Err(reason),
        }
    }

    fn unseal(&self, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, Unreadable> {
        self.convert(jni_str!("unseal"), sealed)
    }

    fn facts(&self) -> Facts {
        self.ask_for(jni_str!("facts")).unwrap_or_else(|problem| {
            tracing::error!("the system does not say how things are: {problem}");
            Facts::default()
        })
    }

    fn glance(&self) -> Glance {
        self.ask_for(jni_str!("glance")).unwrap_or_else(|problem| {
            tracing::error!("the system does not say how the clipboard is: {problem}");
            Glance::default()
        })
    }

    fn read_clipboard(&self) -> Result<Parcel, String> {
        self.ask_for::<Given>(jni_str!("readClipboard"))
            .map(Parcel::from)
    }

    fn offer(&self, notice: &Notice) -> Result<(), String> {
        self.call(
            jni_str!("offer"),
            &[&notice.title, &notice.body, &notice.button],
        )
    }

    fn withdraw(&self) {
        if let Err(problem) = self.call(jni_str!("withdraw"), &[]) {
            tracing::warn!("a notification stays: {problem}");
        }
    }

    fn keep(&self, notice: Option<&Notice>) -> Result<(), String> {
        match notice {
            Some(it) => self.call(jni_str!("keep"), &[&it.title, &it.body, &it.button]),
            None => self.call(jni_str!("letGo"), &[]),
        }
    }

    fn ask(&self, permit: Permit) -> Result<(), String> {
        self.call(
            jni_str!("ask"),
            &[match permit {
                Permit::LocalNetwork => "local_network",
                Permit::Camera => "camera",
                Permit::Notifications => "notifications",
            }],
        )
    }

    fn scan(&self, hint: &str, cancel: &str) -> Result<(), String> {
        self.call(jni_str!("scan"), &[hint, cancel])
    }

    fn open_settings(&self) -> Result<(), String> {
        self.call(jni_str!("openSettings"), &[])
    }

    fn write_image(&self, png: &[u8], mark: &str) -> Result<(), String> {
        let call = |env: &mut Env<'_>| {
            let (png, mark) = (env.byte_array_from_slice(png)?, env.new_string(mark)?);
            let signature = jni_sig!((png: jbyte[], mark: JString) -> JString);
            let values = [(&png).into(), (&mark).into()];
            let problem = env.call_method(&self.0, jni_str!("writeImage"), signature, &values);
            let problem = env.cast_local::<JString>(problem?.l()?)?;
            let problem = (!problem.is_null()).then(|| problem.try_to_string(env));
            problem.transpose()
        };
        let problem = JavaVM::singleton().and_then(|vm| vm.attach_current_thread(call));
        match problem.map_err(|error| error.to_string())? {
            Some(problem) => Err(problem),
            None => Ok(()),
        }
    }

    fn open_sender(&self) -> Result<(), String> {
        self.call(jni_str!("openSender"), &[])
    }

    fn write_text(&self, text: &str, mark: &str) -> Result<(), String> {
        self.call(jni_str!("writeText"), &[text, mark])
    }

    fn notify(&self, title: &str, body: &str) -> Result<(), String> {
        self.call(jni_str!("showNotice"), &[title, body])
    }

    fn open_downloads(&self) -> Result<(), String> {
        self.call(jni_str!("openDownloads"), &[])
    }

    fn log(&self, line: &str) {
        // There is no other place to report a problem to.
        let _ = self.call(jni_str!("log"), &[line]);
    }
}

/// What `parcel` in `Clipboard.kt` has made.
#[derive(Deserialize)]
struct Given {
    text: Option<String>,
    /// Nothing, "too_large", "canceled" or "other" if there is something else.
    other: Option<String>,
    is_private: bool,
    copied: Option<u64>,
}

impl From<Given> for Parcel {
    fn from(given: Given) -> Self {
        Self {
            content: match (given.text, given.other.as_deref()) {
                (Some(text), _) => Content::Text(text),
                (None, None) => Content::Nothing,
                (None, Some("too_large")) => Content::TooLarge,
                (None, Some("canceled")) => Content::Canceled,
                (None, Some(_)) => Content::Other,
            },
            is_private: given.is_private,
            copied: given.copied,
        }
    }
}

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn start(phone: JObject, directory: JString, device: JString, locale: JString, tablet: jboolean) -> JString,
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn self_test(name: JString),
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn changed(),
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn read(picture: jbyte[], width: jint, height: jint, stride: jint) -> JString,
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn scanned(text: JString),
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn not_scanned(reason: JString),
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn send(parcel: JString) -> JString,
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn send_image(png: jbyte[], copied: jlong) -> JString,
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn fits(png: jbyte[]) -> jboolean,
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn refusal(is_private: jboolean) -> JString,
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn large_images() -> JString,
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn about_large_image() -> JString,
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn remember_large_images(shrink: jboolean),
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn copy_arrived() -> JString,
};

const _: jni::NativeMethod = native_method! {
    java_type = "io.github.vito_lin_dev.rclinc.Native",
    extern fn let_go(),
};

/// See [`App::send`].
fn send<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    parcel: JString<'local>,
) -> jni::errors::Result<JString<'local>> {
    let parcel = serde_json::from_str::<Given>(&parcel.try_to_string(env)?);
    let receipt = match (APP.get(), parcel) {
        (Some(app), Ok(parcel)) => app.send(parcel.into()),
        // Neither happens: the app starts before any window, and Kotlin has made the other one.
        _ => Receipt::default(),
    };
    json(env, &receipt)
}

/// Sends a PNG file that [`fits`]. `copied` is when it was copied, or 0 if it is not from the
/// clipboard.
fn send_image<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    png: JByteArray<'local>,
    copied: jlong,
) -> jni::errors::Result<JString<'local>> {
    let parcel = Parcel {
        content: Content::Image(env.convert_byte_array(png)?),
        // That was asked before the image was read.
        is_private: false,
        copied: u64::try_from(copied).ok().filter(|time| *time > 0),
    };
    let receipt = APP.get().map(|app| app.send(parcel)).unwrap_or_default();
    json(env, &receipt)
}

/// Whether rclinc can share this PNG file as it is.
fn fits<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    png: JByteArray<'local>,
) -> jni::errors::Result<bool> {
    let png = ImageData::new(env.convert_byte_array(png)?);
    Ok(matches!(
        CopiedImage::from_png(png),
        Some(CopiedImage::Read { .. })
    ))
}

/// See [`App::refusal`]. Returns null if there is no reason.
fn refusal<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    is_private: bool,
) -> jni::errors::Result<JString<'local>> {
    match APP.get().and_then(|app| app.refusal(is_private)) {
        Some(receipt) => json(env, &receipt),
        None => Ok(JString::null()),
    }
}

/// "ask", "shrink" or "refuse".
fn large_images<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
) -> jni::errors::Result<JString<'local>> {
    let choice = APP.get().map(App::large_images).unwrap_or_default();
    env.new_string(choice.name())
}

/// See [`App::about_large_image`].
fn about_large_image<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
) -> jni::errors::Result<JString<'local>> {
    json(env, &APP.get().map(App::about_large_image))
}

/// The user does not want to be asked again.
fn remember_large_images<'local>(
    _env: &mut Env<'local>,
    _this: JObject<'local>,
    shrink: bool,
) -> jni::errors::Result<()> {
    let choice = match shrink {
        true => LargeImages::Shrink,
        false => LargeImages::Refuse,
    };
    tell(Input::Act(Action::SetLargeImages(choice), Fields::new()));
    Ok(())
}

fn json<'local>(
    env: &mut Env<'local>,
    what: &impl Serialize,
) -> jni::errors::Result<JString<'local>> {
    env.new_string(serde_json::to_string(what).unwrap_or_default())
}

/// See [`App::copy_arrived`].
fn copy_arrived<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
) -> jni::errors::Result<JString<'local>> {
    let receipt = APP.get().map(App::copy_arrived).unwrap_or_default();
    json(env, &receipt)
}

/// The user has pressed the button of the notification that is always there.
fn let_go<'local>(_env: &mut Env<'local>, _this: JObject<'local>) -> jni::errors::Result<()> {
    tell(Input::Act(Action::SetKeep(false), Fields::new()));
    Ok(())
}

/// Looks for a QR code in a picture.
fn read<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    picture: JByteArray<'local>,
    width: i32,
    height: i32,
    stride: i32,
) -> jni::errors::Result<JString<'local>> {
    let luma = env.convert_byte_array(picture)?;
    let size = |number| usize::try_from(number).unwrap_or(0);
    let picture = Picture {
        luma: &luma,
        width: size(width),
        height: size(height),
        stride: size(stride),
    };
    match scanner::read(picture) {
        Some(text) => env.new_string(text),
        None => Ok(JString::null()),
    }
}

fn scanned<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    text: JString<'local>,
) -> jni::errors::Result<()> {
    tell(Input::Scanned(text.try_to_string(env)?));
    Ok(())
}

fn not_scanned<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    reason: JString<'local>,
) -> jni::errors::Result<()> {
    tell(Input::NotScanned(reason.try_to_string(env)?));
    Ok(())
}

fn tell(input: Input) {
    if let Some(app) = APP.get() {
        app.inputs.send(input);
    }
}

/// See [`App::changed`].
fn changed<'local>(_env: &mut Env<'local>, _this: JObject<'local>) -> jni::errors::Result<()> {
    if let Some(app) = APP.get() {
        app.changed();
    }
    Ok(())
}

/// Starts the app without a window. Returns what has gone wrong, or null.
fn start<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    phone: JObject<'local>,
    directory: JString<'local>,
    device: JString<'local>,
    locale: JString<'local>,
    tablet: bool,
) -> jni::errors::Result<JString<'local>> {
    let system: Arc<dyn System> = Arc::new(Phone(env.new_global_ref(phone)?));
    let about = About {
        data_dir: PathBuf::from(directory.try_to_string(env)?),
        device: device.try_to_string(env)?,
        locale: locale.try_to_string(env)?,
        is_tablet: tablet,
    };
    match App::start(about, system, Checker::default()) {
        Ok(app) => {
            let _ = APP.set(app);
            Ok(JString::null())
        }
        Err(error) => env.new_string(format!("{error:#}")),
    }
}

/// The next window is for this self-test.
fn self_test<'local>(
    env: &mut Env<'local>,
    _this: JObject<'local>,
    name: JString<'local>,
) -> jni::errors::Result<()> {
    let name = name.try_to_string(env)?;
    *SELF_TEST.lock().unwrap_or_else(PoisonError::into_inner) = Some(name);
    Ok(())
}

/// Runs the windows. Tauri calls this when the first one is opened.
#[tauri::mobile_entry_point]
fn run() {
    if let Some(app) = APP.get()
        && let Err(error) = show(app)
    {
        tracing::error!("cannot show the window: {error:#}");
    }
}

fn show(app: &App) -> anyhow::Result<()> {
    let wanted = SELF_TEST.lock().unwrap_or_else(PoisonError::into_inner);
    let wanted = wanted.clone();
    let screen = match wanted.as_deref() {
        Some("screens" | "layout") => Arc::default(),
        // Nothing real is ever on a screen that others may take a picture of.
        Some(name) if name.starts_with("picture ") => Arc::default(),
        _ => app.screen.clone(),
    };
    let test = match wanted.as_deref() {
        None => Test::None,
        // The phone can show everything that computers show, too.
        Some("screens") => {
            let platforms = [Platform::Linux, Platform::Android];
            Test::Screens(SelfTest::start(&platforms, &screen)?)
        }
        Some("layout") => Test::Screens(SelfTest::start(&[Platform::Android], &screen)?),
        #[cfg(debug_assertions)]
        Some(name) if name.starts_with("picture ") => {
            let name = name.trim_start_matches("picture ");
            Test::Picture(crate::trial::sample(name, app.language(), &screen)?)
        }
        #[cfg(debug_assertions)]
        Some(name) => Test::Trial(app.try_out(name.to_owned())),
        #[cfg(not(debug_assertions))]
        Some(_) => Test::None,
    };
    let windows = build(tauri::Builder::default(), screen, app.inputs.clone(), test)?;
    windows.run(|handle, event| {
        let result = match event {
            RunEvent::Ready => open(handle, None),
            // The user has closed the app and opens it again, and it was still running.
            RunEvent::ActivityRequested { activity_id, .. } => open(handle, Some(activity_id)),
            RunEvent::ExitRequested {
                api, code: None, ..
            } => {
                // The last window is gone, but the process may go on, and get a new one later.
                api.prevent_exit();
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            tracing::error!("cannot open the window: {error:#}");
        }
    });
    Ok(())
}

fn open(handle: &AppHandle<Wry>, activity: Option<i32>) -> anyhow::Result<()> {
    let windows = &handle.config().app.windows;
    let Some(config) = windows.iter().find(|config| config.label == WINDOW) else {
        anyhow::bail!("the window is not configured");
    };
    let mut builder = WebviewWindowBuilder::from_config(handle, config)?.on_navigation(|url| {
        // Our own page, and nothing else.
        url.host_str() == Some("tauri.localhost")
    });
    if let Some(activity) = activity {
        builder = builder.activity_id(activity);
    }
    builder.build()?;
    Ok(())
}
