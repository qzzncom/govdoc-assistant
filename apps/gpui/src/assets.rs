use gpui_kit::{AssetSource, Result, SharedString};
use std::{borrow::Cow, collections::BTreeMap, sync::LazyLock};
static ICONS: LazyLock<BTreeMap<String, String>> =
    LazyLock::new(|| serde_json::from_str(include_str!("shell/icons.json")).expect("桌面图标"));
pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(key) = path.strip_prefix("qzzn/") {
            return Ok(ICONS.get(key).map(|svg| Cow::Borrowed(svg.as_bytes())));
        }
        gpui_kit::assets::Assets.load(path)
    }
    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut files = gpui_kit::assets::Assets.list(path)?;
        files.extend(
            ICONS
                .keys()
                .map(|k| format!("qzzn/{k}"))
                .filter(|k| k.starts_with(path))
                .map(Into::into),
        );
        Ok(files)
    }
}
