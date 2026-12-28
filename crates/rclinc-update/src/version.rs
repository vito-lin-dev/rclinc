//! Version numbers.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

/// The version of a release, such as `0.1.1`. There is no way to write a pre-release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    /// Reads the tag of a release, which has to be `v<number>.<number>.<number>`.
    pub fn from_tag(tag: &str) -> Option<Self> {
        tag.strip_prefix('v')?.parse().ok()
    }

    /// The version of this program.
    pub fn own() -> Self {
        // Always has this format, which a test checks.
        crate::OWN.parse().unwrap_or(Self([0; 3]))
    }
}

/// A text is not a version number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoVersion;

impl fmt::Display for NoVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a version such as 0.1.1")
    }
}

impl std::error::Error for NoVersion {}

impl FromStr for Version {
    type Err = NoVersion;

    fn from_str(text: &str) -> Result<Self, NoVersion> {
        let mut parts = text.split('.');
        let mut number = || {
            let part = parts.next().ok_or(NoVersion)?;
            // `parse` would also take a sign.
            let is_number = part.bytes().all(|byte| byte.is_ascii_digit());
            let is_usual = part == "0" || !part.starts_with('0');
            match part.parse() {
                Ok(number) if is_number && is_usual => Ok(number),
                _ => Err(NoVersion),
            }
        };
        let version = Self([number()?, number()?, number()?]);
        match parts.next() {
            None => Ok(version),
            Some(_) => Err(NoVersion),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

impl Serialize for Version {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Version {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_by_number() {
        let version = |text: &str| text.parse::<Version>().unwrap();
        assert!(version("0.1.10") > version("0.1.9"));
        assert!(version("0.2.0") > version("0.1.99"));
        assert!(version("1.0.0") > version("0.99.99"));
        assert_eq!(version("0.1.1").to_string(), "0.1.1");
        assert_eq!(Version::own().to_string(), crate::OWN);
        assert!(Version::own() > version("0.0.9"));
    }

    #[test]
    fn invariant_s24_only_the_tag_of_a_release_is_a_version() {
        assert_eq!(Version::from_tag("v1.2.3"), Some(Version([1, 2, 3])));
        for tag in [
            "",
            "v",
            "1.2.3",
            "v1.2",
            "v1.2.3.4",
            "v1.2.3-rc.1",
            "v1.2.3+build",
            "V1.2.3",
            "v1.2.3 ",
            " v1.2.3",
            "v1.2.3\n",
            "v1.2.\u{663}",
            "v+1.2.3",
            "v-1.2.3",
            "v1..3",
            "v01.2.3",
            "v1.2.99999999999",
            "v1.2.3<b>",
            "https://example.com/v1.2.3",
        ] {
            assert_eq!(Version::from_tag(tag), None, "{tag:?}");
        }
    }
}
