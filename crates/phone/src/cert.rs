//! Who is who: every device has a key of its own, and a certificate it has signed itself that says so.
use ring::digest::{digest, SHA256};
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
use smooth_core::date::Date;
use smooth_core::mime::{base64, to_base64};

/// This computer, the way phones know it. Whoever has the key can pass for it.
#[derive(Clone, PartialEq)]
pub struct Me {
    pub id: String,
    pub cert: Vec<u8>,
    pub key: Vec<u8>,
}
impl Me {
    /// Somebody new, at this moment in seconds since 1970.
    pub fn new(now: i64) -> Option<Me> {
        let dice = SystemRandom::new();
        let (mut id, mut serial) = ([0; 16], [0; 16]);
        dice.fill(&mut id).ok()?;
        dice.fill(&mut serial).ok()?;
        let id: String = id.iter().map(|b| format!("{b:02x}")).collect();
        // It has to be a number above zero, without a zero in front.
        serial[0] = serial[0] & 0x3f | 0x40;
        let key = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &dice).ok()?.as_ref().to_vec();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &key, &dice).ok()?;
        let day = Date::of(now);
        let what = body(&id, &serial, (day.add(-365), day.add(3650)), pair.public_key().as_ref());
        let signed = pair.sign(&dice, &what).ok()?;
        let cert = tlv(0x30, &[&what, &tlv(0x30, &[SHA256_ECDSA]), &tlv(0x03, &[&[0], signed.as_ref()])]);
        Some(Me { id, cert, key })
    }
    /// The way it is kept in the vault.
    pub fn to_text(&self) -> String {
        format!("{} {}", to_base64(&self.key), to_base64(&self.cert))
    }
    pub fn of_text(s: &str) -> Option<Me> {
        let (key, cert) = s.split_once(' ')?;
        let (key, cert) = (base64(key.as_bytes()), base64(cert.as_bytes()));
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &key, &SystemRandom::new()).ok()?;
        let card = Card::read(&cert)?;
        (card.key.ends_with(pair.public_key().as_ref()) && smooth_core::phone::is_id(&card.name)).then(|| Me { id: card.name.clone(), cert, key })
    }
}

/// `ecdsa-with-SHA256`, `id-ecPublicKey` with `prime256v1`, `commonName`, `organizationName`, `organizationalUnitName`
const SHA256_ECDSA: &[u8] = &[0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02];
const P256: &[u8] = &[0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];
const COMMON_NAME: &[u8] = &[0x55, 0x04, 0x03];
const ORGANIZATION: &[u8] = &[0x55, 0x04, 0x0a];
const UNIT: &[u8] = &[0x55, 0x04, 0x0b];

/// What is signed in a certificate, with the same fields as those of the original.
fn body(id: &str, serial: &[u8], valid: (Date, Date), public: &[u8]) -> Vec<u8> {
    let part = |oid: &[u8], s: &str| tlv(0x31, &[&tlv(0x30, &[&tlv(0x06, &[oid]), &tlv(0x0c, &[s.as_bytes()])])]);
    let name = tlv(0x30, &[&part(COMMON_NAME, id), &part(ORGANIZATION, "KDE"), &part(UNIT, "KDE Connect")]);
    let day = |d: Date| match d.y {
        ..2050 => tlv(0x17, &[format!("{:02}{:02}{:02}000000Z", d.y % 100, d.m, d.d).as_bytes()]),
        _ => tlv(0x18, &[format!("{:04}{:02}{:02}000000Z", d.y, d.m, d.d).as_bytes()]),
    };
    tlv(
        0x30,
        &[
            &tlv(0xa0, &[&tlv(0x02, &[&[2]])]),
            &tlv(0x02, &[serial]),
            &tlv(0x30, &[SHA256_ECDSA]),
            &name,
            &tlv(0x30, &[&day(valid.0), &day(valid.1)]),
            &name,
            &tlv(0x30, &[&tlv(0x30, &[P256]), &tlv(0x03, &[&[0], public])]),
        ],
    )
}
/// One thing in a certificate: its kind, how long it is, and what is in it.
fn tlv(kind: u8, parts: &[&[u8]]) -> Vec<u8> {
    let n: usize = parts.iter().map(|p| p.len()).sum();
    let mut out = vec![kind];
    match n {
        ..0x80 => out.push(n as u8),
        0x80..0x100 => out.extend([0x81, n as u8]),
        _ => out.extend([0x82, (n >> 8) as u8, n as u8]),
    }
    parts.iter().for_each(|p| out.extend_from_slice(p));
    out
}

