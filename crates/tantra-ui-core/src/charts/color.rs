//! Validated color specification for chart primitives (`ColorSpec`).
//!
//! Accepts either semantic palette tokens (`bull`, `bear`, `accent`, `warning`,
//! `neutral`, `muted`, `info`, `positive`, `critical`) or validated hex strings
//! (`#RRGGBB` or `#RRGGBBAA`, case-insensitive). Arbitrary CSS strings or
//! malformed hex values are rejected at parse and deserialization time.

use core::fmt;
use core::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::charts::candle::GeometryError;

/// Canonical semantic palette tokens accepted by [`ColorSpec`].
pub const SEMANTIC_COLOR_TOKENS: &[&str] = &[
    "bull", "bear", "accent", "warning", "neutral", "muted", "info", "positive", "critical",
];

/// Validated color specification: semantic palette token or `#RRGGBB`/`#RRGGBBAA` hex.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ColorSpec(String);

impl ColorSpec {
    /// Parse and validate a color token or `#RRGGBB` / `#RRGGBBAA` hex string.
    pub fn parse(raw: &str) -> Result<Self, GeometryError> {
        if SEMANTIC_COLOR_TOKENS.contains(&raw) {
            return Ok(Self(raw.to_string()));
        }
        if let Some(hex) = raw.strip_prefix('#')
            && (hex.len() == 6 || hex.len() == 8)
            && hex.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Ok(Self(raw.to_string()));
        }
        Err(GeometryError::InvalidGeometry)
    }

    /// Return the underlying validated color string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// If this color is a `#RRGGBB` or `#RRGGBBAA` hex value, return `(r, g, b)`.
    pub fn to_rgb(&self) -> Option<(u8, u8, u8)> {
        let hex = self.0.strip_prefix('#')?;
        if hex.len() != 6 && hex.len() != 8 {
            return None;
        }
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some((r, g, b))
    }
}

impl FromStr for ColorSpec {
    type Err = GeometryError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl fmt::Display for ColorSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for ColorSpec {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ColorSpec {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).map_err(|_| {
            serde::de::Error::custom(format!(
                "invalid ColorSpec '{raw}': expected semantic token or #RRGGBB/#RRGGBBAA hex"
            ))
        })
    }
}

impl JsonSchema for ColorSpec {
    fn schema_name() -> String {
        "ColorSpec".to_string()
    }

    fn json_schema(generator: &mut schemars::r#gen::SchemaGenerator) -> schemars::schema::Schema {
        String::json_schema(generator)
    }
}
