//! The caller obtains consent, resolves the credential and audits the operation.
//! Only a newly encoded audio segment leaves the device.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    io::{self, Cursor, Read, Seek, SeekFrom},
    process::Command,
    sync::mpsc,
    time::Duration,
};

#[derive(Clone)]
enum SpeechApi {
    DeepSeek,
    Bailian(String),
}

pub(super) fn speech_model(base: &str) -> Option<&'static str> {
    ["deepseek-asr", "qwen3-asr-flash"]
        .into_iter()
        .find(|id| SpeechApi::resolve(base, id).is_ok())
}

impl SpeechApi {
    fn resolve(base: &str, model: &str) -> Result<Self> {
        let url = url::Url::parse(base.trim()).context("语音服务地址无效")?;
        ensure!(
            url.scheme() == "https"
                && url.port().is_none()
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none(),
            "云端转写需要官方 HTTPS 服务地址"
        );
        let host = url.host_str().unwrap_or_default();
        let path = url.path().trim_end_matches('/');
        let beijing = host == "dashscope.aliyuncs.com"
            || host
                .strip_suffix(".cn-beijing.maas.aliyuncs.com")
                .is_some_and(|id| {
                    !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                });
        match model {
            "deepseek-asr" if host == "api.deepseek.com" && matches!(path, "" | "/v1") => {
                Ok(Self::DeepSeek)
            }
            "qwen3-asr-flash" if beijing && path == "/compatible-mode/v1" => Ok(Self::Bailian(
                format!("https://{host}/compatible-mode/v1/chat/completions"),
            )),
            _ => bail!("语音识别服务与模型不匹配，请选择 DeepSeek 官方或阿里云百炼北京地域"),
        }
    }

    fn frame_limit(&self, rate: usize) -> usize {
        // Leave space for WAV headers and, for Bailian, the Base64 data URI and JSON envelope.
        let (seconds, bytes) = match self {
            Self::DeepSeek => (120, 8 * 1024 * 1024),
            Self::Bailian(_) => (300, 7_200_000),
        };
        (rate * seconds).min((bytes - 128) / 2)
    }

    fn submit(
        &self,
        agent: ureq::Agent,
        secret: String,
        wave: Vec<u8>,
        stop: Arc<AtomicBool>,
    ) -> Result<String> {
        let (endpoint, content_type, bytes) = match self {
            Self::DeepSeek => {
                // https://api-docs.deepseek.com/zh-cn/guides/asr/
                let boundary = uid();
                let mut bytes = format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
                ).into_bytes();
                bytes.extend_from_slice(&wave);
                bytes.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
                (
                    "https://api.deepseek.com/v1/tools/asr",
                    format!("multipart/form-data; boundary={boundary}"),
                    bytes,
                )
            }
            Self::Bailian(endpoint) => {
                // https://help.aliyun.com/zh/model-studio/qwen-asr-api-reference
                let mut data = String::from("data:audio/wav;base64,");
                STANDARD.encode_string(&wave, &mut data);
                let request = json!({
                    "model": "qwen3-asr-flash",
                    "messages": [{"role": "user", "content": [
                        {"type": "input_audio", "input_audio": {"data": data}}
                    ]}],
                    "stream": false,
                    "asr_options": {"enable_itn": true}
                });
                (
                    endpoint.as_str(),
                    "application/json".into(),
                    serde_json::to_vec(&request)?,
                )
            }
        };
        drop(wave);
        ensure!(!stop.load(Ordering::Relaxed), "已停止转写");
        let size = bytes.len();
        let upload = Upload {
            data: Cursor::new(bytes),
            stop,
        };
        let mut response = agent
            .post(endpoint)
            .header("Authorization", format!("Bearer {secret}"))
            .header("Content-Type", content_type)
            .header("Content-Length", size.to_string())
            .send(ureq::SendBody::from_owned_reader(upload))
            .map_err(|_| anyhow::anyhow!("连接语音服务失败或超时，请检查网络"))?;
        let status = response.status();
        if !status.is_success() {
            let reason = match status.as_u16() {
                401 | 403 => "请检查密钥及语音服务权限",
                402 => "请检查服务账户余额",
                408 | 504 => "上传或识别超时",
                413 => "单段音频过大",
                429 | 503 => "服务繁忙，请稍后重试",
                _ => "请检查语音服务配置",
            };
            bail!("语音识别失败（HTTP {}），{reason}", status.as_u16())
        }
        let payload: Value = response
            .body_mut()
            .with_config()
            .limit(1024 * 1024)
            .read_json()
            .map_err(|_| anyhow::anyhow!("语音服务未返回有效结果"))?;
        let text = match self {
            Self::DeepSeek => &payload["text"],
            Self::Bailian(_) => &payload["choices"][0]["message"]["content"],
        };
        Ok(text
            .as_str()
            .context("语音服务响应中缺少转写文本")?
            .trim()
            .to_owned())
    }
}