/// What we want to know from the certificate of somebody.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Whom it is for.
    pub name: String,
    /// The key that belongs to it, with everything around it.
    pub key: Vec<u8>,
}
impl Card {
    pub fn read(cert: &[u8]) -> Option<Card> {
        let (body, _) = inside(cert, 0x30)?;
        let (mut rest, _) = inside(body, 0x30)?;
        // The version is not always there.
        if let Some((_, r)) = inside(rest, 0xa0) {
            rest = r;
        }
        for kind in [0x02, 0x30, 0x30, 0x30] {
            rest = inside(rest, kind)?.1;
        }
        let (mut names, after) = inside(rest, 0x30)?;
        let key = &after[..after.len() - inside(after, 0x30)?.1.len()];
        let mut name = None;
        while !names.is_empty() {
            let (set, r) = inside(names, 0x31)?;
            let (pair, _) = inside(set, 0x30)?;
            let (oid, value) = inside(pair, 0x06)?;
            if oid == COMMON_NAME {
                let (_, text, _) = one(value)?;
                name = Some(std::str::from_utf8(text).ok()?.to_string());
            }
            names = r;
        }
        Some(Card { name: name?, key: key.to_vec() })
    }
}
/// The first thing in here: its kind, what is in it, and what comes after it.
fn one(b: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (kind, first) = (*b.first()?, *b.get(1)? as usize);
    let (n, from) = if first < 0x80 {
        (first, 2)
    } else {
        let k = first - 0x80;
        if !(1..=3).contains(&k) {
            return None;
        }
        (b.get(2..2 + k)?.iter().fold(0, |n, x| n << 8 | *x as usize), 2 + k)
    };
    Some((kind, b.get(from..from + n)?, &b[from + n..]))
}
/// What is in it if it is of this kind, and what comes after it.
fn inside(b: &[u8], kind: u8) -> Option<(&[u8], &[u8])> {
    one(b).filter(|x| x.0 == kind).map(|x| (x.1, x.2))
}

/// Both screens show this when two devices are about to trust each other. If somebody sits in between, the codes differ.
/// `at` is the second in which one of them has asked.
pub fn code(ours: &[u8], theirs: &[u8], at: i64) -> Option<String> {
    let (a, b) = (Card::read(ours)?.key, Card::read(theirs)?.key);
    let (first, second) = if a < b { (b, a) } else { (a, b) };
    let sum = digest(&SHA256, &[first, second, at.to_string().into_bytes()].concat());
    Some(sum.as_ref()[..4].iter().map(|b| format!("{b:02X}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made with `openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -subj "/O=KDE/OU=KDE Connect/CN=…"`.
    const THEIRS: &str = "MIIB8zCCAZmgAwIBAgIUU+l1vzBiiRgt1JVFqDwGk2QJj8AwCgYIKoZIzj0EAwIwTzEMMAoGA1UECgwDS0RFMRQwEgYDVQQLDAtLREUgQ29ubmVjdDEpMCcGA1UEAwwgMGYxZTJkM2M0YjVhNjk3ODg3OTZhNWI0YzNkMmUxZjAwHhcNMjYxMjI4MDczNTQ3WhcNMzYxMjI1MDczNTQ3WjBPMQwwCgYDVQQKDANLREUxFDASBgNVBAsMC0tERSBDb25uZWN0MSkwJwYDVQQDDCAwZjFlMmQzYzRiNWE2OTc4ODc5NmE1YjRjM2QyZTFmMDBZMBMGByqGSM49AgEGCCqGSM49AwEHA0IABFnYNyh6bmPaRFX5vGSu5Zo+jUdJNT3wFAocX7aju83PScr+mmMruZmxjafZo4orG1YvI6w4FuacjxfMCr9+NZqjUzBRMB0GA1UdDgQWBBQisxYegI0QZ7Ea/rHjWkP5jSHKSDAfBgNVHSMEGDAWgBQisxYegI0QZ7Ea/rHjWkP5jSHKSDAPBgNVHRMBAf8EBTADAQH/MAoGCCqGSM49BAMCA0gAMEUCIG2h8W91cYQYBkq53QkrXjC6f/lpqGRNNn7WA3d32qlXAiEApKVbUiOby+KaSp91j35HcuIJzDyclnpwsC/7jwbZIdE=";

    #[test]
    fn a_new_one_is_kept_and_found_again() {
        let me = Me::new(1_798_440_000).unwrap();
        assert!(smooth_core::phone::is_id(&me.id));
        let card = Card::read(&me.cert).unwrap();
        assert_eq!((card.name.as_str(), card.key.len()), (me.id.as_str(), 91));
        assert!(Me::of_text(&me.to_text()) == Some(me.clone()));
        // The key of somebody else does not fit.
        let other = Me::new(1_798_440_000).unwrap();
        assert!(other.id != me.id && Me::of_text(&Me { key: other.key, ..me.clone() }.to_text()).is_none());
        assert!(Me::of_text("").is_none() && Me::of_text("a b").is_none());
        assert!(me.to_text().len() < 1200, "the vault takes 2560 bytes, two for each of these");
    }
    #[test]
    fn certificates_of_others() {
        let cert = base64(THEIRS.as_bytes());
        let card = Card::read(&cert).unwrap();
        assert_eq!(card.name, "0f1e2d3c4b5a69788796a5b4c3d2e1f0");
        // Cut off anywhere, or with a byte changed, it is refused or read without harm.
        for i in 0..cert.len() {
            assert_eq!(Card::read(&cert[..i]), None);
            for x in [0, 0x7f, 0x80, 0x84, 0xff] {
                let mut c = cert.clone();
                c[i] = x;
                let _ = Card::read(&c);
            }
        }
    }
    #[test]
    fn both_see_the_same_code() {
        let (a, b) = (Me::new(1_798_440_000).unwrap(), Me::new(1_798_440_000).unwrap());
        let c = code(&a.cert, &b.cert, 1_798_440_000).unwrap();
        assert_eq!(code(&b.cert, &a.cert, 1_798_440_000), Some(c.clone()));
        assert!(c.len() == 8 && c.bytes().all(|x| x.is_ascii_digit() || (b'A'..=b'F').contains(&x)));
        // Another moment has another code.
        assert_ne!(code(&a.cert, &b.cert, 1_798_440_001), Some(c));
    }
}
