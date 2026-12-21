use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const INTEGRITY: &str = "integrity.json";
const SIGNATURE: &str = "signature.json";
const OFFICIAL_PUBLISHER: &str = "qzzn.com";
const OFFICIAL_KEY_ID: &str = "qzzn-official-2026-01";
const OFFICIAL_KEY_PEM: &str =
    include_str!("../../../../../skills/keys/qzzn-official-2026-01-public.pem");

pub(super) fn verify(files: &BTreeMap<String, String>, manifest: &Value) -> Result<bool> {
    let marketplace = files
        .get("marketplace.json")
        .map(|raw| serde_json::from_str::<Value>(raw).context("技能包的发布者信息无效"))
        .transpose()?
        .unwrap_or_default();
    let id = manifest["id"].as_str().unwrap_or_default().trim();
    let claims_official = id.starts_with("qzzn.skill.official.")
        || [
            &manifest["publisher"],
            &manifest["publisherId"],
            &marketplace["publisher"],
        ]
        .into_iter()
        .filter_map(Value::as_str)
        .any(|publisher| {
            publisher.contains("求知指南") || publisher.to_ascii_lowercase().contains("qzzn")
        });

    let (integrity, smeta): (Value, Value) = match (files.get(INTEGRITY), files.get(SIGNATURE)) {
        (None, None) => {
            ensure!(!claims_official, "官方技能包必须包含可验证的数字签名");
            return Ok(false);
        }
        (Some(integrity), Some(smeta)) => (
            serde_json::from_str(integrity).context("完整性清单 JSON 无效")?,
            serde_json::from_str(smeta).context("签名文件 JSON 无效")?,
        ),
        _ => anyhow::bail!("技能包签名文件不完整"),
    };
    ensure!(
        integrity["format"] == "qzzn-skill-integrity"
            && integrity["schemaVersion"] == 1
            && integrity
                .as_object()
                .is_some_and(|object| object.len() == 7)
            && smeta["format"] == "qzzn-skill-signature"
            && smeta["schemaVersion"] == 1
            && smeta["algorithm"] == "Ed25519",
        "技能包签名格式或版本不受支持"
    );
    ensure!(
        smeta["payload"] == INTEGRITY
            && smeta["publisherId"] == integrity["publisherId"]
            && smeta["keyId"] == integrity["keyId"],
        "技能包签名身份与完整性清单不一致"
    );
    ensure!(
        smeta["publisherId"] == OFFICIAL_PUBLISHER && smeta["keyId"] == OFFICIAL_KEY_ID,
        "技能包签名密钥或发布者不受信任"
    );
    let version = manifest["releaseVersion"]
        .as_str()
        .unwrap_or_default()
        .trim();
    ensure!(
        !id.is_empty()
            && !version.is_empty()
            && integrity["packageId"] == id
            && integrity["releaseVersion"] == version,
        "技能包身份或版本与签名不一致"
    );

    let expected = integrity["files"]
        .as_object()
        .context("签名未包含文件清单")?;
    let content = files
        .iter()
        .filter(|(name, _)| !matches!(name.as_str(), INTEGRITY | SIGNATURE));
    ensure!(
        expected.len() == content.clone().count(),
        "技能包文件与签名覆盖范围不一致"
    );
    for (name, text) in content {
        let digest = expected
            .get(name)
            .and_then(Value::as_str)
            .with_context(|| format!("签名未覆盖技能包文件：{name}"))?;
        ensure!(
            digest == format!("sha256:{:x}", Sha256::digest(text.as_bytes())),
            "技能包文件内容已被修改：{name}"
        );
    }

    // The embedded Ed25519 public key is a DER SubjectPublicKeyInfo inside PEM.
    // ring expects its raw 32-byte public-key field.
    const ED25519_SPKI_PREFIX: &[u8] = b"\x30\x2a\x30\x05\x06\x03\x2b\x65\x70\x03\x21\x00";
    let pem_body = OFFICIAL_KEY_PEM
        .lines()
        .nth(1)
        .context("内置签名公钥缺失")?;
    let spki = STANDARD.decode(pem_body).context("内置签名公钥编码无效")?;
    let key = spki
        .strip_prefix(ED25519_SPKI_PREFIX)
        .filter(|key| key.len() == 32)
        .context("内置 Ed25519 公钥格式无效")?;
    let signature = STANDARD
        .decode(smeta["signature"].as_str().context("签名值缺失")?)
        .context("签名值不是有效的 Base64")?;
    let mut payload = String::new();
    canonical_json(&integrity, &mut payload)?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(payload.as_bytes(), &signature)
        .map_err(|_| anyhow::anyhow!("Ed25519 签名验证失败"))?;
    Ok(true)
}