// A per-upload latch stays cancelled even when the desktop starts another task.
struct Upload {
    data: Cursor<Vec<u8>>,
    stop: Arc<AtomicBool>,
}

impl Read for Upload {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(io::Error::other("已停止上传"));
        }
        self.data.read(buf)
    }
}

// Split in a pause of at least 300 ms in the last eight seconds, but don't
// create an extra request or discard samples if there is no suitable pause.
fn split_at_pause(pcm: &[u8], rate: usize, spare: usize) -> usize {
    let window = rate * 3 / 10;
    let mut quiet = 0;
    let frames = pcm.len() / 2;
    for (i, pair) in pcm
        .chunks_exact(2)
        .rev()
        .take(spare.min(rate * 8))
        .enumerate()
    {
        if i16::from_le_bytes([pair[0], pair[1]]).unsigned_abs() < 550 {
            quiet += 1;
            if quiet == window {
                return frames - i - 1 + window / 2;
            }
        } else {
            quiet = 0;
        }
    }
    frames
}

// Both the native recorder and qwen-decode emit this standard WAV layout.
// Other containers and WAV layouts must go through the local decoder first.
struct Pcm {
    file: fs::File,
    header: [u8; 44],
    rate: usize,
    stride: usize,
    frames: usize,
}

impl Pcm {
    fn open(path: &Path) -> Result<Self> {
        let mut file = fs::File::open(path)?;
        let mut header = [0u8; 44];
        file.read_exact(&mut header)?;
        let word = |i: usize| {
            u32::from_le_bytes([header[i], header[i + 1], header[i + 2], header[i + 3]]) as usize
        };
        let rate = word(24);
        let bytes = word(40);
        let channels = u16::from_le_bytes([header[22], header[23]]) as usize;
        let stride = channels * 2;
        ensure!(
            &header[..4] == b"RIFF"
                && &header[8..16] == b"WAVEfmt "
                && word(16) == 16
                && header[20..22] == [1, 0]
                && matches!(channels, 1 | 2)
                && matches!(rate, 8000 | 16000 | 22050 | 24000 | 32000 | 44100 | 48000)
                && word(28) == rate * stride
                && header[32..34] == [stride as u8, 0]
                && header[34..36] == [16, 0]
                && &header[36..40] == b"data"
                && bytes > 0
                && bytes % stride == 0
                && bytes as u64 + 44 <= file.metadata()?.len(),
            "未找到有效的 16 位 PCM 音轨"
        );
        // Regenerate the mono format fields, including for stereo input.
        header[22..24].copy_from_slice(&1u16.to_le_bytes());
        header[28..32].copy_from_slice(&((rate * 2) as u32).to_le_bytes());
        header[32..34].copy_from_slice(&2u16.to_le_bytes());
        Ok(Self {
            file,
            header,
            rate,
            stride,
            frames: bytes / stride,
        })
    }

