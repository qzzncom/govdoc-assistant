//! Native service owns its single SQLite connection on a dedicated worker.
//! The optional stdio transport is only selected by the legacy Electron parent.
use crate::shell::Message;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};
type Events = async_channel::Sender<Message>;

fn emit(tx: &Events, v: Value) -> bool {
    tx.send_blocking(serde_json::from_value(v).unwrap_or_else(|_| Message::invalid()))
        .is_ok()
}
pub(crate) fn profile() -> PathBuf {
    if let Some(dir) = std::env::args().find_map(|a| {
        a.strip_prefix("--user-data-dir=")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
    }) {
        return dir;
    }
    let home = std::env::home_dir().expect("无法定位用户目录");
    let root = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData/Roaming"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
    };
    root.join("求知指南公文助手")
}
fn resources() -> PathBuf {
    let bin = std::env::current_exe().expect("无法定位应用路径");
    let dir = bin.parent().unwrap();
    let bundled = if cfg!(target_os = "macos") {
        dir.join("../Resources")
    } else {
        dir.join("resources")
    };
    // A distributable must never embed or fall back to the build machine's tree.
    if option_env!("QZZN_PACKAGE_BUILD").is_some() || bundled.is_dir() {
        bundled
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../desktop/build")
    }
}
#[derive(Clone)]
pub enum Backend {
    Native(mpsc::Sender<Value>, Arc<AtomicBool>),
    #[cfg(feature = "electron-bridge")]
    Legacy,
}
impl Backend {
    pub fn start(tx: Events) -> Self {
        #[cfg(feature = "electron-bridge")]
        if std::env::args().any(|a| a == "--electron-bridge") {
            thread::spawn(move || {
                use std::io::{self, BufRead};
                for line in io::stdin().lock().lines().map_while(Result::ok) {
                    let message =
                        serde_json::from_str(&line).unwrap_or_else(|_| Message::invalid());
                    if tx.send_blocking(message).is_err() {
                        break;
                    }
                }
            });
            return Self::Legacy;
        }
        let (send, rx) = mpsc::channel::<Value>();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        thread::spawn(move || {
            let notify = tx.clone();
            let svc = govdoc_core::Service::open(&profile(), &resources(), flag, move |progress| {
                emit(&notify, json!({"progress":progress,"canStop":true}));
            });
            let mut svc = match svc {
                Ok(s) => s,
                Err(e) => {
                    emit(
                        &tx,
                        json!({"reply":{"error":format!("无法启动本机服务：{e:#}")}}),
                    );
                    while rx.recv().is_ok() {
                        if !emit(
                            &tx,
                            json!({"reply":{"error":"请关闭窗口，检查数据目录和其他实例后重试"}}),
                        ) {
                            break;
                        }
                    }
                    return;
                }
            };
            let outgoing = tx.clone();
            svc.set_review(move |request, answer| {
                let _ = outgoing.send_blocking(Message::review(request, answer));
            });
            let approvals = tx.clone();
            svc.set_approval(move |detail, answer| {
                let _ = approvals.send_blocking(Message::approval(detail, answer));
            });
            let meta: Value = serde_json::from_str(include_str!("../../../package.json")).unwrap();
            emit(
                &tx,
                json!({"info":{"version":meta["version"],"date":"Rust 原生版"}}),
            );
            for request in rx {
                if request.get("checkpoint").is_some() {
                    if svc.checkpoint(&request).is_err() {
                        emit(&tx, json!({"progress":"临时草稿写入失败，请手动保存"}));
                    }
                    continue;
                }
                let reply = match svc.handle(request) {
                    Ok(value) => value,
                    Err(e) => json!({"error":format!("{e:#}")}),
                };
                if !emit(&tx, json!({"reply":reply})) {
                    break;
                }
            }
        });
        Self::Native(send, cancel)
    }
    pub fn send(&self, request: Value) {
        match self {
            #[cfg(feature = "electron-bridge")]
            Self::Legacy => println!("{request}"),
            Self::Native(sender, cancel) => {
                if request["stopStream"] == true {
                    cancel.store(true, Ordering::Relaxed);
                    return;
                }
                if request.get("checkpoint").is_none() {
                    cancel.store(false, Ordering::Relaxed)
                }
                let _ = sender.send(request);
            }
        }
    }
}
