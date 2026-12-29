//! Connections that nobody in between can read, or take the place of somebody we trust.
use crate::cert::Me;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::Resumption;
use rustls::crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::server::NoServerSessionStorage;
use rustls::version::{TLS12, TLS13};
use rustls::{CertificateError, ClientConfig, ClientConnection, Connection, DigitallySignedStruct, DistinguishedName, ServerConfig, ServerConnection, SignatureScheme};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{IpAddr, Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long somebody may take to answer while a connection is made.
pub const PATIENCE: Duration = Duration::from_secs(10);

/// Who has the first word. It is not the one who has opened the connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum First {
    We,
    They,
}

pub fn bad(why: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, why)
}
fn crypto() -> Arc<CryptoProvider> {
    // It is called outdated because a computer that does not exist yet could read along one day.
    #[allow(deprecated)]
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Lets in the one we trust, by their certificate and nothing else. If nobody is named it lets in anybody: then the user
/// compares the codes on both screens.
#[derive(Debug)]
struct Door {
    whom: Option<Vec<u8>>,
    crypto: Arc<CryptoProvider>,
}
impl Door {
    fn knock(&self, cert: &CertificateDer) -> Result<(), rustls::Error> {
        match &self.whom {
            Some(w) if w.as_slice() != cert.as_ref() => Err(CertificateError::ApplicationVerificationFailure.into()),
            _ => Ok(()),
        }
    }
    fn schemes(&self) -> Vec<SignatureScheme> {
        self.crypto.signature_verification_algorithms.supported_schemes()
    }
    fn signed12(&self, what: &[u8], cert: &CertificateDer, by: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(what, cert, by, &self.crypto.signature_verification_algorithms)
    }
    fn signed13(&self, what: &[u8], cert: &CertificateDer, by: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(what, cert, by, &self.crypto.signature_verification_algorithms)
    }
}
impl ServerCertVerifier for Door {
    fn verify_server_cert(&self, cert: &CertificateDer, _: &[CertificateDer], _: &ServerName, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        self.knock(cert).map(|_| ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, what: &[u8], cert: &CertificateDer, by: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.signed12(what, cert, by)
    }
    fn verify_tls13_signature(&self, what: &[u8], cert: &CertificateDer, by: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.signed13(what, cert, by)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes()
    }
}
impl ClientCertVerifier for Door {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }
    fn verify_client_cert(&self, cert: &CertificateDer, _: &[CertificateDer], _: UnixTime) -> Result<ClientCertVerified, rustls::Error> {
        self.knock(cert).map(|_| ClientCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, what: &[u8], cert: &CertificateDer, by: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.signed12(what, cert, by)
    }
    fn verify_tls13_signature(&self, what: &[u8], cert: &CertificateDer, by: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.signed13(what, cert, by)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.schemes()
    }
}

/// Makes this connection safe. `whom`: the certificate of the one it has to be.
pub fn secure(tcp: &TcpStream, first: First, me: &Me, whom: Option<&[u8]>) -> io::Result<Connection> {
    let crypto = crypto();
    let door = Arc::new(Door { whom: whom.map(Into::into), crypto: crypto.clone() });
    let (cert, key) = (vec![CertificateDer::from(me.cert.clone())], PrivatePkcs8KeyDer::from(me.key.clone()).into());
    let versions = &[&TLS13, &TLS12];
    let mut c = match first {
        First::We => {
            let setup = ClientConfig::builder_with_provider(crypto).with_protocol_versions(versions).map_err(bad)?;
            let mut setup = setup.dangerous().with_custom_certificate_verifier(door).with_client_auth_cert(cert, key).map_err(bad)?;
            // Everybody shows their certificate every time.
            setup.resumption = Resumption::disabled();
            Connection::from(ClientConnection::new(Arc::new(setup), ServerName::IpAddress(tcp.peer_addr()?.ip().into())).map_err(bad)?)
        }
        First::They => {
            let setup = ServerConfig::builder_with_provider(crypto).with_protocol_versions(versions).map_err(bad)?;
            let mut setup = setup.with_client_cert_verifier(door).with_single_cert(cert, key).map_err(bad)?;
            setup.session_storage = Arc::new(NoServerSessionStorage {});
            setup.send_tls13_tickets = 0;
            Connection::from(ServerConnection::new(Arc::new(setup)).map_err(bad)?)
        }
    };
    tcp.set_write_timeout(Some(PATIENCE))?;
    let end = Instant::now() + PATIENCE;
    while c.is_handshaking() || c.wants_write() {
        while c.wants_write() {
            c.write_tls(&mut &*tcp)?;
        }
        if !c.is_handshaking() {
            break;
        }
        // Not longer for somebody who sends one byte at a time.
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(ErrorKind::TimedOut.into());
        }
        tcp.set_read_timeout(Some(left))?;
        if c.read_tls(&mut &*tcp)? == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        if let Err(e) = c.process_new_packets() {
            // They get to know why.
            let _ = c.write_tls(&mut &*tcp);
            return Err(bad(e));
        }
    }
    Ok(c)
}

/// A safe connection on which lines go to and fro.
pub struct Wire {
    safe: Mutex<Connection>,
    tcp: TcpStream,
    /// The certificate of whoever is at the other end.
    pub cert: Vec<u8>,
    pub from: IpAddr,
    /// We trust them, and they may tell long stories.
    pub trusted: AtomicBool,
}
impl Wire {
    pub fn new(tcp: TcpStream, first: First, me: &Me, whom: Option<&[u8]>) -> io::Result<Wire> {
        let _ = tcp.set_nodelay(true);
        // Without it nobody would notice that a phone has left the house.
        let alive = socket2::TcpKeepalive::new().with_time(Duration::from_secs(10)).with_interval(Duration::from_secs(5)).with_retries(3);
        let _ = socket2::SockRef::from(&tcp).set_tcp_keepalive(&alive);
        let c = secure(&tcp, first, me, whom)?;
        let cert = c.peer_certificates().and_then(|c| c.first()).ok_or_else(|| bad("no certificate"))?.to_vec();
        Ok(Wire { safe: Mutex::new(c), from: tcp.peer_addr()?.ip(), tcp, cert, trusted: AtomicBool::new(whom.is_some()) })
    }
    fn safe(&self) -> MutexGuard<'_, Connection> {
        self.safe.lock().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn say(&self, line: &[u8]) -> io::Result<()> {
        let mut c = self.safe();
        for part in line.chunks(16_000) {
            c.writer().write_all(part)?;
            while c.wants_write() {
                c.write_tls(&mut &self.tcp)?;
            }
        }
        Ok(())
    }
    /// Waits until something comes in, not longer than this if it is said. `false` once the other end has hung up.
    pub fn hear(&self, into: &mut Lines, wait: Option<Duration>) -> io::Result<bool> {
        // The first words can come together with the last ones of the handshake.
        if into.fill(&mut self.safe())? {
            return Ok(true);
        }
        self.tcp.set_read_timeout(wait)?;
        let mut raw = [0; 16_384];
        let n = (&self.tcp).read(&mut raw)?;
        // Nobody holds on to it while waiting, so that something can be said meanwhile.
        let (mut c, mut rest) = (self.safe(), &raw[..n]);
        while !rest.is_empty() {
            c.read_tls(&mut rest)?;
            into.fill(&mut c)?;
        }
        while c.wants_write() {
            c.write_tls(&mut &self.tcp)?;
        }
        Ok(n > 0)
    }
    /// The next line, and an error if it is too long.
    pub fn line(&self, lines: &mut Lines) -> io::Result<Option<Vec<u8>>> {
        let line = lines.cut();
        // Messages with pictures can be large. The original stops at the same size.
        let most = if self.trusted.load(Ordering::Relaxed) { 32 << 20 } else { crate::CARD };
        if line.as_ref().map_or(lines.got.len(), Vec::len) > most {
            return Err(bad("too long"));
        }
        Ok(line)
    }
    pub fn hang_up(&self) {
        let _ = self.tcp.shutdown(Shutdown::Both);
    }
}

/// What has come in and is still to be cut into lines.
#[derive(Default)]
pub struct Lines {
    got: Vec<u8>,
    /// Up to here there is no end of a line.
    seen: usize,
}
impl Lines {
    /// Takes what has come in, and says whether there was anything.
    fn fill(&mut self, c: &mut Connection) -> io::Result<bool> {
        let (n, from) = (c.process_new_packets().map_err(bad)?.plaintext_bytes_to_read(), self.got.len());
        self.got.resize(from + n, 0);
        c.reader().read_exact(&mut self.got[from..])?;
        Ok(n > 0)
    }
    /// The first whole line, with its end.
    pub fn cut(&mut self) -> Option<Vec<u8>> {
        let Some(i) = self.got[self.seen..].iter().position(|b| *b == b'\n') else {
            self.seen = self.got.len();
            return None;
        };
        let rest = self.got.split_off(self.seen + i + 1);
        self.seen = 0;
        Some(std::mem::replace(&mut self.got, rest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::sign::{CertifiedKey, SingleCertAndKey};
    use std::net::TcpListener;
    use std::thread::spawn;

    /// Two ends, and what became of the connection on each of them.
    fn both(a: &Me, b: &Me, a_wants: Option<&Me>, b_wants: Option<&Me>) -> (io::Result<Wire>, io::Result<Wire>) {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = door.local_addr().unwrap();
        let (a, whom) = (a.clone(), a_wants.map(|m| m.cert.clone()));
        let t = spawn(move || Wire::new(TcpStream::connect(at).unwrap(), First::They, &a, whom.as_deref()));
        let b = Wire::new(door.accept().unwrap().0, First::We, b, b_wants.map(|m| m.cert.as_slice()));
        (t.join().unwrap(), b)
    }
    fn hear(w: &Wire, l: &mut Lines) -> Vec<u8> {
        loop {
            if let Some(x) = w.line(l).unwrap() {
                return x;
            }
            assert!(w.hear(l, Some(PATIENCE)).unwrap());
        }
    }

    #[test]
    fn lines_get_through_whole() {
        let (a, b) = (Me::new(0).unwrap(), Me::new(0).unwrap());
        let (x, y) = both(&a, &b, Some(&b), Some(&a));
        let (x, y) = (x.unwrap(), y.unwrap());
        assert!(x.cert == b.cert && y.cert == a.cert && x.from == IpAddr::from([127, 0, 0, 1]));
        let long = [vec![b'x'; 3_000_000], vec![b'\n']].concat();
        let sent = long.clone();
        let (mut at_x, mut at_y) = (Lines::default(), Lines::default());
        std::thread::scope(|s| {
            s.spawn(|| {
                x.say(b"one\ntwo\nthr").unwrap();
                x.say(b"ee\n").unwrap();
                x.say(&sent).unwrap();
            });
            for want in [b"one\n".as_slice(), b"two\n", b"three\n", &long] {
                assert!(hear(&y, &mut at_y) == want);
            }
            y.say(b"back\n").unwrap();
        });
        assert_eq!(hear(&x, &mut at_x), b"back\n");
        y.hang_up();
        assert!(!x.hear(&mut at_x, Some(PATIENCE)).unwrap_or(false));
    }
    #[test]
    fn nobody_passes_for_a_friend() {
        let (a, b, c) = (Me::new(0).unwrap(), Me::new(0).unwrap(), Me::new(0).unwrap());
        // Whoever has the first word, a stranger is turned away.
        assert!(both(&a, &c, Some(&b), None).0.is_err());
        assert!(both(&c, &a, None, Some(&b)).1.is_err());
    }
    #[test]
    fn a_certificate_is_no_use_without_its_key() {
        let (a, b, thief) = (Me::new(0).unwrap(), Me::new(0).unwrap(), Me::new(0).unwrap());
        // It shows the certificate of a friend, and signs with a key of its own.
        let key = rustls::crypto::ring::sign::any_supported_type(&PrivatePkcs8KeyDer::from(thief.key.clone()).into()).unwrap();
        let mask = Arc::new(SingleCertAndKey::from(CertifiedKey::new(vec![CertificateDer::from(b.cert.clone())], key)));
        let any = || Arc::new(Door { whom: None, crypto: crypto() });
        for whom in [Some(b.cert.as_slice()), None] {
            for version in [&TLS12, &TLS13] {
                let as_client = ClientConfig::builder_with_provider(crypto()).with_protocol_versions(&[version]).unwrap();
                let as_client = as_client.dangerous().with_custom_certificate_verifier(any()).with_client_cert_resolver(mask.clone());
                let as_server = ServerConfig::builder_with_provider(crypto()).with_protocol_versions(&[version]).unwrap();
                let as_server = as_server.with_client_cert_verifier(any()).with_cert_resolver(mask.clone());
                let ends: [(First, Connection); 2] =
                    [(First::They, ClientConnection::new(Arc::new(as_client), "a.test".try_into().unwrap()).unwrap().into()), (First::We, ServerConnection::new(Arc::new(as_server)).unwrap().into())];
                for (first, mut c) in ends {
                    let door = TcpListener::bind("127.0.0.1:0").unwrap();
                    let at = door.local_addr().unwrap();
                    let t = spawn(move || drop(c.complete_io(&mut TcpStream::connect(at).unwrap())));
                    let e = Wire::new(door.accept().unwrap().0, first, &a, whom).err().map(|e| e.to_string());
                    assert_eq!(e.as_deref(), Some("invalid peer certificate: BadSignature"), "{first:?} {version:?}");
                    t.join().unwrap();
                }
            }
        }
    }
    #[test]
    fn strangers_have_to_be_brief() {
        let (a, b) = (Me::new(0).unwrap(), Me::new(0).unwrap());
        let (x, y) = both(&a, &b, None, None);
        let (x, y) = (x.unwrap(), y.unwrap());
        x.say(&vec![b'x'; crate::CARD * 3]).unwrap();
        let mut l = Lines::default();
        let end = loop {
            match y.line(&mut l) {
                Ok(_) => drop(y.hear(&mut l, Some(PATIENCE)).unwrap()),
                Err(e) => break e,
            }
        };
        assert_eq!(end.kind(), ErrorKind::InvalidData);
    }
}
