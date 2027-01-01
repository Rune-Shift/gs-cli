use std::{future::Future, pin::Pin};

use google_sheets4::oauth2::authenticator_delegate::InstalledFlowDelegate;

/// Opens the user's browser for the Google sign-in (§8: "gs opens the browser").
pub struct BrowserDelegate;

impl InstalledFlowDelegate for BrowserDelegate {
    fn present_user_url<'a>(
        &'a self,
        url: &'a str,
        _need_code: bool,
    ) -> Pin<Box<dyn Future<Output = Result<String, String>> + Send + 'a>> {
        Box::pin(async move {
            eprintln!("Opening browser for Google sign-in — approve the access request there.");
            let opener = if cfg!(target_os = "macos") {
                "open"
            } else {
                "xdg-open"
            };
            if std::process::Command::new(opener).arg(url).spawn().is_err() {
                eprintln!("Could not open a browser — visit: {}", url);
            }
            Ok(String::new())
        })
    }
}
