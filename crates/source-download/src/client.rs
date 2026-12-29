//! The connection with a server.

use reqwest::Url;
use reqwest::blocking::Client;
use reqwest::redirect::Policy;
use std::net::IpAddr;
use std::time::Duration;

use crate::address::{resolve_public_addresses, unbracket_host};
use crate::error::DownloadError;

pub(crate) const USER_AGENT: &str = "Moogle-Workshop/0.1";
/// Enough for the largest mods with a slow connection.
pub(crate) const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(2 * 60 * 60);

/// A client for the server of a reviewed URL. It connects to the same address that is checked
/// here.
pub(crate) fn client_of(
    url: &Url,
    redirects: Policy,
    timeout: Duration,
) -> Result<Client, DownloadError> {
    let host = unbracket_host(url.host_str().expect("reviewed URL always has a host"));
    let addresses = resolve_public_addresses(host)?;
    let mut builder = Client::builder()
        .redirect(redirects)
        .no_proxy()
        .connect_timeout(Duration::from_secs(15))
        .timeout(timeout);
    if host.parse::<IpAddr>().is_err() {
        builder = builder.resolve_to_addrs(host, &addresses);
    }
    Ok(builder.build()?)
}