    fn segment(&mut self, start: usize, limit: usize, spare: usize) -> Result<Vec<u8>> {
        let left = self.frames - start;
        // Don't leave a sub-second fragment when the duration barely exceeds the limit.
        let count = if left > limit {
            limit.min(left - self.rate * 3)
        } else {
            left
        };
        let mut wave = vec![0; 44 + count * self.stride];
        self.file
            .seek(SeekFrom::Start(44 + (start * self.stride) as u64))?;
        self.file
            .read_exact(&mut wave[44..])
            .context("读取音频失败，请检查文件是否完整")?;
        if self.stride == 4 {
            // DeepSeek only recognizes the left channel of stereo WAV.
            for i in 0..count {
                let src = 44 + i * 4;
                let l = i16::from_le_bytes([wave[src], wave[src + 1]]) as i32;
                let r = i16::from_le_bytes([wave[src + 2], wave[src + 3]]) as i32;
                let dst = 44 + i * 2;
                wave[dst..dst + 2].copy_from_slice(&(((l + r) / 2) as i16).to_le_bytes());
            }
            wave.truncate(44 + count * 2);
        }
        if left > limit {
            let length =
                split_at_pause(&wave[44..], self.rate, spare.saturating_sub(limit - count));
            wave.truncate(44 + length * 2);
        }
        let bytes = (wave.len() - 44) as u32;
        wave[..44].copy_from_slice(&self.header);
        wave[4..8].copy_from_slice(&(bytes + 36).to_le_bytes());
        wave[40..44].copy_from_slice(&bytes.to_le_bytes());
        Ok(wave)
    }
}

impl Service {
    pub(super) fn cloud_audio(
        &self,
        files: &[PathBuf],
        v: &Value,
        base: &str,
        model: &str,
        secret: &str,
    ) -> Result<Value> {
        let api = SpeechApi::resolve(base, model)?;
        let secret = secret.trim();
        ensure!(!secret.is_empty(), "请先保存语音服务密钥");
        ensure!(!files.is_empty(), "请选择音视频文件");
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .https_only(true)
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_global(Some(Duration::from_secs(600)))
            .build()
            .into();
        let mut text = get(v, "message").to_owned();
        for (i, source) in files.iter().enumerate() {
            self.check()?;
            let file_label = format!("音频 {}/{}", i + 1, files.len());
            ensure!(source.is_file(), "{file_label} 不是可读取的文件");
            let dir = tempfile::tempdir()?;
            let mut pcm = match Pcm::open(source) {
                Ok(data) => data,
                Err(_) => {
                    let decoder = self.resources.join("qwen-asr/qwen-decode");
                    ensure!(
                        decoder.is_file(),
                        "此格式需要本机解码器，请使用 16 位 PCM WAV 文件"
                    );
                    let path = dir.path().join("decoded.wav");
                    (self.progress)(&format!("{file_label} · 正在本机解码"));
                    self.run_helper(Command::new(decoder).arg(source).arg(&path))?;
                    Pcm::open(&path)?
                }
            };
            let limit = api.frame_limit(pcm.rate);
            let parts = pcm.frames.div_ceil(limit);
            let mut start = 0;
            let before = text.len();
            for part in 0..parts {
                self.check()?;
                let spare = (parts - part) * limit - (pcm.frames - start);
                let wave = pcm.segment(start, limit, spare)?;
                start += (wave.len() - 44) / 2;
                let stage = format!("{file_label} · 云端转写 {}/{parts}", part + 1);
                (self.progress)(&stage);
                let transcript = self
                    .upload_segment(&api, &agent, secret, wave)
                    .map_err(|e| anyhow::anyhow!("{stage}，{e}"))?;
                self.check()?;
                if !transcript.is_empty() {
                    if !text.is_empty() && !text.ends_with('\n') {
                        text.push('\n');
                    }
                    text.push_str(&transcript);
                }
            }
            ensure!(
                text.len() > before,
                "{file_label} 未识别到讲话，请检查录音内容"
            );
        }
        Ok(json!({"fields":{"message":text},"message":"已完成云端转写，请核对人名、日期和数字。"}))
    }

    fn upload_segment(
        &self,
        api: &SpeechApi,
        agent: &ureq::Agent,
        secret: &str,
        wave: Vec<u8>,
    ) -> Result<String> {
        self.check()?;
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let (api, agent, key) = (api.clone(), agent.clone(), secret.to_owned());
        std::thread::Builder::new().spawn(move || {
            let _ = tx.send(api.submit(agent, key, wave, flag));
        })?;
        loop {
            if self.cancel.load(Ordering::Relaxed) {
                stop.store(true, Ordering::Relaxed);
                bail!("转写已停止，已发出的请求仍可能计费")
            }
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(result) => return result,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => bail!("转写线程意外结束"),
            }
        }
    }
}
