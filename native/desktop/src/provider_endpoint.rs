use loklm_core::{Error, Result};
use reqwest::Url;

pub fn parse(input: &str) -> Result<Url> {
    let url = Url::parse(input.trim())
        .map_err(|_| Error::Invalid("Enter a valid Ollama endpoint URL".into()))?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(Error::Invalid(
            "Use an HTTP(S) endpoint without credentials, query, or fragment".into(),
        ));
    }
    Ok(url)
}

pub fn is_local(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    if host == "localhost" {
        return true;
    }
    host.trim_matches(['[', ']'])
        .parse::<std::net::IpAddr>()
        .is_ok_and(|ip| match ip {
            std::net::IpAddr::V4(ip) => ip.is_loopback(),
            std::net::IpAddr::V6(ip) => {
                ip.is_loopback() || ip.to_ipv4_mapped().is_some_and(|ip| ip.is_loopback())
            }
        })
}

pub fn request_url(url: &Url, allowed_remote: bool, action: &str) -> Result<Url> {
    if !is_local(url) && !allowed_remote {
        return Err(Error::Invalid(
            "Confirm this remote Ollama endpoint with your account password first".into(),
        ));
    }
    let mut url = url.clone();
    if url.scheme() == "http" && url.host_str() == Some("localhost") {
        url.set_host(Some("127.0.0.1"))
            .map_err(|_| Error::Authentication)?;
    }
    let path = format!("{}/api/{action}", url.path().trim_end_matches('/'));
    url.set_path(&path);
    Ok(url)
}
