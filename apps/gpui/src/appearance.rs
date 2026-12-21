use crate::runtime;
use gpui_kit::{
    App, Global, Window,
    component::{Theme, ThemeMode},
    px, rgb,
};
use std::{
    fs::{self, File},
    io::{self, Write},
    time::{SystemTime, UNIX_EPOCH},
};

const FILE: &str = "appearance.txt";

// Persist the choice, not the current color scheme resolved by the OS.
#[derive(Clone, Copy, Default)]
enum Preference {
    #[default]
    System,
    Fixed(ThemeMode),
}

impl Global for Preference {}

impl Preference {
    fn parse(mode: &str) -> Option<Self> {
        match mode {
            "system" => Some(Self::System),
            "light" => Some(Self::Fixed(ThemeMode::Light)),
            "dark" => Some(Self::Fixed(ThemeMode::Dark)),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Fixed(mode) => mode.name(),
        }
    }

    fn load() -> Self {
        fs::read_to_string(runtime::profile().join(FILE))
            .ok()
            .and_then(|text| Self::parse(text.trim()))
            .unwrap_or_default()
    }

    fn save(self) -> io::Result<()> {
        let dir = runtime::profile();
        fs::create_dir_all(&dir)?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let temp = dir.join(format!(".appearance-{}-{stamp}.tmp", std::process::id()));
        let mut file = File::create_new(&temp)?;
        let result = (|| {
            writeln!(file, "{}", self.name())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, dir.join(FILE))
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result
    }

    fn apply(self, window: &mut Window, cx: &mut App) {
        match self {
            Self::System => Theme::sync_system_appearance(Some(window), cx),
            Self::Fixed(mode) => Theme::change(mode, Some(window), cx),
        }
        // Loading the mode resets its colors. Reapply our overrides afterwards
        // so GPUI Kit also rebuilds the component and scrollbar color tokens.
        Theme::update(cx, |theme| {
            theme.radius = px(7.);
            let dark = theme.is_dark();
            theme.input = rgb(if dark { 0x627d9e } else { 0x798eaa }).into();
            theme.ring = rgb(if dark { 0xa1c5ff } else { 0x215cc4 }).into();
            theme.muted_foreground = rgb(if dark { 0xc7d4e8 } else { 0x536780 }).into();
            theme.button = rgb(if dark { 0x2b3950 } else { 0xf8faff }).into();
            theme.foreground = rgb(if dark { 0xf0f4fc } else { 0x182940 }).into();
        });
    }
}

pub(crate) fn init(window: &mut Window, cx: &mut App) {
    let preference = cx
        .try_global::<Preference>()
        .copied()
        .unwrap_or_else(Preference::load);
    cx.set_global(preference);
    preference.apply(window, cx);
    window
        .observe_window_appearance(|window, cx| {
            if matches!(cx.global::<Preference>(), Preference::System) {
                Preference::System.apply(window, cx);
            }
        })
        .detach();
}

pub(crate) fn current(cx: &App) -> &'static str {
    cx.global::<Preference>().name()
}

pub(crate) fn select(mode: &str, window: &mut Window, cx: &mut App) -> Result<(), String> {
    let preference = Preference::parse(mode).ok_or("请选择跟随系统、浅色或深色模式")?;
    cx.set_global(preference);
    preference.apply(window, cx);
    preference.save().map_err(|_| {
        "外观已切换，但未能保存。重启后将使用原设置，请检查数据目录的写入权限。".to_owned()
    })
}
