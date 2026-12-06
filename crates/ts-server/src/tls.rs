//! v31's HTTPS (`--ssl-certificate`, `--ssl-certificate-key`, http_server.cpp:114, 1220): the API served over
//! TLS 1.2 and 1.3, the certificate and key read again from disk every `ssl-refresh-interval-seconds` (a
//! renewed certificate is picked up without a restart; connections already open keep theirs).

use axum::extract::connect_info::Connected;
use axum::serve::{IncomingStream, Listener};
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls;
use tokio_rustls::server::TlsStream;

/// The certificate in use, swapped when the files change.
#[derive(Debug)]
pub struct Certificates {
    cert: PathBuf,
    key: PathBuf,
    current: RwLock<Arc<CertifiedKey>>,
}

fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

fn load(cert: &PathBuf, key: &PathBuf) -> Result<Arc<CertifiedKey>, String> {
    let chain: Vec<CertificateDer<'static>> =
        CertificateDer::pem_file_iter(cert).and_then(std::iter::Iterator::collect::<Result<Vec<_>, _>>).map_err(
            |e| format!("An error occurred while trying to load server certificate file: {} ({e})", cert.display()),
        )?;
    if chain.is_empty() {
        return Err(format!("An error occurred while trying to load server certificate file: {}", cert.display()));
    }
    let key_der = PrivateKeyDer::from_pem_file(key)
        .map_err(|e| format!("An error occurred while trying to load server key file: {} ({e})", key.display()))?;
    let signing = provider()
        .key_provider
        .load_private_key(key_der)
        .map_err(|e| format!("An error occurred while trying to load server key file: {} ({e})", key.display()))?;
    let ck = CertifiedKey::new(chain, signing);
    ck.keys_match().map_err(|e| format!("The server certificate and key do not match: {e}"))?;
    Ok(Arc::new(ck))
}

impl Certificates {
    pub fn open(cert: &str, key: &str) -> Result<Arc<Certificates>, String> {
        let (cert, key) = (PathBuf::from(cert), PathBuf::from(key));
        let current = load(&cert, &key)?;
        Ok(Arc::new(Certificates { cert, key, current: RwLock::new(current) }))
    }

    /// v31 `on_ssl_refresh_timeout`: the files read again; a failure keeps the certificate in use.
    pub fn refresh(&self) {
        eprintln!("Refreshing SSL certs from disk.");
        match load(&self.cert, &self.key) {
            Ok(k) => *self.current.write().expect("certificates") = k,
            Err(e) => eprintln!("SSL cert refresh failed. {e}"),
        }
    }

    /// Refreshes every `every` until the process ends.
    pub fn refresh_every(self: &Arc<Self>, every: Duration) {
        if every.is_zero() {
            return;
        }
        let me = self.clone();
        std::thread::Builder::new()
            .name("ssl-refresh".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(every);
                    me.refresh();
                }
            })
            .expect("ssl refresh thread");
    }

    /// The acceptor: TLS 1.2 and 1.3 (v31 turns SSLv2/3, TLS 1.0 and 1.1 off), HTTP/2 or HTTP/1.1.
    pub fn acceptor(self: &Arc<Self>) -> Result<TlsAcceptor, String> {
        let mut config = rustls::ServerConfig::builder_with_provider(provider())
            .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
            .map_err(|e| e.to_string())?
            .with_no_client_auth()
            .with_cert_resolver(self.clone());
        config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
        Ok(TlsAcceptor::from(Arc::new(config)))
    }
}

impl ResolvesServerCert for Certificates {
    fn resolve(&self, _hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        Some(self.current.read().expect("certificates").clone())
    }
}

/// The API's listener over TLS: connections are accepted at once, each handshake runs on its own (a slow client
/// does not hold the others back) and the connection is handed over once it is done.
pub struct TlsListener {
    rx: tokio::sync::mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
    local: SocketAddr,
}

impl TlsListener {
    pub fn new(tcp: TcpListener, acceptor: TlsAcceptor) -> std::io::Result<TlsListener> {
        let local = tcp.local_addr()?;
        let (tx, rx) = tokio::sync::mpsc::channel(256);
        tokio::spawn(async move {
            loop {
                let (stream, addr) = match tcp.accept().await {
                    Ok(x) => x,
                    Err(e) => {
                        eprintln!("accept: {e}");
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        continue;
                    }
                };
                let (acceptor, tx) = (acceptor.clone(), tx.clone());
                tokio::spawn(async move {
                    let _ = stream.set_nodelay(true);
                    if let Ok(Ok(tls)) = tokio::time::timeout(Duration::from_secs(60), acceptor.accept(stream)).await {
                        let _ = tx.send((tls, addr)).await;
                    }
                });
            }
        });
        Ok(TlsListener { rx, local })
    }
}

impl Listener for TlsListener {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.rx.recv().await {
            Some(x) => x,
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        Ok(self.local)
    }
}

/// The client's address on a TLS connection (copied into `ConnectInfo<SocketAddr>` by `dispatch`).
#[derive(Clone, Copy, Debug)]
pub struct ClientAddr(pub SocketAddr);

impl Connected<IncomingStream<'_, TlsListener>> for ClientAddr {
    fn connect_info(stream: IncomingStream<'_, TlsListener>) -> Self {
        ClientAddr(*stream.remote_addr())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn missing_files_are_reported_as_v31() {
        let e = super::Certificates::open("/nonexistent/cert.pem", "/nonexistent/key.pem").unwrap_err();
        assert!(e.starts_with("An error occurred while trying to load server certificate file: /nonexistent/cert.pem"));
    }
}
