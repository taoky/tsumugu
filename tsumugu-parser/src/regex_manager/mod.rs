pub mod v1;
pub mod v2;

use std::str::FromStr;

use regex::Regex;

// Submit an issue if you find this out-of-date!
// And assuming that all vars are distro_ver
const REGEX_REPLACEMENTS: &[(&str, &str)] = &[
    // https://endoflife.date/debian (including LTS, excluding ELTS)
    ("${DEBIAN_CURRENT}", "(?<distro_ver>bookworm|trixie)"),
    // https://endoflife.date/ubuntu (excluding ESM)
    ("${UBUNTU_LTS}", "(?<distro_ver>jammy|noble|resolute)"),
    ("${UBUNTU_NONLTS}", "(?<distro_ver>stonking)"),
    // https://endoflife.date/fedora
    ("${FEDORA_CURRENT}", "(?<distro_ver>44|45)"),
    // CentOS is no longer supported -- this regex is replaced to something that could match nothing
    (
        "${CENTOS_CURRENT}",
        "(?<distro_ver>NONEXISTFILENAMESOITCOULDNEVERMATCHANYTHING)",
    ),
    // https://endoflife.date/rhel (excluding ELCS)
    ("${RHEL_CURRENT}", "(?<distro_ver>8|9|10)"),
    // https://endoflife.date/opensuse
    ("${OPENSUSE_CURRENT}", r"(?<distro_ver>16\.0|16\.1)"),
    // https://endoflife.date/sles
    ("${SLES_CURRENT}", "(?<distro_ver>15|16)"),
];

/// ExpandedRegex contains inner and rev_inner, and would transparently add '/' before string
/// (and convert regex with ^). A warning would be given if text input contains '/' at front.
#[derive(Debug, Clone)]
pub struct ExpandedRegex {
    pub inner: Regex,
    /// v1 compatibility field
    rev_inner: Regex,
}

impl FromStr for ExpandedRegex {
    type Err = regex::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // If starts with ^ and not ^/, change start matching character from ^ to ^/
        let s = if s.starts_with('^') && !s.starts_with("^/") {
            &format!("^/{}", &s[1..])
        } else {
            s
        };
        let mut s1 = s.to_string();
        for (from, to) in REGEX_REPLACEMENTS {
            s1 = s1.replace(from, to);
        }
        let mut s2 = s.to_string();
        for (from, _) in REGEX_REPLACEMENTS.iter().rev() {
            s2 = s2.replace(from, "(?<distro_ver>.+)");
        }
        Ok(Self {
            inner: Regex::new(&s1)?,
            rev_inner: Regex::new(&s2)?,
        })
    }
}

// Delegate to inner
impl ExpandedRegex {
    fn text_transform(text: &str) -> String {
        if !text.starts_with('/') {
            tracing::warn!(
                "(unexpected internal input: string given to match_str shall start with /, anything wrong?)"
            );
            format!("/{}", text)
        } else {
            text.to_string()
        }
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.inner.is_match(&Self::text_transform(text))
    }

    /// v1 compatibility method
    pub fn is_others_match(&self, text: &str) -> bool {
        let text = &Self::text_transform(text);
        !self.inner.is_match(text) && self.rev_inner.is_match(text)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Comparison {
    Stop,
    /// v1 compatibility field
    ListOnly,
    Ok,
}

pub trait ExclusionManagerTrait: Send + Sync {
    fn match_str(&self, text: &str) -> Comparison;
}

pub fn get_exclusion_manager_v2(args: &[String]) -> Box<dyn ExclusionManagerTrait> {
    Box::new(v2::ExclusionManager::new(args))
}

pub fn get_exclusion_manager_v1(
    exclude: &[ExpandedRegex],
    include: &[ExpandedRegex],
) -> Box<dyn ExclusionManagerTrait> {
    Box::new(v1::ExclusionManager::new(exclude, include))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expanded_regex() {
        let regex = ExpandedRegex::from_str("^/deb/dists/${DEBIAN_CURRENT}").unwrap();
        assert!(regex.is_match("/deb/dists/bookworm/Release"));
        assert!(regex.is_match("/deb/dists/trixie/Release"));
        assert!(!regex.is_match("/deb/dists/bullseye/Release"));

        let regex = ExpandedRegex::from_str("^/ubuntu/dists/${UBUNTU_NONLTS}/").unwrap();
        assert!(regex.is_match("/ubuntu/dists/stonking/Release"));
        assert!(!regex.is_match("/ubuntu/dists/questing/Release"));

        let regex = ExpandedRegex::from_str("^/leap/${OPENSUSE_CURRENT}/").unwrap();
        assert!(regex.is_match("/leap/16.0/"));
        assert!(regex.is_match("/leap/16.1/"));
        assert!(!regex.is_match("/leap/15.6/"));
        assert!(!regex.is_match("/leap/16x1/"));
    }
}
