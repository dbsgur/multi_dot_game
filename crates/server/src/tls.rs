use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use sha2::{Digest, Sha256};
use wtransport::Identity;
use wtransport::tls::WEBTRANSPORT_ALPN;

use crate::config::TlsFiles;

/// 브라우저는 해시로 확인하는 인증서의 유효 기간이 14일을 넘으면 거절한다.
const SELF_SIGNED_DAYS: u32 = 14;

/// 인증서와 비밀 키.
#[derive(PartialEq)]
pub struct Certificate {
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
}

impl Certificate {
    pub fn read(files: &TlsFiles) -> Result<Self> {
        let cert = std::fs::read(&files.cert)
            .with_context(|| format!("{} 읽기 실패", files.cert.display()))?;
        let key = std::fs::read(&files.key)
            .with_context(|| format!("{} 읽기 실패", files.key.display()))?;
        let chain = CertificateDer::pem_slice_iter(&cert)
            .collect::<Result<Vec<_>, _>>()
            .with_context(|| format!("{} 형식 오류", files.cert.display()))?;
        ensure!(
            !chain.is_empty(),
            "{}에 인증서가 없습니다",
            files.cert.display()
        );
        let key = PrivateKeyDer::from_pem_slice(&key)
            .with_context(|| format!("{} 형식 오류", files.key.display()))?;
        Ok(Self { chain, key })
    }

    /// 개발용 ECDSA P-256 인증서.
    pub fn self_signed() -> Result<Self> {
        let identity = Identity::self_signed_builder()
            .subject_alt_names(["localhost", "127.0.0.1", "::1"])
            .from_now_utc()
            .validity_days(SELF_SIGNED_DAYS)
            .build()?;
        let chain = identity
            .certificate_chain()
            .as_slice()
            .iter()
            .map(|cert| CertificateDer::from(cert.der().to_vec()))
            .collect();
        let key = PrivateKeyDer::try_from(identity.private_key().secret_der().to_vec())
            .map_err(anyhow::Error::msg)?;
        Ok(Self { chain, key })
    }

    /// 브라우저의 `serverCertificateHashes`에 넣는 값.
    pub fn sha256_base64(&self) -> String {
        STANDARD.encode(Sha256::digest(&self.chain[0]))
    }

    pub fn for_http(&self) -> Result<Arc<rustls::ServerConfig>> {
        Ok(Arc::new(self.config(&[b"h2", b"http/1.1"])?))
    }

    pub fn for_web_transport(&self) -> Result<rustls::ServerConfig> {
        self.config(&[WEBTRANSPORT_ALPN])
    }

    fn config(&self, protocols: &[&[u8]]) -> Result<rustls::ServerConfig> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let mut config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(self.chain.clone(), self.key.clone_key())
            .context("인증서와 비밀 키가 맞지 않습니다")?;
        config.alpn_protocols = protocols.iter().map(|p| p.to_vec()).collect();
        Ok(config)
    }
}