fn canonical_json(value: &Value, out: &mut String) -> Result<()> {
    if let Some(object) = value.as_object() {
        let mut members: Vec<_> = object.iter().collect();
        // JavaScript sorts string keys as UTF-16 code units.
        members.sort_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
        out.push('{');
        for (index, (key, value)) in members.into_iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&serde_json::to_string(key)?);
            out.push(':');
            canonical_json(value, out)?;
        }
        out.push('}');
    } else {
        out.push_str(&serde_json::to_string(value)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    fn official_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills/official")
    }

    fn official_files(dir: &Path) -> Result<BTreeMap<String, String>> {
        let integrity = fs::read_to_string(dir.join(INTEGRITY))?;
        let coverage: Value = serde_json::from_str(&integrity)?;
        let mut files = BTreeMap::new();
        for name in coverage["files"]
            .as_object()
            .context("官方样本没有文件清单")?
            .keys()
        {
            files.insert(name.clone(), fs::read_to_string(dir.join(name))?);
        }
        files.insert(INTEGRITY.into(), integrity);
        files.insert(SIGNATURE.into(), fs::read_to_string(dir.join(SIGNATURE))?);
        Ok(files)
    }

    #[test]
    fn official_directories_interoperate_with_the_typescript_signer() -> Result<()> {
        let mut seen = 0;
        for entry in fs::read_dir(official_dir())? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                let files = official_files(&entry.path())?;
                let manifest = serde_json::from_str(&files["manifest.json"])?;
                assert!(
                    verify(&files, &manifest)
                        .with_context(|| entry.path().display().to_string())?
                );
                seen += 1;
            }
        }
        assert!(seen > 0);
        Ok(())
    }

    #[test]
    fn damaged_coverage_hashes_signed_metadata_and_signatures_are_rejected() -> Result<()> {
        let files = official_files(&official_dir().join("meeting-minutes-actions"))?;
        let manifest = serde_json::from_str(&files["manifest.json"])?;
        let mut changed = files.clone();
        changed.insert("organization.json".into(), "{}".into());
        assert!(verify(&changed, &manifest).is_err());

        let mut changed = files.clone();
        changed.remove("rules.json");
        assert!(verify(&changed, &manifest).is_err());

        let mut changed = files.clone();
        let modified = "篡改后的写作规则";
        changed.insert("SKILL.md".into(), modified.into());
        assert!(
            verify(&changed, &manifest)
                .unwrap_err()
                .to_string()
                .contains("被修改")
        );
        let mut integrity: Value = serde_json::from_str(&changed[INTEGRITY])?;
        integrity["files"]["SKILL.md"] = json!(format!("sha256:{:x}", Sha256::digest(modified)));
        changed.insert(INTEGRITY.into(), integrity.to_string());
        assert!(
            verify(&changed, &manifest)
                .unwrap_err()
                .to_string()
                .contains("签名验证失败")
        );

        let mut changed = files.clone();
        let mut signature: Value = serde_json::from_str(&files[SIGNATURE])?;
        signature["algorithm"] = json!("unknown");
        changed.insert(SIGNATURE.into(), signature.to_string());
        assert!(verify(&changed, &manifest).is_err());

        signature["algorithm"] = json!("Ed25519");
        signature["signature"] = json!(STANDARD.encode([0_u8; 64]));
        changed.insert(SIGNATURE.into(), signature.to_string());
        assert!(verify(&changed, &manifest).is_err());

        changed.remove(SIGNATURE);
        assert!(verify(&changed, &manifest).is_err());
        changed.remove(INTEGRITY);
        assert!(verify(&changed, &manifest).is_err());
        Ok(())
    }

    #[test]
    fn only_unsigned_packages_without_official_claims_are_admitted() -> Result<()> {
        let manifest = json!({"id":"qzzn.skill.user.example","releaseVersion":"1.0.0"});
        let mut files = BTreeMap::from([("manifest.json".into(), manifest.to_string())]);
        assert!(!verify(&files, &manifest)?);
        files.insert(
            "marketplace.json".into(),
            json!({"publisher":"QZZN.COM"}).to_string(),
        );
        assert!(verify(&files, &manifest).is_err());
        Ok(())
    }
}
