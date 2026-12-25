use subtle::ConstantTimeEq;
#[cfg(target_arch = "wasm32")]
use worker::Error;
use worker::Result;

pub const PBKDF2_ITERATIONS: u32 = 100_000;
const SALT_LEN: usize = 16;

pub fn format_pbkdf2_hash(iterations: u32, salt: &[u8], derived: &[u8]) -> String {
    format!(
        "pbkdf2_sha256${iterations}${}${}",
        hex::encode(salt),
        hex::encode(derived)
    )
}

pub fn parse_pbkdf2_hash(stored: &str) -> Option<(u32, Vec<u8>, Vec<u8>)> {
    let mut parts = stored.split('$');
    let alg = parts.next()?;
    if alg != "pbkdf2_sha256" {
        return None;
    }
    let iterations: u32 = parts.next()?.parse().ok()?;
    let salt = hex::decode(parts.next()?).ok()?;
    let derived = hex::decode(parts.next()?).ok()?;
    if parts.next().is_some() || salt.is_empty() || derived.is_empty() {
        return None;
    }
    Some((iterations, salt, derived))
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && bool::from(a.ct_eq(b))
}

const RECOVERY_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub fn format_recovery_code(bytes: &[u8; 16]) -> String {
    let mut out = String::with_capacity(19);
    for (idx, &b) in bytes.iter().enumerate() {
        if idx > 0 && idx % 4 == 0 {
            out.push('-');
        }
        out.push(RECOVERY_ALPHABET[(b as usize) % RECOVERY_ALPHABET.len()] as char);
    }
    out
}

