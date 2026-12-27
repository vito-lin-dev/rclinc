//! The icon in the menu bar or taskbar.

use rclinc_ui_model::{Action, Fields, Icon, Input, Tray, WINDOW_TITLE};
use tauri::{
    AppHandle, Manager, Runtime,
    image::Image,
    include_image,
    menu::{Menu, MenuItem},
    tray::{TrayIcon, TrayIconBuilder},
};

use crate::driver::Inputs;

/// The name of an entry that only tells something.
const NOTHING: &str = "nothing";

/// Creates the icon. Everything it can do is in its menu, because not every system tells
/// when somebody clicks on the icon itself.
pub(crate) fn create<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<TrayIcon<R>> {
    TrayIconBuilder::new()
        .icon(picture(Icon::Normal))
        .tooltip(WINDOW_TITLE)
        .on_menu_event(|app, event| choose(app, event.id().as_ref()))
        .build(app)
}

/// Makes the icon look like `tray`.
pub(crate) fn update<R: Runtime>(icon: &TrayIcon<R>, tray: &Tray) -> tauri::Result<()> {
    let app = icon.app_handle();
    let menu = Menu::new(app)?;
    for item in &tray.items {
        let label = item.label.as_str();
        let (name, is_enabled) = (name(item.action.as_ref()), item.action.is_some());
        menu.append(&MenuItem::with_id(
            app,
            name,
            label,
            is_enabled,
            None::<&str>,
        )?)?;
    }
    icon.set_menu(Some(menu))?;
    icon.set_icon(Some(picture(tray.icon)))
}

/// The name of an entry says what it does. So it does not matter if the menu changes while
/// it is open.
pub fn name(action: Option<&Action>) -> String {
    let name = action.and_then(|action| serde_json::to_string(action).ok());
    name.unwrap_or_else(|| NOTHING.to_owned())
}

/// The user has chosen the entry with this name.
pub fn choose<R: Runtime>(app: &AppHandle<R>, name: &str) {
    if let Ok(action) = serde_json::from_str(name) {
        app.state::<Inputs>()
            .send(Input::Act(action, Fields::new()));
    }
}

fn picture(icon: Icon) -> Image<'static> {
    match icon {
        Icon::Normal => include_image!("icons/tray/normal.png"),
        Icon::Paused => include_image!("icons/tray/paused.png"),
        Icon::Problem => include_image!("icons/tray/problem.png"),
    }
}
