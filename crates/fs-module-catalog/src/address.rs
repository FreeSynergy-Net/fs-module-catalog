//! Pattern: Value object + Specification – a source address that was admitted ([`Address`]), and the rule that admits it
//! ([`AddressPolicy`]). The address decides which transport code and helper programs run before anything is checked, so only an
//! admitted one can be cloned; and every spelling of one repository has one identity, so its rollback floor cannot be left behind.

use std::fmt;

use percent_encoding::percent_decode_str;
use url::Url;

/// Forges that treat owner and repository names without regard to case (and answer under `www.` too). Elsewhere paths keep their case.
const CASELESS_FORGES: [&str; 4] = ["github.com", "gitlab.com", "codeberg.org", "bitbucket.org"];
/// Default ports the `url` crate does not know.
const DEFAULT_PORTS: [(&str, u16); 2] = [("ssh", 22), ("git", 9418)];

/// Why an address is not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddressError {
    /// Not an absolute address with a host, or one with a password, a query, a fragment or a path that can be read two ways.
    NotAnAddress,
    /// This scheme is not allowed by the setting.
    Scheme(String),
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnAddress => f.write_str("not a usable source address"),
            Self::Scheme(s) => write!(f, "source addresses with the scheme {s}: are not allowed"),
        }
    }
}

impl std::error::Error for AddressError {}

/// An admitted address; only [`AddressPolicy::admit`] makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    location: Url,
    identity: String,
}

impl Address {
    /// What is cloned.
    #[must_use]
    pub fn location(&self) -> &str {
        self.location.as_str()
    }

    /// The same for every spelling of one repository; never cloned.
    #[must_use]
    pub fn identity(&self) -> &str {
        &self.identity
    }

    pub(crate) fn scheme(&self) -> &str {
        self.location.scheme()
    }
}

/// Which schemes a source address may have. The default is `https` alone; every other one is a setting of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressPolicy {
    schemes: Vec<String>,
}

impl Default for AddressPolicy {
    fn default() -> Self {
        Self {
            schemes: vec!["https".to_owned()],
        }
    }
}

impl AddressPolicy {
    /// Allows `scheme` (`file`, `ssh`, …) in addition.
    #[must_use]
    pub fn allowing(mut self, scheme: &str) -> Self {
        self.schemes.push(scheme.to_ascii_lowercase());
        self
    }

    /// The address of `text`, when it may be used.
    ///
    /// # Errors
    /// [`AddressError`]; a local path or `host:path` is not an address.
    pub fn admit(&self, text: &str) -> Result<Address, AddressError> {
        let location = Url::parse(text).map_err(|_| AddressError::NotAnAddress)?;
        if !self.schemes.iter().any(|s| s == location.scheme()) {
            return Err(AddressError::Scheme(location.scheme().to_owned()));
        }
        if location.password().is_some()
            || location.query().is_some()
            || location.fragment().is_some()
        {
            return Err(AddressError::NotAnAddress);
        }
        let identity = identity(&location).ok_or(AddressError::NotAnAddress)?;
        Ok(Address { location, identity })
    }
}

/// The identity of an address text, whether or not it may be used: also for what an older memory holds (a local path, `user@host:path`).
/// A text that is none of these stays as it is.
pub(crate) fn identity_of(text: &str) -> String {
    Url::parse(text)
        .ok()
        .and_then(|url| identity(&url))
        .or_else(|| older_spelling(text).and_then(|url| identity(&url)))
        .unwrap_or_else(|| text.to_owned())
}

fn older_spelling(text: &str) -> Option<Url> {
    if text.starts_with('/') {
        // Not `Url::from_file_path`: on Windows a path without a drive letter is no absolute path, but a leading slash is a file address everywhere.
        let mut url = Url::parse("file:///").ok()?;
        url.set_path(text);
        return Some(url);
    }
    let git = gix::url::parse(text.into()).ok()?;
    if git.scheme != gix::url::Scheme::Ssh || text.contains("://") {
        return None;
    }
    let path = std::str::from_utf8(&git.path).ok()?;
    Url::parse(&format!(
        "ssh://{}/{}",
        git.host()?,
        path.trim_start_matches('/')
    ))
    .ok()
}

/// Network transports share one identity (the same repository over `ssh` and `https` has one floor); `file` keeps its own.
fn identity(url: &Url) -> Option<String> {
    let file = url.scheme() == "file";
    let raw_host = percent_decode_str(url.host_str().unwrap_or(""))
        .decode_utf8()
        .ok()?
        .to_lowercase();
    let mut host = raw_host.trim_end_matches('.');
    if url.cannot_be_a_base()
        || (host.is_empty() && !file)
        || host.contains(['/', '?', '#', '@', '%', '\\'])
    {
        return None;
    }
    let forge = host.strip_prefix("www.").unwrap_or(host);
    let caseless = CASELESS_FORGES.contains(&forge);
    if caseless {
        host = forge;
    }

    let decoded = percent_decode_str(url.path())
        .decode_utf8()
        .ok()?
        .replace('\\', "/");
    if decoded.contains(['%', '?', '#']) || decoded.chars().any(char::is_control) {
        return None;
    }
    let segments: Vec<&str> = decoded.split('/').filter(|s| !s.is_empty()).collect();
    if segments.iter().any(|s| *s == "." || *s == "..") {
        return None;
    }
    let mut path = segments.join("/");
    if caseless {
        path = path.to_lowercase();
    }
    loop {
        let shorter = path.trim_end_matches('/');
        let shorter = shorter.strip_suffix(".git").unwrap_or(shorter);
        if shorter.len() == path.len() {
            break;
        }
        path.truncate(shorter.len());
    }

    let scheme = if file { "file" } else { "https" };
    let mut out = Url::parse(&format!("{scheme}://{host}/")).ok()?;
    let port = url
        .port()
        .filter(|p| !DEFAULT_PORTS.contains(&(url.scheme(), *p)));
    if port.is_some() {
        out.set_port(port).ok()?;
    }
    out.set_path(&path);
    Some(out.into())
}

#[cfg(test)]
mod tests;
