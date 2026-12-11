use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// Generate a 32-character lowercase hex auth token from OS randomness (16 bytes).
pub fn generate_token() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| format!("Failed to generate auth token: {e}"))?;
    let mut out = String::with_capacity(32);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    Ok(out)
}

/// Extract token from `Authorization: Bearer <token>`.
pub fn bearer_token(header: Option<&str>) -> Option<&str> {
    header.and_then(|h| h.strip_prefix("Bearer "))
}

/// Extract token from `Authorization: Bearer <token>` or `x-mcp-token`.
pub fn mcp_request_token<'a>(
    authorization: Option<&'a str>,
    header_token: Option<&'a str>,
) -> Option<&'a str> {
    bearer_token(authorization).or(header_token)
}

/// Constant-time SHA-256 comparison matching `packages/mcp/src/auth.ts`.
pub fn is_authorized(provided: Option<&str>, expected: Option<&str>) -> bool {
    let Some(expected) = expected else {
        return true;
    };
    let Some(provided) = provided else {
        return false;
    };
    let provided_digest = Sha256::digest(provided.as_bytes());
    let expected_digest = Sha256::digest(expected.as_bytes());
    bool::from(provided_digest.ct_eq(&expected_digest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_32_hex_token() {
        let t = generate_token().expect("token");
        assert_eq!(t.len(), 32);
        assert!(
            t.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
    }

    #[test]
    fn auth_compare_matches_ts() {
        assert!(is_authorized(None, None));
        assert!(!is_authorized(None, Some("secret")));
        assert!(!is_authorized(Some("wrong"), Some("secret")));
        assert!(is_authorized(Some("secret"), Some("secret")));
        assert_eq!(bearer_token(Some("Bearer abc")), Some("abc"));
        assert_eq!(bearer_token(Some("Basic abc")), None);
        assert_eq!(mcp_request_token(None, Some("tok")), Some("tok"));
        assert_eq!(mcp_request_token(Some("Bearer a"), Some("b")), Some("a"));
    }
}
