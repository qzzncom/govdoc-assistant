use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::time::Duration;
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
};

type Asset = (&'static str, u64, &'static str);
const VOCAB: Asset = (
    "vocab.json",
    2776833,
    "ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910",
);
const MERGES: Asset = (
    "merges.txt",
    1671853,
    "8831e4f1a044471340f7c0a83d7bd71306a5b867e95fd870f74d0c5308a904d5",
);
struct Model {
    key: &'static str,
    name: &'static str,
    revision: &'static str,
    local_snapshot: &'static str,
    files: &'static [Asset],
}
const SMALL: Model = Model {
    key: "small",
    name: "Qwen3-ASR-0.6B",
    revision: "3b885f72b1733a6a50dc17a597fb4135c3d656a0",
    local_snapshot: "5eb144179a02acc5e5ba31e748d22b0cf3e303b0",
    files: &[
        VOCAB,
        MERGES,
        (
            "model.safetensors",
            1876091704,
            "79d6cbd4c98c7bbffe9db2edac07f56cd6637d0d5944b27f6c2b8353840323ea",
        ),
    ],
};
const LARGE: Model = Model {
    key: "large",
    name: "Qwen3-ASR-1.7B",
    revision: "d69410f1c275f2b0fa60cbb9960edfcdb0ae0aec",
    local_snapshot: "7278e1e70fe206f11671096ffdd38061171dd6e5",
    files: &[
        VOCAB,
        MERGES,
        (
            "model-00001-of-00002.safetensors",
            4220320824,
            "a4cd1f1a04d90b757dc7f7dd26254e69a013b19e80efe590a83c6a3bde8608d6",
        ),
        (
            "model-00002-of-00002.safetensors",
            478200688,
            "6e0b9d9e09e2e0238e7ef3cc8a484ab387e91b90f1900bedf88bc92d7929ccfc",
        ),
    ],
};
impl Model {
    fn folder(&self, profile: &Path) -> PathBuf {
        profile.join("data/qwen-asr").join(self.name)
    }
    fn roots(&self, profile: &Path) -> Vec<PathBuf> {
        let mut roots = vec![self.folder(profile)];
        if let Some(home) = std::env::home_dir() {
            let model_scope = home.join(".cache/modelscope/hub/models/Qwen");
            roots.extend([
                home.join("Models").join(self.name),
                model_scope.join(self.name),
                model_scope.join(self.name.replace('.', "___")),
                home.join(".cache/modelscope/hub/Qwen").join(self.name),
                home.join(".cache/huggingface/hub")
                    .join(format!("models--Qwen--{}", self.name))
                    .join("snapshots")
                    .join(self.local_snapshot),
                home.join(".cache/standard-asr/std-qwen3asr-ane/source")
                    .join(self.name),
            ]);
        }
        roots
    }
    // Only check metadata while rendering. Every asset is hashed before selection and use.
    fn detected(&self, profile: &Path) -> bool {
        let roots = self.roots(profile);
        self.files.iter().all(|(name, size, _)| {
            roots.iter().any(|dir| {
                dir.join(name)
                    .metadata()
                    .is_ok_and(|m| m.is_file() && m.len() == *size)
            })
        })
    }
}
impl Service {
    fn speech_engine(&self) -> bool {
        let runtime = self.resources.join("qwen-asr");
        runtime.join("qwen-asr").is_file() && runtime.join("qwen-decode").is_file()
    }
    fn local_model(&self) -> Result<Option<&'static Model>> {
        Ok(match self.setting("asr.variant")?.as_str() {
            "large" => Some(&LARGE),
            "small" => Some(&SMALL),
            // Preserve prior 1.7B-only setups. New downloads require a separate selection.
            "" if LARGE.detected(&self.profile) => Some(&LARGE),
            _ => None,
        })
    }
    pub(super) fn speech_tools(&self, s: &mut Screen) -> Result<()> {
        s.panel("文件工具与语音模型");
        let current = self.local_model()?;
        let engine = self.speech_engine();
        let mut models = vec![];
        for model in [&SMALL, &LARGE] {
            let detected = model.detected(&self.profile);
            let size = model.files.iter().map(|a| a.1).sum::<u64>();
            let mut item = json!({"id":model.key,"name":model.name,"selected":current.is_some_and(|m| m.key==model.key),
                "detected":detected,"size":format!("{:.2} GB",size as f64/1e9)});
            if item["selected"] == true {
                item["clear"] = json!(s.bind("asr-clear"));
            }
            if engine {
                item["check"] = json!(s.bind(&format!("asr-check:{}", model.key)));
                item["download"] = json!(s.bind(&format!("asr-download:{}", model.key)));
            }
            models.push(item);
        }
        s.desk = json!({"kind":"tools","models":models,"engine":engine,"import":s.bind("import-draft"),
            "workspace":s.bind("go:workspace"),"meetings":s.bind("go:meetings"),"knowledge":s.bind("go:knowledge"),
            "settings":s.bind("go:settings")});
        Ok(())
    }

    pub(super) fn prepare_speech_model(&self, id: &str, download: bool) -> Result<&'static str> {
        ensure!(self.speech_engine(), "当前应用包未附带本机转写引擎");
        let model = match id {
            "small" => &SMALL,
            "large" => &LARGE,
            _ => bail!("未知的本机转写模型"),
        };
        if download && self.setting("asr.variant")?.is_empty() {
            let previous = self.local_model()?.map_or("none", |m| m.key);
            self.set("asr.variant", previous)?;
        }
        self.asr_files(model, download)?;
        self.check()?;
        if !download {
            self.set("asr.variant", model.key)?;
        }
        Ok(model.name)
    }

    fn verify_asset(&self, path: &Path, asset: Asset) -> Result<bool> {
        let (name, size, expected) = asset;
        if !path
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() == size)
        {
            return Ok(false);
        }
        let mut src = fs::File::open(path)?;
        let mut hash = Sha256::new();
        self.transfer(&format!("校验 {name}"), size, 0, &mut src, &mut hash)?;
        Ok(format!("{:x}", hash.finalize()) == expected)
    }
    fn transfer(
        &self,
        label: &str,
        size: u64,
        mut done: u64,
        src: &mut impl Read,
        out: &mut impl Write,
    ) -> Result<()> {
        let mut buf = vec![0u8; 256 * 1024];
        let mut shown = 101;
        loop {
            self.check()?;
            let pct = done * 100 / size;
            if pct != shown {
                (self.progress)(&format!("{label}  ·  {pct}%"));
                shown = pct;
            }
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            done += n as u64;
            ensure!(done <= size, "模型文件大于预期");
            out.write_all(&buf[..n])?;
        }
        self.check()?;
        ensure!(done == size, "模型文件不完整，请重新尝试");
        Ok(())
    }

    fn fetch_asset(&self, model: &Model, asset: Asset) -> Result<PathBuf> {
        let (name, size, hash) = asset;
        let dest = model.folder(&self.profile);
        fs::create_dir_all(&dest)?;
        let target = dest.join(name);
        // The content digest also scopes interrupted transfers to this specific revision.
        let partial = dest.join(format!(".{hash}.part"));
        if let Ok(meta) = partial.symlink_metadata() {
            ensure!(meta.is_file(), "下载缓存路径异常");
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                ensure!(meta.nlink() == 1, "下载缓存路径异常");
            }
        }
        let mut offset = partial.metadata().map_or(0, |m| m.len());
        if offset > size {
            offset = 0
        }
        if offset < size {
            (self.progress)(&format!("正在连接魔搭社区 · {name}"));
            self.check()?;
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .https_only(true)
                .timeout_connect(Some(Duration::from_secs(15)))
                .timeout_per_read(Some(Duration::from_secs(25)))
                .timeout_global(Some(Duration::from_secs(7200)))
                .build()
                .into();
            let mut req = agent.get(format!(
                "https://modelscope.cn/api/v1/models/Qwen/{}/repo?Revision={}&FilePath={name}",
                model.name, model.revision
            ));
            if offset > 0 {
                req = req.header("Range", format!("bytes={offset}-"));
            }
            let mut response = req.call().context("连接魔搭社区失败，请检查网络后重试")?;
            self.check()?;
            match response.status().as_u16() {
                200 => offset = 0,
                206 => {
                    let range = response
                        .headers()
                        .get("Content-Range")
                        .and_then(|v| v.to_str().ok());
                    let expected = format!("bytes {offset}-{}/{size}", size - 1);
                    ensure!(
                        range == Some(expected.as_str()),
                        "下载续传位置不匹配，请重试"
                    );
                }
                _ => bail!("魔搭社区暂未提供模型文件，请稍后重试"),
            }
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(offset == 0)
                .append(offset > 0)
                .open(&partial)?;
            self.transfer(
                &format!("魔搭社区下载 · {name}"),
                size,
                offset,
                &mut response.body_mut().as_reader(),
                &mut file,
            )?;
            file.sync_all()?;
        }
        if !self.verify_asset(&partial, asset)? {
            fs::remove_file(&partial)?;
            bail!("{name} 未通过 SHA-256 校验，请重新下载")
        }
        self.check()?;
        // Never touch external cache files or discard an earlier local model.
        if target.symlink_metadata().is_ok() {
            let backup = dest.join(format!("{name}.{}.bak", uid()));
            fs::rename(&target, &backup)?;
            if let Err(e) = fs::rename(&partial, &target) {
                let _ = fs::rename(&backup, &target);
                return Err(e.into());
            }
        } else {
            fs::rename(&partial, &target)?;
        }
        Ok(target.canonicalize()?)
    }

    fn asr_files(&self, model: &Model, download: bool) -> Result<Vec<PathBuf>> {
        let roots = model.roots(&self.profile);
        let mut paths = vec![];
        for &asset in model.files {
            self.check()?;
            let mut found = None;
            for dir in &roots {
                let path = dir.join(asset.0);
                if self.verify_asset(&path, asset)? {
                    found = Some(path.canonicalize()?);
                    break;
                }
            }
            if let Some(path) = found {
                paths.push(path);
            } else {
                ensure!(
                    download,
                    "{} 缺少可用的 {}，请在文件工具中下载并校验。",
                    model.name,
                    asset.0
                );
                paths.push(self.fetch_asset(model, asset)?);
            }
        }
        Ok(paths)
    }
    pub(super) fn run_helper(&self, cmd: &mut Command) -> Result<String> {
        let out = tempfile::NamedTempFile::new()?;
        let mut child = cmd
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(out.reopen()?)
            .spawn()?;
        let start = std::time::Instant::now();
        loop {
            if self.check().is_err() || start.elapsed().as_secs() > 3600 {
                let _ = child.kill();
                let _ = child.wait();
                bail!("转写已取消或超时")
            }
            if let Some(status) = child.try_wait()? {
                ensure!(status.success(), "本机音频解码或转写失败");
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100))
        }
        Ok(fs::read_to_string(out.path())?.trim().to_owned())
    }
    pub(super) fn audio_files(&self, files: &[PathBuf], v: &Value) -> Result<Value> {
        let runtime = self.resources.join("qwen-asr");
        ensure!(self.speech_engine(), "未附带本机转写引擎");
        let dir = tempfile::tempdir()?;
        let weights = dir.path().join("model");
        fs::create_dir(&weights)?;
        let model = self
            .local_model()?
            .context("请在文件工具中选用已下载的本机语音模型。")?;
        for ((name, _, _), src) in model.files.iter().zip(self.asr_files(model, false)?) {
            #[cfg(unix)]
            std::os::unix::fs::symlink(src, weights.join(name))?;
            #[cfg(not(unix))]
            fs::hard_link(src, weights.join(name))?;
        }
        let mut text = get(v, "message").to_owned();
        for (i, source) in files.iter().enumerate() {
            (self.progress)(&format!("本机转写 {}/{}", i + 1, files.len()));
            let wave = dir.path().join(format!("{i}.wav"));
            self.run_helper(
                Command::new(runtime.join("qwen-decode"))
                    .arg(source)
                    .arg(&wave),
            )?;
            let part = self.run_helper(
                Command::new(runtime.join("qwen-asr"))
                    .arg("-d")
                    .arg(&weights)
                    .arg("-i")
                    .arg(&wave)
                    .args(["-S", "25", "--silent", "--language", "Chinese"]),
            )?;
            ensure!(!part.is_empty(), "未识别到讲话");
            if !text.is_empty() {
                text.push('\n')
            }
            text.push_str(&part)
        }
        Ok(json!({"fields":{"message":text},"message":"已在本机完成转写，请核对"}))
    }
    pub(super) fn transcribe(&self, audio: &str, v: &Value) -> Result<Value> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("本次录音.wav");
        fs::write(&path, STANDARD.decode(audio)?)?;
        self.route_audio(&[path], v)
    }
}
