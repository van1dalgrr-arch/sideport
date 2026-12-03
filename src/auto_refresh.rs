use crate::device;
use crate::keychain;
use anyhow::Result;
use std::time::Duration;

pub async fn check_signing() -> Result<()> {
    let device = device::first_device().await?;
    let profiles = device::list_profiles(&device).await?;

    println!("Checking signing profiles...");
    for profile in profiles {
        println!(
            "  Profile: {} (type: {})",
            profile.profile_name, profile.profile_type
        );
    }
    Ok(())
}

pub async fn run_auto_refresh(interval_hours: u64) -> Result<()> {
    let interval = Duration::from_hours(interval_hours);

    loop {
        println!("Auto-refresh check: {}", chrono::Utc::now());

        if keychain::load_apple_id()?.is_none() {
            println!("No Apple ID saved, skipping auto-refresh");
        } else {
            let _ = check_signing().await;
        }

        tokio::time::sleep(interval).await;
    }
}
