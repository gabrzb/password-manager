use hmac::{Hmac, KeyInit, Mac};
use zeroize::Zeroizing;

enum Algorithm {
    Sha1,
    Sha256,
    Sha512,
}

/// Time-based one-time codes, RFC 6238.
pub struct Totp {
    secret: Zeroizing<Vec<u8>>,
    algorithm: Algorithm,
    digits: usize,
    period: i64,
}

impl Totp {
    /// Accepts the bare base32 key a site shows, or the `otpauth://` link behind its QR code.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let mut totp =
            Totp { secret: Zeroizing::default(), algorithm: Algorithm::Sha1, digits: 6, period: 30 };
        let Some((scheme, rest)) = text.split_once("://") else {
            totp.secret = base32(text)?;
            return Some(totp);
        };
        let (path, query) = rest.split_once('?')?;
        if !scheme.eq_ignore_ascii_case("otpauth") || !path.to_ascii_lowercase().starts_with("totp/") {
            return None;
        }
        for (name, value) in query.split('&').filter_map(|pair| pair.split_once('=')) {
            match name.to_ascii_lowercase().as_str() {
                // Only the padding of base32 is ever percent-encoded.
                "secret" => totp.secret = base32(value.split('%').next()?)?,
                "digits" => totp.digits = value.parse().ok().filter(|n| (6..=8).contains(n))?,
                "period" => totp.period = value.parse().ok().filter(|n| (1..=300).contains(n))?,
                "algorithm" => {
                    totp.algorithm = match value.to_ascii_uppercase().as_str() {
                        "SHA1" => Algorithm::Sha1,
                        "SHA256" => Algorithm::Sha256,
                        "SHA512" => Algorithm::Sha512,
                        _ => return None,
                    }
                }
                _ => {}
            }
        }
        (!totp.secret.is_empty()).then_some(totp)
    }

    /// The code at `now`, in Unix seconds.
    pub fn code(&self, now: i64) -> Zeroizing<String> {
        let step = now.div_euclid(self.period).to_be_bytes();
        let digest = match self.algorithm {
            Algorithm::Sha1 => sign::<Hmac<sha1::Sha1>>(&self.secret, &step),
            Algorithm::Sha256 => sign::<Hmac<sha2::Sha256>>(&self.secret, &step),
            Algorithm::Sha512 => sign::<Hmac<sha2::Sha512>>(&self.secret, &step),
        };
        let start = usize::from(digest[digest.len() - 1] & 0xf);
        let word = digest[start..start + 4].iter().fold(0, |word, byte| word << 8 | u32::from(*byte));
        let code = (word & 0x7fff_ffff) % 10_u32.pow(self.digits as u32);
        Zeroizing::new(format!("{code:0width$}", width = self.digits))
    }

    pub fn seconds_left(&self, now: i64) -> i64 {
        self.period - now.rem_euclid(self.period)
    }
}

fn sign<M: Mac + KeyInit>(secret: &[u8], step: &[u8]) -> Zeroizing<Vec<u8>> {
    let mut mac = <M as KeyInit>::new_from_slice(secret).expect("HMAC takes keys of any length");
    mac.update(step);
    Zeroizing::new(mac.finalize().into_bytes().to_vec())
}

fn base32(text: &str) -> Option<Zeroizing<Vec<u8>>> {
    let mut out = Zeroizing::new(Vec::with_capacity(text.len()));
    let (mut held, mut bits) = (0_u32, 0);
    for c in text.trim_end_matches('=').bytes().filter(|c| !matches!(c, b' ' | b'-')) {
        let value = match c.to_ascii_uppercase() {
            c @ b'A'..=b'Z' => c - b'A',
            c @ b'2'..=b'7' => c - b'2' + 26,
            _ => return None,
        };
        held = (held << 5 | u32::from(value)) & 0xfff;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

    #[test]
    fn matches_the_vectors_of_rfc_6238() {
        let sha256 = format!("{KEY}GEZDGNBVGY3TQOJQGEZA");
        let sha512 = format!("{}GEZDGNA", KEY.repeat(3));
        for (algorithm, key, codes) in [
            ("SHA1", KEY, ["94287082", "07081804", "65353130"]),
            ("SHA256", &sha256, ["46119246", "68084774", "77737706"]),
            ("SHA512", &sha512, ["90693936", "25091201", "47863826"]),
        ] {
            let link = format!("otpauth://totp/x?secret={key}&digits=8&algorithm={algorithm}");
            let totp = Totp::parse(&link).unwrap();
            for (now, code) in [59, 1_111_111_109, 20_000_000_000].into_iter().zip(codes) {
                assert_eq!(*totp.code(now), code, "{algorithm} at {now}");
            }
        }
    }

    #[test]
    fn reads_keys_as_sites_show_them() {
        let code = |text: &str| Totp::parse(text).map(|totp| totp.code(59).to_string());
        assert_eq!(code(KEY).as_deref(), Some("287082"));
        assert_eq!(code(" gezd gnbv-GY3T QOJQ gezd gnbv gy3t qojq== "), code(KEY));
        assert_eq!(code(&format!("OTPAUTH://TOTP/A:b?issuer=A&Secret={KEY}%3D%3D")), code(KEY));
        for bad in [
            "", "=", "0189", "senha!", "otpauth://totp/x", "otpauth://totp/x?issuer=a",
            "otpauth://hotp/x?secret=GEZDGNBV&counter=1", "https://totp/x?secret=GEZDGNBV",
            "otpauth://totp/x?secret=GEZDGNBV&period=0", "otpauth://totp/x?secret=GEZDGNBV&digits=99",
            "otpauth://totp/x?secret=GEZDGNBV&algorithm=MD5",
        ] {
            assert!(code(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn counts_down_to_the_next_code() {
        let totp = Totp::parse(KEY).unwrap();
        assert_eq!([0, 1, 29, 30].map(|now| totp.seconds_left(now)), [30, 29, 1, 30]);
    }
}
