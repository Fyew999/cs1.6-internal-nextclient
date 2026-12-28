//! Cross-platform byte-signature scanner with wildcard (`None` / `?`) support.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsePatternError {
    pub token: String,
}

impl fmt::Display for ParsePatternError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid pattern token: {:?}", self.token)
    }
}

impl std::error::Error for ParsePatternError {}

/// Scans `haystack` for the first occurrence of `pattern`.
/// `None` elements act as single-byte wildcards.
pub fn scan_bytes(haystack: &[u8], pattern: &[Option<u8>]) -> Option<usize> {
    if pattern.is_empty() || pattern.len() > haystack.len() {
        return None;
    }

    let limit = haystack.len() - pattern.len();
    'outer: for i in 0..=limit {
        for (j, &expected) in pattern.iter().enumerate() {
            if let Some(byte) = expected
                && haystack[i + j] != byte
            {
                continue 'outer;
            }
        }
        return Some(i);
    }
    None
}

/// Parses an IDA-style signature string such as `"55 89 E5 ? ? 8B 45"`.
/// Rejects malformed tokens instead of silently treating them as wildcards.
pub fn parse_pattern(sig: &str) -> Result<Vec<Option<u8>>, ParsePatternError> {
    sig.split_whitespace()
        .map(|tok| {
            if tok == "?" || tok == "??" {
                Ok(None)
            } else if tok.len() == 2
                && let Ok(byte) = u8::from_str_radix(tok, 16)
            {
                Ok(Some(byte))
            } else {
                Err(ParsePatternError {
                    token: tok.to_owned(),
                })
            }
        })
        .collect()
}
