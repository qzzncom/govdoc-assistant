//! Hand off a finished local OOXML document. Never change the user's default app.
use super::*;
use std::process::Command;

#[cfg(target_os = "macos")]
fn launch(path: &Path) -> bool {
    [
        "wpsoffice",
        "WPS Office",
        "WPS Office Pro",
        "WPS 365",
        "WPS Office 专业版",
        "WPS Office 个人版",
    ]
    .iter()
    .any(|app| {
        Command::new("/usr/bin/open")
            .arg("-a")
            .arg(app)
            .arg(path)
            .output()
            .is_ok_and(|r| r.status.success())
    })
}

#[cfg(target_os = "windows")]
fn launch(path: &Path) -> bool {
    // Use the registered installation rather than constructing a shell command from the filename.
    let script = r#"$ErrorActionPreference='SilentlyContinue'
    $keys=@('HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\wps.exe','HKLM:\Software\Microsoft\Windows\CurrentVersion\App Paths\wps.exe','HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths\wps.exe')
    $paths=@(foreach ($k in $keys) { (Get-Item -LiteralPath $k).GetValue('') })
    foreach ($base in @($env:LOCALAPPDATA,$env:ProgramFiles,${env:ProgramFiles(x86)})) {
        if ($base) { $paths+=@(Get-ChildItem -Path "$base\Kingsoft\WPS Office\*\office6\wps.exe","$base\Kingsoft\WPS Office\office6\wps.exe" -File | Sort-Object LastWriteTime -Descending | ForEach-Object FullName) }
    }
    foreach($file in $paths) {
        if ($file -and (Test-Path -LiteralPath $file.Trim('"') -PathType Leaf)) {
            [Console]::OutputEncoding=[System.Text.Encoding]::UTF8
            [Console]::Write($file.Trim('"')); exit 0
        }
    }; exit 1"#;
    let Ok(result) = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
    else {
        return false;
    };
    let exe = PathBuf::from(String::from_utf8_lossy(&result.stdout).trim());
    result.status.success()
        && exe.is_absolute()
        && exe
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("wps.exe"))
        && Command::new(exe).arg(path).spawn().is_ok()
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn launch(path: &Path) -> bool {
    ["wps", "/opt/kingsoft/wps-office/office6/wps"]
        .iter()
        .any(|exe| match Command::new(exe).arg(path).spawn() {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                true
            }
            Err(_) => false,
        })
}

