use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionClaims {
    pub sub: String,
    pub username: String,
    pub email: String,
    pub exp: i64,
}

pub fn sign_session_token(claims: &SessionClaims, secret: &[u8]) -> Result<String, &'static str> {
    let payload_json = serde_json::to_vec(claims).map_err(|_| "serialize claims failed")?;
    let payload_b64 = URL_SAFE_NO_PAD.encode(payload_json);

    let mut mac = HmacSha256::new_from_slice(secret).map_err(|_| "invalid hmac key")?;
    mac.update(payload_b64.as_bytes());
    let sig = mac.finalize().into_bytes();
    let sig_b64 = URL_SAFE_NO_PAD.encode(sig);

    Ok(format!("{payload_b64}.{sig_b64}"))
}

pub fn verify_session_token(token: &str, secret: &[u8], now_secs: i64) -> Option<SessionClaims> {
    let (payload_b64, sig_b64) = token.split_once('.')?;
    let sig_bytes = URL_SAFE_NO_PAD.decode(sig_b64).ok()?;

    let mut mac = HmacSha256::new_from_slice(secret).ok()?;
    mac.update(payload_b64.as_bytes());
    mac.verify_slice(&sig_bytes).ok()?;

    let payload_bytes = URL_SAFE_NO_PAD.decode(payload_b64).ok()?;
    let claims: SessionClaims = serde_json::from_slice(&payload_bytes).ok()?;
    if claims.exp <= now_secs {
        return None;
    }

    Some(claims)
}

pub fn extract_cookie(cookie_header: Option<&str>, target_name: &str) -> Option<String> {
    let raw = cookie_header?;
    for part in raw.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == target_name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

pub fn parse_tz_offset(cookie_header: Option<&str>) -> i32 {
    extract_cookie(cookie_header, crate::config::TZ_COOKIE_NAME)
        .and_then(|s| s.parse::<i32>().ok())
        .map(|n| n.clamp(-840, 840))
        .unwrap_or(-420) // Default to GMT+7 if cookie not yet set on initial visit
}

pub fn build_session_cookie(token: &str, secure: bool, max_age_secs: i64) -> String {
    let secure_flag = if secure { "; Secure" } else { "" };
    format!(
        "{name}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age_secs}{secure_flag}",
        name = crate::config::SESSION_COOKIE_NAME
    )
}

pub fn build_clear_session_cookie(secure: bool) -> String {
    let secure_flag = if secure { "; Secure" } else { "" };
    format!(
        "{name}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{secure_flag}",
        name = crate::config::SESSION_COOKIE_NAME
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_and_verify_roundtrip() {
        let secret = b"super-secret-key";
        let claims = SessionClaims {
            sub: "user-123".into(),
            username: "MinhQuan".into(),
            email: "user@example.com".into(),
            exp: 2_000_000_000,
        };
        let token = sign_session_token(&claims, secret).unwrap();
        let verified = verify_session_token(&token, secret, 1_900_000_000).unwrap();
        assert_eq!(verified, claims);
    }

    #[test]
    fn rejects_tampered_and_expired_tokens() {
        let secret = b"super-secret-key";
        let claims = SessionClaims {
            sub: "user-123".into(),
            username: "MinhQuan".into(),
            email: "user@example.com".into(),
            exp: 1_500_000_000,
        };
        let token = sign_session_token(&claims, secret).unwrap();

        // Expired
        assert!(verify_session_token(&token, secret, 1_500_000_000).is_none());

        // Tampered signature
        let tampered = format!("{token}x");
        assert!(verify_session_token(&tampered, secret, 1_000_000_000).is_none());

        // Wrong secret
        assert!(verify_session_token(&token, b"wrong-key", 1_000_000_000).is_none());
    }

    #[test]
    fn parses_cookies_cleanly() {
        let header = Some("tz_offset=-420; todo_session=abc.def; other=1");
        assert_eq!(
            extract_cookie(header, "todo_session").as_deref(),
            Some("abc.def")
        );
        assert_eq!(parse_tz_offset(header), -420);
        assert_eq!(parse_tz_offset(None), -420);
    }
}
