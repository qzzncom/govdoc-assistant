use super::*;
use flate2::{Compression, bufread::GzDecoder, write::GzEncoder};
use std::io::{Cursor, Read, Write};
use tempfile::NamedTempFile;

const MAX_BYTES: u64 = 4 * 1024 * 1024;
const MAX_BATCH: u64 = 16 * 1024 * 1024;
const MAX_COUNT: usize = 64;
const ALLOWED: &[&str] = &[
    "manifest.json",
    "SKILL.md",
    "rules.json",
    "marketplace.json",
    "learning.json",
    "organization.json",
    "NOTICE",
    "evals/cases.jsonl",
    "evals/rubric.json",
    "integrity.json",
    "signature.json",
];

fn limited(reader: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut data)
        .context("文件损坏或压缩格式不正确")?;
    ensure!(data.len() as u64 <= limit, "技能包超过大小限制");
    Ok(data)
}

// Read regular text entries in memory only. Package entries never become filesystem paths.
pub(super) fn unpack(bytes: &[u8]) -> Result<Files> {
    let raw;
    let bytes = if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut decoder = GzDecoder::new(bytes);
        raw = limited(&mut decoder, MAX_BYTES * 2)?;
        ensure!(decoder.into_inner().is_empty(), "技能包尾部存在额外数据");
        &raw[..]
    } else {
        bytes
    };
    let mut tar = tar::Archive::new(bytes);
    let mut files = Files::new();
    for entry in tar.entries()?.raw(true) {
        let mut entry = entry.context("无法解析技能包目录")?;
        ensure!(
            entry.header().entry_type().is_file(),
            "仅允许技能包中的普通文本文件"
        );
        let path = entry.path_bytes();
        let path = std::str::from_utf8(&path)?;
        let name = path.strip_prefix("./").unwrap_or(path);
        ensure!(ALLOWED.contains(&name), "包含未获允许的文件");
        ensure!(!files.contains_key(name), "技能包中存在重复文件");
        let name = name.to_string();
        let text = String::from_utf8(limited(&mut entry, MAX_BYTES)?)
            .context("技能文件需要使用 UTF-8 编码")?;
        ensure!(text.len() as u64 == entry.size(), "技能文件不完整");
        files.insert(name, text);
    }
    Ok(files)
}

pub(super) fn pack(files: &Files) -> Result<Vec<u8>> {
    let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::default()));
    for (name, text) in files {
        let mut header = tar::Header::new_ustar();
        header.set_size(text.len() as u64);
        header.set_mode(0o600);
        header.set_cksum();
        tar.append_data(&mut header, name, text.as_bytes())?;
    }
    Ok(tar.into_inner()?.finish()?)
}

pub(super) fn write(dir: &Path, title: &str, files: &Files) -> Result<PathBuf> {
    ensure!(dir.is_dir(), "请选择保存目录");
    let name = title
        .chars()
        .map(|c| {
            if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(48)
        .collect::<String>();
    let name = name.trim_matches([' ', '.']);
    let stem = if name.is_empty() {
        "写作规则"
    } else {
        name
    };
    let mut tmp = NamedTempFile::new_in(dir).context("无法在该目录中创建文件")?;
    tmp.write_all(&pack(files)?)?;
    tmp.as_file().sync_all()?;
    for n in 1..=1000 {
        let filename = if n == 1 {
            format!("{stem}.qzznskill")
        } else {
            format!("{stem} ({n}).qzznskill")
        };
        let destination = dir.join(filename);
        match tmp.persist_noclobber(&destination) {
            Ok(_) => return Ok(destination),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => tmp = e.file,
            Err(e) => return Err(e.error).context("无法保存技能包"),
        }
    }
    bail!("同名文件过多，请选择其他目录")
}

fn invalid(name: &str, err: anyhow::Error) -> Value {
    json!({"title":"无法导入","file":name,"body":"","note":err.to_string(),"official":false,"ready":false})
}

fn has_ext(name: &str, ext: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case(ext))
}

impl Service {
    fn read_packages(
        &self,
        path: &Path,
        name: &str,
        rows: &mut Vec<Value>,
        remaining: &mut u64,
    ) -> Result<()> {
        let zip = has_ext(name, "zip");
        ensure!(
            zip || has_ext(name, "qzznskill"),
            "请选择 .qzznskill 技能包或 ZIP 合集"
        );
        ensure!(path.is_file(), "找不到技能包文件");
        let data = limited(
            fs::File::open(path).context("无法读取技能包")?,
            if zip {
                MAX_BATCH
            } else {
                MAX_BYTES.min(*remaining)
            },
        )?;
        if !zip {
            *remaining -= data.len() as u64;
            rows.push(inspect(name, &unpack(&data)?)?);
            return Ok(());
        }

        let mut archive = zip::ZipArchive::new(Cursor::new(data)).context("ZIP 合集损坏")?;
        ensure!(archive.len() <= 256, "ZIP 合集中的文件过多");
        let before = rows.len();
        for i in 0..archive.len() {
            self.check()?;
            let entry = archive
                .by_index(i)
                .context("无法读取 ZIP 文件，请检查是否加密")?;
            if !has_ext(entry.name(), "qzznskill") {
                continue;
            }
            ensure!(rows.len() < MAX_COUNT, "每次最多预览 64 个技能包");
            let source = format!("{} / {}", name, cut(entry.name(), 180));
            let result = (|| {
                ensure!(
                    entry.is_file() && entry.enclosed_name().is_some(),
                    "ZIP 中的文件路径无效"
                );
                ensure!(
                    entry.size() <= MAX_BYTES.min(*remaining),
                    "技能包超过大小限制"
                );
                let bytes = limited(entry, MAX_BYTES.min(*remaining))?;
                *remaining -= bytes.len() as u64;
                inspect(&source, &unpack(&bytes)?)
            })();
            rows.push(result.unwrap_or_else(|e| invalid(&source, e)));
        }
        ensure!(rows.len() > before, "ZIP 中没有找到 .qzznskill 文件");
        Ok(())
    }

    pub(super) fn preview_packages(&self, paths: &[PathBuf]) -> Result<Vec<Value>> {
        ensure!(
            (1..=MAX_COUNT).contains(&paths.len()),
            "请每次选择 1 至 64 个文件"
        );
        let mut rows = vec![];
        let mut remaining = MAX_BATCH;
        for path in paths {
            self.check()?;
            ensure!(rows.len() < MAX_COUNT, "每次最多预览 64 个技能包");
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if let Err(e) = self.read_packages(path, &name, &mut rows, &mut remaining) {
                self.check()?;
                ensure!(rows.len() < MAX_COUNT, "每次最多预览 64 个技能包");
                rows.push(invalid(&name, e));
            }
        }
        Ok(rows)
    }
}
