#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod appearance;
mod assets;
mod audio;
mod preview;
mod runtime;
mod shell;

use gpui_kit::component::{Root, input};
use gpui_kit::{
    App, Bounds, KeyBinding, Menu, MenuItem, OsAction, TitlebarOptions, WindowBounds,
    WindowOptions, prelude::*, px, size,
};

gpui_kit::actions!(
    desktop,
    [
        Quit,
        AbortOutgoing,
        FocusSearch,
        FindEntry,
        NewDocument,
        SaveVersion,
        ToggleBold,
        ToggleItalic,
        ToggleUnderline,
        FindManuscript,
        NewAnnotation,
        SaveMeeting,
        SaveEntry,
        ShowHome,
        ToggleSidebar,
        OpenSettings,
        OpenLibrary,
        OpenTrash,
        SystemAppearance,
        LightAppearance,
        DarkAppearance,
        WriteBrief
    ]
);

fn main() {
    let (sender, events) = async_channel::unbounded();
    let backend = runtime::Backend::start(sender);
    #[cfg(feature = "electron-bridge")]
    let legacy = matches!(backend, runtime::Backend::Legacy);
    gpui_kit::application()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
            cx.bind_keys([KeyBinding::new(
                if cfg!(target_os = "macos") {
                    "cmd-k"
                } else {
                    "ctrl-k"
                },
                FocusSearch,
                None,
            )]);
            let mac = cfg!(target_os = "macos");
            cx.bind_keys([
                KeyBinding::new("escape", AbortOutgoing, Some("OutgoingReview")),
                KeyBinding::new(
                    if mac { "cmd-b" } else { "ctrl-b" },
                    ToggleBold,
                    Some("Manuscript"),
                ),
                KeyBinding::new(
                    if mac { "cmd-i" } else { "ctrl-i" },
                    ToggleItalic,
                    Some("Manuscript"),
                ),
                KeyBinding::new(
                    if mac { "cmd-u" } else { "ctrl-u" },
                    ToggleUnderline,
                    Some("Manuscript"),
                ),
                KeyBinding::new(
                    if mac { "cmd-f" } else { "ctrl-f" },
                    FindManuscript,
                    Some("Manuscript"),
                ),
                KeyBinding::new(
                    if mac { "cmd-alt-m" } else { "ctrl-alt-m" },
                    NewAnnotation,
                    Some("Manuscript"),
                ),
                KeyBinding::new(
                    if mac { "cmd-s" } else { "ctrl-s" },
                    SaveVersion,
                    Some("Manuscript"),
                ),
                KeyBinding::new(
                    if mac { "cmd-s" } else { "ctrl-s" },
                    SaveMeeting,
                    Some("Conference"),
                ),
                KeyBinding::new(
                    if mac { "cmd-s" } else { "ctrl-s" },
                    SaveEntry,
                    Some("Directory"),
                ),
                KeyBinding::new(
                    if mac { "cmd-f" } else { "ctrl-f" },
                    FindEntry,
                    Some("Directory"),
                ),
                KeyBinding::new(if mac { "cmd-n" } else { "ctrl-n" }, NewDocument, None),
                KeyBinding::new(if mac { "cmd-," } else { "ctrl-," }, OpenSettings, None),
                KeyBinding::new(if mac { "cmd-1" } else { "ctrl-1" }, ShowHome, None),
                KeyBinding::new(if mac { "cmd-2" } else { "ctrl-2" }, WriteBrief, None),
                KeyBinding::new(if mac { "cmd-3" } else { "ctrl-3" }, OpenLibrary, None),
                KeyBinding::new(
                    if mac { "cmd-alt-s" } else { "ctrl-alt-s" },
                    ToggleSidebar,
                    None,
                ),
            ]);
            cx.set_menus(vec![
                Menu {
                    disabled: false,
                    name: "公文助手".into(),
                    items: vec![
                        MenuItem::action("设置…", OpenSettings),
                        MenuItem::separator(),
                        MenuItem::action("退出公文助手", Quit),
                    ],
                },
                Menu {
                    disabled: false,
                    name: "文件".into(),
                    items: vec![
                        MenuItem::action("新建公文", NewDocument),
                        MenuItem::action("保存新版本", SaveVersion),
                        MenuItem::action("保存会议记录", SaveMeeting),
                        MenuItem::action("保存规则或单位", SaveEntry),
                        MenuItem::action("智能交办", WriteBrief),
                    ],
                },
                Menu {
                    disabled: false,
                    name: "显示".into(),
                    items: vec![
                        MenuItem::action("工作台", ShowHome),
                        MenuItem::action("知识库", OpenLibrary),
                        MenuItem::action("回收站", OpenTrash),
                        MenuItem::action("搜索本地资料", FocusSearch),
                        MenuItem::action("查找当前目录", FindEntry),
                        MenuItem::action("查找和替换正文", FindManuscript),
                        MenuItem::action("添加文稿批注", NewAnnotation),
                        MenuItem::separator(),
                        MenuItem::action("切换侧栏", ToggleSidebar),
                        MenuItem::separator(),
                        MenuItem::action("跟随系统外观", SystemAppearance),
                        MenuItem::action("浅色模式", LightAppearance),
                        MenuItem::action("深色模式", DarkAppearance),
                    ],
                },
                Menu {
                    disabled: false,
                    name: "编辑".into(),
                    items: vec![
                        MenuItem::os_action("撤销", input::Undo, OsAction::Undo),
                        MenuItem::os_action("重做", input::Redo, OsAction::Redo),
                        MenuItem::os_action("剪切", input::Cut, OsAction::Cut),
                        MenuItem::os_action("复制", input::Copy, OsAction::Copy),
                        MenuItem::os_action("粘贴", input::Paste, OsAction::Paste),
                        MenuItem::os_action("全选", input::SelectAll, OsAction::SelectAll),
                    ],
                },
            ]);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let mut initial = size(px(1360.), px(862.));
            if let Some(display) = cx.primary_display() {
                let area = display.visible_bounds().size;
                initial.width = initial.width.min(area.width);
                initial.height = initial.height.min(area.height);
            }
            let opening = cx.open_window(
                WindowOptions {
                    titlebar: Some(TitlebarOptions {
                        title: Some("求知指南公文助手".into()),
                        appears_transparent: cfg!(target_os = "macos"),
                        traffic_light_position: cfg!(target_os = "macos")
                            .then(|| gpui_kit::point(px(12.), px(13.))),
                        ..Default::default()
                    }),
                    window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                        None, initial, cx,
                    ))),
                    window_min_size: Some(size(px(760.), px(570.))),
                    app_id: Some("com.qzzn.govdoc".into()),
                    ..Default::default()
                },
                move |window, cx| {
                    appearance::init(window, cx);
                    let desktop = cx.new(|cx| shell::Desktop::new(events, backend, window, cx));
                    let view = desktop.downgrade();
                    window.on_window_should_close(cx, move |w, cx| {
                        view.update(cx, |ui, cx| ui.leave(None, w, cx))
                            .unwrap_or(true)
                    });
                    let view = desktop.downgrade();
                    let handle = window.window_handle();
                    cx.on_action(move |_: &Quit, cx| {
                        let view = view.clone();
                        // Dispatch may still hold the window. Re-enter after the action completes.
                        cx.defer(move |cx| {
                            let _ = handle.update(cx, |_, w, cx| {
                                if view
                                    .update(cx, |ui, cx| ui.leave(None, w, cx))
                                    .unwrap_or(true)
                                {
                                    cx.quit();
                                }
                            });
                        });
                    });
                    cx.new(|cx| Root::new(desktop, window, cx))
                },
            );
            cx.spawn(async move |cx| {
                opening.await.expect("创建主窗口");
                cx.update(|cx| cx.activate(true));
                #[cfg(feature = "electron-bridge")]
                if legacy {
                    println!("ready");
                }
            })
            .detach();
        });
}