pub fn normalize_recovery_code(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

#[cfg(target_arch = "wasm32")]
mod wasm_crypto {
    use super::*;
    use js_sys::{Array, ArrayBuffer, Reflect, Uint8Array};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Crypto, CryptoKey, Pbkdf2Params};

    fn web_crypto() -> Result<Crypto> {
        let global = js_sys::global();
        let crypto_val = Reflect::get(&global, &JsValue::from_str("crypto"))
            .map_err(|e| Error::JsError(format!("crypto property lookup failed: {e:?}")))?;
        if crypto_val.is_undefined() || crypto_val.is_null() {
            return Err(Error::RustError("globalThis.crypto is unavailable".into()));
        }
        Ok(crypto_val.unchecked_into())
    }

    pub fn random_uuid() -> String {
        web_crypto()
            .map(|c| c.random_uuid())
            .unwrap_or_else(|_| "00000000-0000-4000-8000-000000000000".to_string())
    }

    async fn derive_pbkdf2(password: &str, salt: &[u8], iterations: u32) -> Result<Vec<u8>> {
        let crypto = web_crypto()?;
        let subtle = crypto.subtle();

        let pw_bytes = password.as_bytes();
        let pw_arr = Uint8Array::new_with_length(pw_bytes.len() as u32);
        pw_arr.copy_from(pw_bytes);

        let usages = Array::of1(&JsValue::from_str("deriveBits"));
        let import_promise = subtle
            .import_key_with_str("raw", &pw_arr, "PBKDF2", false, &usages)
            .map_err(|e| Error::JsError(format!("importKey failed: {e:?}")))?;
        let base_key: CryptoKey = JsFuture::from(import_promise)
            .await
            .map_err(|e| Error::JsError(format!("importKey await failed: {e:?}")))?
            .unchecked_into();

        let salt_arr = Uint8Array::new_with_length(salt.len() as u32);
        salt_arr.copy_from(salt);

        let params = Pbkdf2Params::new_with_str("PBKDF2", "SHA-256", iterations, &salt_arr);
        let derive_promise = subtle
            .derive_bits_with_object(&params, &base_key, 256)
            .map_err(|e| Error::JsError(format!("deriveBits failed: {e:?}")))?;
        let bits = JsFuture::from(derive_promise)
            .await
            .map_err(|e| Error::JsError(format!("deriveBits await failed: {e:?}")))?;
        let buffer: ArrayBuffer = bits.unchecked_into();
        Ok(Uint8Array::new(&buffer).to_vec())
    }

    pub async fn hash_password(password: &str) -> Result<String> {
        let crypto = web_crypto()?;
        let mut salt = [0u8; SALT_LEN];
        crypto
            .get_random_values_with_u8_array(&mut salt)
            .map_err(|e| Error::JsError(format!("getRandomValues failed: {e:?}")))?;

        let derived = derive_pbkdf2(password, &salt, PBKDF2_ITERATIONS).await?;
        Ok(format_pbkdf2_hash(PBKDF2_ITERATIONS, &salt, &derived))
    }

    pub async fn verify_password(password: &str, stored_hash: &str) -> Result<bool> {
        let Some((iterations, salt, expected)) = parse_pbkdf2_hash(stored_hash) else {
            return Ok(false);
        };
        let derived = derive_pbkdf2(password, &salt, iterations).await?;
        Ok(constant_time_eq(&derived, &expected))
    }

    pub fn generate_recovery_code() -> Result<String> {
        let crypto = web_crypto()?;
        let mut bytes = [0u8; 16];
        crypto
            .get_random_values_with_u8_array(&mut bytes)
            .map_err(|e| Error::JsError(format!("getRandomValues failed: {e:?}")))?;
        Ok(format_recovery_code(&bytes))
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod wasm_crypto {
    use super::*;
    use sha2::{Digest, Sha256};

    pub fn random_uuid() -> String {
        format!(
            "test-uuid-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        )
    }

    pub async fn hash_password(password: &str) -> Result<String> {
        let salt = [0x42u8; SALT_LEN];
        let mut hasher = Sha256::new();
        hasher.update(salt);
        hasher.update(password.as_bytes());
        let digest = hasher.finalize();
        Ok(format_pbkdf2_hash(1, &salt, &digest))
    }

    pub async fn verify_password(password: &str, stored_hash: &str) -> Result<bool> {
        let Some((_iters, salt, expected)) = parse_pbkdf2_hash(stored_hash) else {
            return Ok(false);
        };
        let mut hasher = Sha256::new();
        hasher.update(&salt);
        hasher.update(password.as_bytes());
        let digest = hasher.finalize();
        Ok(constant_time_eq(&digest, &expected))
    }

    pub fn generate_recovery_code() -> Result<String> {
        let bytes = [7u8; 16];
        Ok(format_recovery_code(&bytes))
    }
}

pub use wasm_crypto::{generate_recovery_code, hash_password, random_uuid, verify_password};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format_pbkdf2_roundtrip() {
        let salt = [1u8, 2, 3, 4];
        let derived = [0xAAu8, 0xBB, 0xCC, 0xDD];
        let encoded = format_pbkdf2_hash(100_000, &salt, &derived);
        assert_eq!(encoded, "pbkdf2_sha256$100000$01020304$aabbccdd");

        let (iters, parsed_salt, parsed_derived) = parse_pbkdf2_hash(&encoded).unwrap();
        assert_eq!(iters, 100_000);
        assert_eq!(parsed_salt, salt);
        assert_eq!(parsed_derived, derived);
        assert!(parse_pbkdf2_hash("bcrypt$10$abc$def").is_none());
    }

    #[test]
    fn constant_time_compare_works() {
        assert!(constant_time_eq(b"hello", b"hello"));
        assert!(!constant_time_eq(b"hello", b"world"));
        assert!(!constant_time_eq(b"hello", b"hell"));
    }

    #[test]
    fn recovery_code_format_and_normalize_roundtrip() {
        let bytes = [0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let code = format_recovery_code(&bytes);
        assert_eq!(code.len(), 19);
        assert_eq!(code.matches('-').count(), 3);
        let normalized = normalize_recovery_code(&format!(" {} ", code.to_lowercase()));
        assert_eq!(normalized.len(), 16);
        assert!(!normalized.contains('-'));
    }
}
