//! Settings > General: export the settings to a file, and bring such a file back. The database is not part of it: the
//! header's "Database Backup" is what saves the cards and projects.
//!
//! `data` in the file holds `settings` (the store's `settings.json`) and `window` (`ui.json`: language and theme).
//! Three keys of `settings.json` stay on their machine (`KEPT_KEYS`): the Gemini key is a secret, and the two media-path
//! keys say how THIS database stores its paths, so another value would read them wrongly.

use crate::{
    catalog::{UisBackupError, UisStgBackup, file_name, pack, unpack},
    i18n,
    settings::{self, Settings},
    ui::{self, Ui},
};
use dioxus::prelude::*;
use engine::store::PREFIX;
use serde_json::{Map, Value, json};
use std::fs;

const APP: &str = env!("CARGO_PKG_NAME");
/// What was there before the last import, in the app's own folder. It is an export like any other: it can be imported.
const KEPT: &str = "before-import.json";
const KEPT_KEYS: [&str; 3] = ["gemini-key", "media-mode", "media-root"];

/// What the field says after an export or an import.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Said {
    Imported,
    OtherApp,
    BadFile,
    Failed,
}

#[derive(Clone, PartialEq)]
struct Incoming {
    settings: Map<String, Value>,
    window: Settings,
}

/// The text of an export of what is there now.
fn export_text(mut stored: Map<String, Value>, window: &Settings) -> Option<String> {
    for key in KEPT_KEYS {
        stored.remove(&format!("{PREFIX}-{key}"));
    }
    Some(pack(APP, env!("CARGO_PKG_VERSION"), json!({ "settings": stored, "window": serde_json::to_value(window).ok()? })))
}

/// What an export brings, or why it is refused.
fn incoming(text: &str) -> Result<Incoming, Said> {
    let data = unpack(APP, text).map_err(|e| match e {
        UisBackupError::OtherApp => Said::OtherApp,
        UisBackupError::NotABackup => Said::BadFile,
    })?;
    let settings = data.get("settings").and_then(Value::as_object).cloned().ok_or(Said::BadFile)?;
    let window = data.get("window").filter(|w| w.is_object()).and_then(|w| serde_json::from_value(w.clone()).ok()).ok_or(Said::BadFile)?;
    Ok(Incoming { settings, window })
}

/// Put imported settings in the file and on screen. Panel widths and the player's controls are read at the next start.
fn apply(ui: Ui, mut theme: Signal<String>, new: Incoming) {
    let st = ui.st();
    let current = st.read_settings();
    let mut stored = new.settings;
    for key in KEPT_KEYS {
        let key = format!("{PREFIX}-{key}");
        match current.get(&key) {
            Some(value) => stored.insert(key, value.clone()),
            None => stored.remove(&key),
        };
    }
    st.write_settings(&stored);

    let (mut lang, mut env) = (ui.lang, ui.env);
    lang.set(new.window.lang);
    theme.set(new.window.theme);
    // An environment of another database is not one here: the one on screen stays.
    let remembered = st.setting("active-env");
    if ui.envs.peek().iter().any(|e| e.id == remembered) {
        env.set(remembered);
    } else {
        st.set_setting("active-env", &env.peek());
    }
    let (mut sort_name, mut sort_asc, mut proj_sort_name, mut proj_sort_asc) = (ui.sort_name, ui.sort_asc, ui.proj_sort_name, ui.proj_sort_asc);
    sort_name.set(st.setting("sort") == "name");
    sort_asc.set(st.setting("sort-dir") == "asc");
    proj_sort_name.set(st.setting("proj-sort") == "name");
    proj_sort_asc.set(st.setting("proj-sort-dir") == "asc");
    let (mut list_view, mut sort_rename) = (ui.list_view, ui.sort_rename);
    list_view.set(st.setting("view") == "list");
    sort_rename.set(st.setting("sort-rename-media-default") == "true");
    let (types, tags) = ui::load_colours(&st);
    let (mut colours, mut tag_colours) = (ui.colours, ui.tag_colours);
    colours.set(types);
    tag_colours.set(tags);
}

#[component]
pub fn BackupSetting(theme: Signal<String>) -> Element {
    let ui = use_context::<Ui>();
    let mut pending = use_signal(|| Option::<Incoming>::None);
    // The words are looked up at each render: an import may change the language.
    let mut said = use_signal(|| Option::<Said>::None);
    let current = move || export_text(ui.st().read_settings(), &Settings { lang: ui.lang.peek().clone(), theme: theme.peek().clone() });
    let code = (ui.lang)();
    let t = |key: &str| i18n::t(&code, key);
    let (message, failed) = match said() {
        None => (String::new(), false),
        Some(now) => (
            match now {
                Said::Imported => t("msgStgBackupImported"),
                Said::OtherApp => t("msgStgBackupOtherApp"),
                Said::BadFile => t("msgStgBackupBadFile"),
                Said::Failed => t("msgStgBackupFailed"),
            },
            now != Said::Imported,
        ),
    };

    rsx! {
        UisStgBackup {
            label: t("lblStgBackup"),
            hint: t("msgStgBackupHint"),
            btn_export: t("btnStgBackupExport"),
            btn_import: t("btnStgBackupImport"),
            message,
            failed,
            asking: pending.read().is_some(),
            ask_title: t("ttlStgBackupAsk"),
            ask_text: t("msgStgBackupAsk"),
            btn_cancel: t("btnStgBackupCancel"),
            btn_replace: t("btnStgBackupReplace"),
            on_export: move |_| {
                let window = dioxus::desktop::window();
                spawn(async move {
                    said.set(None);
                    let picked = rfd::AsyncFileDialog::new().set_parent(&window.window).set_file_name(file_name(crate::APP_NAME).await).add_filter("JSON", &["json"]).save_file().await;
                    let Some(file) = picked else { return };
                    let written = current().is_some_and(|text| fs::write(file.path(), text).is_ok());
                    if !written {
                        said.set(Some(Said::Failed));
                    }
                });
            },
            on_import: move |_| {
                let window = dioxus::desktop::window();
                spawn(async move {
                    said.set(None);
                    let Some(file) = rfd::AsyncFileDialog::new().set_parent(&window.window).add_filter("JSON", &["json"]).pick_file().await else { return };
                    match fs::read_to_string(file.path()).map_err(|_| Said::BadFile).and_then(|text| incoming(&text)) {
                        Ok(new) => pending.set(Some(new)),
                        Err(why) => said.set(Some(why)),
                    }
                });
            },
            on_replace: move |_| {
                let Some(new) = pending.write().take() else { return };
                // No copy of what is there, no import.
                let kept = settings::data_dir().zip(current()).is_some_and(|(dir, text)| fs::create_dir_all(&dir).is_ok() && fs::write(dir.join(KEPT), text).is_ok());
                if !kept {
                    said.set(Some(Said::Failed));
                    return;
                }
                apply(ui, theme, new);
                said.set(Some(Said::Imported));
            },
            on_cancel: move |_| pending.set(None),
        }
    }
}
