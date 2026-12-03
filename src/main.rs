use std::env;

use anyhow::{Context, Result};

mod afc;
mod device;
mod ipa;
mod lockdown;
mod service;
mod sign;
mod tls;
mod usbmux;
mod watch;
mod keychain;
mod progress;
mod auto_refresh;

#[tokio::main()]
async fn main() -> Result<()> {
    let _ = tokio_rustls::rustls::crypto::ring::default_provider().install_default();

    let mut args = env::args().skip(1);
    let cmd = args
        .next()
        .context("usage: sideport <info|devices|apps|install|uninstall|login>")?;

    if cmd == "help" || cmd == "--help" || cmd == "-h" {
        println!("usage: sideport <info|devices|apps|install|uninstall|uninstall-all|login|watch|refresh|check-signing|auto-refresh>");
        return Ok(());
    }

    if cmd == "version" || cmd == "--version" || cmd == "-v" {
        println!("sideport {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    match cmd.as_str() {
        "info" => {
            let path = args.next().context("usage: sideport info <file.ipa>")?;
            ipa::read_info(&path)?;
        }
        "login" => sign::login().await?,
        "install" => {
            let path = args.next().context("usage: sideport install <file.ipa>")?;
            device::install(&path).await?;
        }
        "watch" => watch::run().await?,
        "uninstall" => {
            let bundle_id = args
                .next()
                .context("usage: sideport uninstall <bundle id>")?;
            device::uninstall(&bundle_id).await?;
        }
        "uninstall-all" => {
            let bundle_id = args
                .next()
                .context("usage: sideport uninstall-all <bundle id>")?;
            device::uninstall_with_profile(&bundle_id).await?;
        }
        "apps" => device::apps().await?,
        "devices" => device::list().await?,

        "refresh" => {
            let path = args.next().context("usage: sideport refresh <file.ipa>")?;
            device::refresh(&path).await?;
        }
        "check-signing" => {
            auto_refresh::check_signing().await?;
        }
        "auto-refresh" => {
            let hours = args
                .next()
                .context("usage: sideport auto-refresh <hours>")?
                .parse::<u64>()
                .context("hours must be a number")?;
            auto_refresh::run_auto_refresh(hours).await?;
        }
        _ => anyhow::bail!("unknown command: {cmd}. Run `sideport --help`."),
    }
    Ok(())
}
