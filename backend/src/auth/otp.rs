//! One-time 6-digit login codes.
//!
//! The code itself is never stored. We store `HMAC-SHA256(OTP_SECRET, challenge_id || code)`.
//! A plain SHA-256 of a 6-digit code could be brute-forced from a database dump in
//! milliseconds (only 1,000,000 possibilities); keying the hash with a server secret
//! prevents that, and binding it to the challenge id stops hashes being reused across challenges.

use hmac::{Hmac, Mac};
use rand::{rngs::OsRng, Rng};
use sha2::Sha256;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

/// A uniformly random code from `000000` to `999999`, using the OS CSPRNG.
pub fn generate_code() -> String {
    let n: u32 = OsRng.gen_range(0..1_000_000);
    format!("{n:06}")
}

pub fn is_well_formed(code: &str) -> bool {
    code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit())
}

fn mac(secret: &str, challenge_id: Uuid, code: &str) -> HmacSha256 {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(challenge_id.as_bytes());
    mac.update(code.as_bytes());
    mac
}

pub fn hash_code(secret: &str, challenge_id: Uuid, code: &str) -> String {
    hex::encode(mac(secret, challenge_id, code).finalize().into_bytes())
}

/// Constant-time comparison (via `verify_slice`) so timing doesn't leak how close a guess was.
pub fn verify_code(secret: &str, challenge_id: Uuid, code: &str, stored_hash: &str) -> bool {
    let Ok(expected) = hex::decode(stored_hash) else {
        return false;
    };
    mac(secret, challenge_id, code)
        .verify_slice(&expected)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_codes_are_six_digits() {
        for _ in 0..1_000 {
            let code = generate_code();
            assert!(is_well_formed(&code), "bad code {code}");
        }
    }

    #[test]
    fn hash_is_not_the_code_and_verifies() {
        let id = Uuid::new_v4();
        let hash = hash_code("secret", id, "123456");
        assert!(!hash.contains("123456"));
        assert!(verify_code("secret", id, "123456", &hash));
        assert!(!verify_code("secret", id, "654321", &hash));
    }

    #[test]
    fn hash_is_bound_to_secret_and_challenge() {
        let id = Uuid::new_v4();
        let hash = hash_code("secret", id, "123456");
        assert!(!verify_code("other-secret", id, "123456", &hash));
        assert!(!verify_code("secret", Uuid::new_v4(), "123456", &hash));
    }

    #[test]
    fn rejects_malformed_codes() {
        assert!(!is_well_formed("12345"));
        assert!(!is_well_formed("1234567"));
        assert!(!is_well_formed("12a456"));
    }
}
