//! Browser-selected cookies for a single download origin. Keep duplicate
//! names (distinct paths), apply scope again on redirects and expire on resume.
use reqwest::{Url, header::HeaderValue};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadCookie {
    name: String,
    value: String,
    domain: String,
    path: String,
    host_only: bool,
    secure: bool,
    expiration_date: Option<f64>,
}

impl DownloadCookie {
    fn matches(&self, url: &Url) -> bool {
        let Some(host) = url.host_str() else {
            return false;
        };
        let domain = self.domain.trim_start_matches('.').to_ascii_lowercase();
        let path = url.path();
        let domain_ok = host == domain
            || (!self.host_only
                && host.parse::<std::net::IpAddr>().is_err()
                && host.ends_with(&format!(".{domain}")));
        let path_ok = self.path.starts_with('/')
            && (path == self.path
                || (path.starts_with(&self.path)
                    && (self.path.ends_with('/')
                        || path.as_bytes().get(self.path.len()) == Some(&b'/'))));
        domain_ok
            && path_ok
            && (!self.secure || url.scheme() == "https")
            && self
                .expiration_date
                .is_none_or(|time| time > super::model::now() as f64 / 1000.)
            && !self.name.is_empty()
            && !self.name.contains(['=', ';', '\n', '\r'])
            && !self.value.contains([';', '\n', '\r'])
    }
}

pub(super) fn header(jar: &[DownloadCookie], url: &Url) -> Option<HeaderValue> {
    let mut cookies: Vec<_> = jar.iter().filter(|c| c.matches(url)).collect();
    if cookies.is_empty() {
        return None;
    }
    cookies.sort_by_key(|c| std::cmp::Reverse(c.path.len()));
    let text = cookies
        .iter()
        .map(|c| format!("{}={}", c.name, c.value))
        .collect::<Vec<_>>()
        .join("; ");
    let mut value = HeaderValue::from_str(&text).ok()?;
    value.set_sensitive(true);
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_names_are_ordered_and_restricted_to_their_scope() {
        let a = DownloadCookie {
            name: "id".into(),
            value: "base".into(),
            domain: ".example.test".into(),
            path: "/".into(),
            host_only: false,
            secure: true,
            expiration_date: None,
        };
        let b = DownloadCookie {
            path: "/get".into(),
            value: "specific".into(),
            ..a.clone()
        };
        let c = DownloadCookie {
            expiration_date: Some(0.),
            ..a.clone()
        };
        let jar = [a, b, c];
        let at = |url| header(&jar, &Url::parse(url).unwrap());
        assert_eq!(
            at("https://cdn.example.test/get/file").unwrap(),
            "id=specific; id=base"
        );
        assert_eq!(at("https://cdn.example.test/getter").unwrap(), "id=base");
        assert!(at("https://otherexample.test/get").is_none());
        assert!(at("http://example.test/get").is_none());
    }
}
