//! The edge's request signatures, as `packages/core/src/signing.ts` makes them: an HMAC-SHA256
//! over the timestamp, site, method, path and body hash, good for 60 seconds either way.

use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

pub const SIGNATURE_HEADER: &str = "x-r2c2-signature";
pub const SITE_HEADER: &str = "x-r2c2-site";
pub const WINDOW_SECONDS: i64 = 60;

/// What a signature covers.
pub struct Signed<'a> {
    pub site: &'a str,
    pub method: &'a str,
    pub path: &'a str,
    pub body: &'a [u8],
}

impl Signed<'_> {
    fn mac(&self, secret: &str, timestamp: i64) -> Hmac<Sha256> {
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
        let body_hash = hex::encode(Sha256::digest(self.body));
        mac.update(
            format!(
                "{timestamp}\n{}\n{}\n{}\n{body_hash}",
                self.site,
                self.method.to_ascii_uppercase(),
                self.path
            )
            .as_bytes(),
        );
        mac
    }

    /// The `x-r2c2-signature` header for this request at `now` (Unix seconds).
    pub fn sign(&self, secret: &str, now: i64) -> String {
        let signature = hex::encode(self.mac(secret, now).finalize().into_bytes());
        format!("t={now},v1={signature}")
    }

    /// Whether `header` signs this request and was made within the window around `now`.
    pub fn verify(&self, secret: &str, header: &str, now: i64) -> bool {
        let Some((timestamp, signature)) = header.strip_prefix("t=").and_then(|rest| rest.split_once(",v1=")) else {
            return false;
        };
        if timestamp.is_empty() || !timestamp.bytes().all(|byte| byte.is_ascii_digit()) {
            return false;
        }
        let (Ok(timestamp), Ok(signature)) = (timestamp.parse::<i64>(), hex::decode(signature)) else {
            return false;
        };
        if signature.len() != 32 || (now - timestamp).abs() > WINDOW_SECONDS {
            return false;
        }
        self.mac(secret, timestamp).verify_slice(&signature).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"{"form":"contact","data":{"email":"ada@example.com","message":"Hello"},"source":{"page":"/contact","utm":{}}}"#;
    /// Made by `sign` in `packages/core/src/signing.ts` with the same secret, request and time.
    const FROM_TYPESCRIPT: &str = "t=1800000000,v1=3e43fef104302f649c980f05d3184057eaf81a0253bcc1a32d859c0e7c09fa35";
    const NOW: i64 = 1_800_000_000;

    fn request(body: &str) -> Signed<'_> {
        Signed {
            site: "42",
            method: "POST",
            path: "/api/enquiries",
            body: body.as_bytes(),
        }
    }

    #[test]
    fn signs_as_the_edge_does() {
        assert_eq!(request(BODY).sign("fixture-secret", NOW), FROM_TYPESCRIPT);
        assert!(request(BODY).verify("fixture-secret", FROM_TYPESCRIPT, NOW));
    }

    #[test]
    fn refuses_anything_else_the_signature_covers() {
        let header = FROM_TYPESCRIPT;
        assert!(!request(BODY).verify("other-secret", header, NOW));
        assert!(!request(&BODY.replace("Hello", "Hullo")).verify("fixture-secret", header, NOW));
        assert!(
            !Signed {
                site: "43",
                ..request(BODY)
            }
            .verify("fixture-secret", header, NOW)
        );
        assert!(
            !Signed {
                path: "/api/other",
                ..request(BODY)
            }
            .verify("fixture-secret", header, NOW)
        );
        assert!(
            !Signed {
                method: "PUT",
                ..request(BODY)
            }
            .verify("fixture-secret", header, NOW)
        );
    }

    #[test]
    fn refuses_a_signature_outside_the_window() {
        let signed = request(BODY);
        assert!(signed.verify("fixture-secret", FROM_TYPESCRIPT, NOW + 60));
        assert!(signed.verify("fixture-secret", FROM_TYPESCRIPT, NOW - 60));
        assert!(!signed.verify("fixture-secret", FROM_TYPESCRIPT, NOW + 61));
        assert!(!signed.verify("fixture-secret", FROM_TYPESCRIPT, NOW - 61));
    }

    #[test]
    fn refuses_a_malformed_header() {
        let signed = request(BODY);
        for header in [
            "",
            "v1=3e43",
            "t=1800000000",
            "t=-1800000000,v1=3e43fef104302f649c980f05d3184057eaf81a0253bcc1a32d859c0e7c09fa35",
            "t=1800000000,v1=3e43fef1",
            "t=1800000000,v1=zz43fef104302f649c980f05d3184057eaf81a0253bcc1a32d859c0e7c09fa35",
        ] {
            assert!(!signed.verify("fixture-secret", header, NOW), "{header}");
        }
    }
}
