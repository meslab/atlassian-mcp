const SERVICE: &str = "atlassian-mcp";

pub fn account(site: &str, email: &str) -> String {
    format!("{email}@{site}")
}

#[cfg(target_os = "macos")]
pub fn store(site: &str, email: &str, token: &str) -> Result<(), String> {
    keyring::Entry::new(SERVICE, &account(site, email))
        .and_then(|entry| entry.set_password(token))
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
pub fn fetch(site: &str, email: &str) -> Option<String> {
    keyring::Entry::new(SERVICE, &account(site, email))
        .ok()?
        .get_password()
        .ok()
}

#[cfg(not(target_os = "macos"))]
pub fn store(_: &str, _: &str, _: &str) -> Result<(), String> {
    Err("the OS keychain is only supported on macOS".into())
}

#[cfg(not(target_os = "macos"))]
pub fn fetch(_: &str, _: &str) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_is_scoped_to_site_and_email() {
        assert_eq!(
            account("example.atlassian.net", "you@example.com"),
            "you@example.com@example.atlassian.net"
        );
    }
}