pub(super) fn open_export(path: &Path) -> Result<Value> {
    #[cfg(test)]
    if let Some(result) = tests::simulate_open(path) {
        return result;
    }
    handoff(path, launch)
}
fn handoff(path: &Path, open: impl FnOnce(&Path) -> bool) -> Result<Value> {
    ensure!(
        path.is_file() && documents::ext(path) == "docx",
        "未找到可交给 WPS 的文档"
    );
    let file = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()?.join(path)
    };
    let launched = open(&file);
    let status = if launched {
        "已导出，已请求 WPS 打开"
    } else {
        "已导出，未能启动 WPS，请在 WPS 文字中打开"
    };
    Ok(json!({"message":format!("{status} {}",file.display()),"wpsLaunched":launched}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    type Launcher = Box<dyn Fn(&Path) -> bool>;
    thread_local! {
        static LAUNCHER: RefCell<Option<Launcher>> = const { RefCell::new(None) };
    }

    pub(super) fn simulate_open(path: &Path) -> Option<Result<Value>> {
        LAUNCHER.with_borrow(|launch| launch.as_ref().map(|launch| handoff(path, launch)))
    }

    struct Mock;

    impl Drop for Mock {
        fn drop(&mut self) {
            LAUNCHER.with_borrow_mut(|launch| *launch = None);
        }
    }

    #[test]
    fn wps_workspace_action_exports_editable_unsaved_text_without_overwriting() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let profile = tmp.path().join("临时配置");
        let export = tmp.path().join("个人目录 (WPS) & 中文");
        fs::create_dir(&export)?;
        let launches = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
        let recorded = launches.clone();
        LAUNCHER.with_borrow_mut(|launch| {
            assert!(launch.is_none());
            *launch = Some(Box::new(move |file| {
                assert!(file.is_absolute() && file.is_file());
                let mut files = recorded.borrow_mut();
                files.push(file.to_owned());
                files.len() == 2
            }));
        });
        let _mock = Mock;
        let mut service = Service::open(
            &profile,
            tmp.path(),
            Arc::new(AtomicBool::new(false)),
            |_| {},
        )?;
        let opened = service.create_task(
            &json!({"title":"节假日值班通知","docType":"通知","org":""}),
            "原已保存正文。",
            "",
        )?;
        let task = get(&opened["screen"], "draftId");
        let entry = service
            .active
            .blocks
            .iter()
            .find(|block| block["label"] == "导出到 WPS")
            .context("文稿工作区缺少 WPS 导出按钮")?;
        assert_eq!(entry["kind"], "action");
        assert_eq!(entry["presentation"], "export-folder");
        let action = get(entry, "key").to_owned();
        assert_eq!(
            service.active.actions.get(&action),
            Some(&format!("wps:{task}"))
        );
        let screen = service.active.id.clone();
        let send = |service: &mut Service, content: &str, folders: &[PathBuf]| {
            service.handle(
                json!({"screen":screen,"action":action,"values":{"content":content},
                "selectedFiles":folders}),
            )
        };
        assert!(send(&mut service, "未保存正文。", &[]).is_err());
        assert!(launches.borrow().is_empty());
        let first = send(
            &mut service,
            "未保存：甲班 37 户。",
            std::slice::from_ref(&export),
        )?;
        assert_eq!(first["wpsLaunched"], false);
        let second = send(
            &mut service,
            "第二次导出：乙班 73 户。",
            std::slice::from_ref(&export),
        )?;
        assert_eq!(second["wpsLaunched"], true);
        let received = launches.borrow();
        assert_eq!(received.len(), 2);
        assert_ne!(received[0], received[1]);
        for (file, (content, reply)) in received.iter().zip([
            ("未保存：甲班 37 户。", &first),
            ("第二次导出：乙班 73 户。", &second),
        ]) {
            assert_eq!(file.parent(), Some(export.as_path()));
            assert_eq!(documents::ext(file), "docx");
            assert!(get(reply, "message").contains(file.to_str().unwrap()));
            let actual = documents::extract(file)?;
            assert!(actual.contains("节假日值班通知"));
            assert!(actual.contains(content));
            assert!(!actual.contains("原已保存正文。"));
        }
        drop(received);
        let template = documents::export(
            tmp.path(),
            "{{TITLE}}",
            "{{HEADER}}\n{{BODY}}",
            "docx",
            documents::Format::default(),
        )?;
        let reply=service.write_action("wps-template",task,&json!({"template":template,"content":"第三次套版导出","officialHeader":"演示单位文件"}),std::slice::from_ref(&export))?;
        assert_eq!(launches.borrow().len(), 3);
        let master = launches.borrow()[2].clone();
        assert!(get(&reply, "message").contains(master.to_str().unwrap()));
        let actual = documents::extract(&master)?;
        for item in ["演示单位文件", "节假日值班通知", "第三次套版导出"] {
            assert!(actual.contains(item), "{actual}");
        }
        assert_eq!(service.latest(task)?[1], "原已保存正文。");
        assert_eq!(
            service.rows::<1>("SELECT content FROM draft_versions", [])?,
            [["原已保存正文。"]]
        );
        Ok(())
    }

    #[test]
    fn wps_receives_one_path_and_failure_preserves_file() -> Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path().join("通知 (2026) & 汇总.docx");
        fs::write(&p, b"test")?;
        for launch in [true, false] {
            let r = handoff(&p, |file| {
                assert_eq!(file, p);
                launch
            })?;
            assert_eq!(r["wpsLaunched"], launch);
            assert!(get(&r, "message").contains(p.to_str().unwrap()));
            assert_eq!(fs::read(&p)?, b"test");
        }
        Ok(())
    }
}
