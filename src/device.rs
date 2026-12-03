use anyhow::{Context, Result};
use serde::Deserialize;

use crate::afc::Afc;
use crate::lockdown::Lockdown;
use crate::service::Service;
use crate::tls::{self, Stream};
use crate::usbmux::{Device, Usbmux};

const LOCKDOWN_PORT: u16 = 62078;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ProfileListResponse {
    profile_list: Vec<Profile>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Profile {
    pub profile_uuid: String,
    pub profile_name: String,
    #[serde(rename = "ProfileType")]
    pub profile_type: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BrowseResponse {
    status: String,
    #[serde(default)]
    current_list: Vec<App>,
}

#[derive(Debug, Deserialize)]
struct App {
    #[serde(rename = "CFBundleIdentifier")]
    bundle_id: String,
    #[serde(rename = "CFBundleDisplayName")]
    name: Option<String>,
    #[serde(rename = "CFBundleShortVersionString")]
    version: Option<String>,
}

pub async fn list_profiles(device: &Device) -> Result<Vec<Profile>> {
    let mut service = open_service(device, "com.apple.managedconfiguration").await?;

    let mut request = plist::Dictionary::new();
    request.insert("Command".into(), "GetProfiles".into());

    service.send(&request).await?;

    let payload = service.recv().await?;
    let response: ProfileListResponse = plist::from_bytes(&payload)?;

    Ok(response.profile_list)
}
async fn list_apps(device: &Device) -> Result<Vec<App>> {
    let mut service = open_service(device, "com.apple.mobile.installation_proxy").await?;
    let attributes: Vec<plist::Value> = vec![
        "CFBundleIdentifier".into(),
        "CFBundleDisplayName".into(),
        "CFBundleShortVersionString".into(),
    ];

    let mut options = plist::Dictionary::new();
    options.insert("ApplicationType".into(), "User".into());
    options.insert("ReturnAttributes".into(), plist::Value::Array(attributes));

    let mut request = plist::Dictionary::new();
    request.insert("Command".into(), "Browse".into());
    request.insert("ClientOptions".into(), plist::Value::Dictionary(options));

    service.send(&request).await?;

    let mut apps = Vec::new();

    loop {
        let payload = service.recv().await?;
        let response: BrowseResponse = plist::from_bytes(&payload)?;

        apps.extend(response.current_list);

        if response.status == "Complete" {
            break;
        }
    }

    Ok(apps)
}

pub async fn apps() -> Result<()> {
    let device = first_device().await?;

    for app in list_apps(&device).await? {
        println!(
            "{} {} ({})",
            app.name.as_deref().unwrap_or("?"),
            app.version.as_deref().unwrap_or("?"),
            app.bundle_id
        );
    }

    Ok(())
}

pub async fn uninstall(bundle_id: &str) -> Result<()> {
    let device = first_device().await?;

    let installed = list_apps(&device).await?;
    if !installed.iter().any(|app| app.bundle_id == bundle_id) {
        anyhow::bail!("{bundle_id} is not installed");
    }

    let mut service = open_service(&device, "com.apple.mobile.installation_proxy").await?;

    let mut request = plist::Dictionary::new();
    request.insert("Command".into(), "Uninstall".into());
    request.insert("ApplicationIdentifier".into(), bundle_id.into());
    service.send(&request).await?;

    loop {
        let payload = service.recv().await?;
        let response: InstallResponse = plist::from_bytes(&payload)?;

        if let Some(error) = response.error {
            anyhow::bail!("uninstall failed: {error}");
        }

        if response.status.as_deref() == Some("Complete") {
            break;
        }
    }
    println!("removed {bundle_id}");

    Ok(())
}

pub async fn remove_profile(device: &Device, profile_uuid: &str) -> Result<()> {
    let mut service = open_service(device, "com.apple.managedconfiguration").await?;

    let mut request = plist::Dictionary::new();
    request.insert("Command".into(), "RemoveProfile".into());
    request.insert("ProfileUUID".into(), profile_uuid.into());

    service.send(&request).await?;

    let payload = service.recv().await?;
    let response: InstallResponse = plist::from_bytes(&payload)?;

    if let Some(error) = response.error {
        anyhow::bail!("remove profile failed: {error}");
    }
    if response.status.as_deref() != Some("Complete") {
        anyhow::bail!("remove profile did not complete");
    }

    println!("removed profile {profile_uuid}");
    Ok(())
}

pub async fn uninstall_with_profile(bundle_id: &str) -> Result<()> {
    let device = first_device().await?;

    uninstall(bundle_id).await?;

    let profiles = list_profiles(&device).await?;
    for profile in profiles {
        if profile.profile_type == "Configuration"
            || profile.profile_name.contains("iPhone Developer")
        {
            remove_profile(&device, &profile.profile_uuid).await?;
        }
    }

    Ok(())
}

pub async fn open_lockdown(device: &Device) -> Result<Lockdown> {
    let mux = Usbmux::connect().await?;
    let stream = mux.connect_port(device.device_id, LOCKDOWN_PORT).await?;

    Ok(Lockdown::new(stream))
}

pub async fn open_session(device: &Device) -> Result<Lockdown> {
    let mut mux = Usbmux::connect().await?;
    let record = mux
        .read_pair_record(&device.properties.serial_number)
        .await?;

    let lockdown = open_lockdown(device).await?;

    lockdown.start_session(&record).await
}

pub async fn open_stream(device: &Device, name: &str) -> Result<Box<dyn Stream>> {
    let mut mux = Usbmux::connect().await?;
    let record = mux
        .read_pair_record(&device.properties.serial_number)
        .await?;

    let lockdown = open_lockdown(device).await?;
    let mut session = lockdown.start_session(&record).await?;
    let info = session.start_service(name).await?;

    let mux = Usbmux::connect().await?;
    let stream = mux.connect_port(device.device_id, info.port).await?;
    let mut stream: Box<dyn Stream> = Box::new(stream);

    if info.enable_service_ssl {
        stream = tls::connect(stream, &record).await?;
    }

    Ok(stream)
}

pub async fn open_service(device: &Device, name: &str) -> Result<Service> {
    Ok(Service::new(open_stream(device, name).await?))
}

pub async fn first_device() -> Result<Device> {
    let mut mux = Usbmux::connect().await?;
    let devices = mux.devices().await?;

    let usb = devices
        .iter()
        .position(|d| d.properties.connection_type == "USB")
        .unwrap_or(0);

    devices.into_iter().nth(usb).context("no device found")
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct InstallResponse {
    status: Option<String>,
    percent_complete: Option<u64>,
    error: Option<String>,
    error_description: Option<String>,
}

use crate::progress::{ProgressEvent, ProgressSender};

async fn install_signed(
    device: &Device,
    path: &str,
    progress: Option<ProgressSender>,
) -> Result<()> {
    let name = std::path::Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .context("bad ipa path")?;
    let remote = format!("PublicStaging/{name}");

    let mut afc = Afc::new(open_stream(device, "com.apple.afc").await?);
    afc.make_dir("PublicStaging").await?;
    afc.upload(path, &remote, progress.clone()).await?;

    let mut service = open_service(device, "com.apple.mobile.installation_proxy").await?;

    let mut request = plist::Dictionary::new();
    request.insert("Command".into(), "Install".into());
    request.insert("PackagePath".into(), remote.into());
    request.insert(
        "ClientOptions".into(),
        plist::Value::Dictionary(plist::Dictionary::new()),
    );

    service.send(&request).await?;

    if let Some(tx) = &progress {
        let _ = tx.send(ProgressEvent::Started { total_bytes: 0 });
    }

    loop {
        let payload = service.recv().await?;
        let response: InstallResponse = plist::from_bytes(&payload)?;

        if let Some(error) = response.error {
            if let Some(tx) = &progress {
                let _ = tx.send(ProgressEvent::Failed {
                    error: error.clone(),
                });
            }
            anyhow::bail!(
                "install failed: {error}: {}",
                response.error_description.unwrap_or_default()
            );
        }

        let status = response.status.unwrap_or_default();
        if status == "Complete" {
            break;
        }

        let percent = response.percent_complete.unwrap_or(0) as u8;
        if let Some(tx) = &progress {
            let _ = tx.send(ProgressEvent::Progress {
                bytes_done: 0,
                total_bytes: 0,
                percent,
                message: status.clone(),
            });
        }
    }

    if let Some(tx) = progress {
        let _ = tx.send(ProgressEvent::Completed {
            message: "installed".to_string(),
        });
    }

    Ok(())
}

pub async fn install(path: &str) -> Result<()> {
    let device = first_device().await?;

    let mut lockdown = open_lockdown(&device).await?;
    let info = lockdown.get_values().await?;

    let signed =
        crate::sign::sign_ipa(path, &info.device_name, &device.properties.serial_number).await?;
    let path = signed.to_str().context("bad signed ipa path")?;

    let (tx, mut rx) = crate::progress::progress_channel();
    tokio::spawn(async move {
        while let Some(event) = rx.recv().await {
            println!("{}", event.to_json().unwrap_or_default());
        }
    });

    install_signed(&device, path, Some(tx)).await
}

pub async fn refresh(path: &str) -> Result<()> {
    let device = first_device().await?;

    let mut lockdown = open_lockdown(&device).await?;
    let info = lockdown.get_values().await?;

    let signed =
        crate::sign::sign_ipa(path, &info.device_name, &device.properties.serial_number).await?;
    let path = signed.to_str().context("bad signed ipa path")?;

    let bundle_id = crate::ipa::bundle_id(path).context("cannot read bundle id from ipa")?;

    let _ = uninstall(&bundle_id).await;

    let (tx, mut rx) = crate::progress::progress_channel();
    tokio::spawn(async move {
        while let Some(event) = rx.recv().await {
            println!("{}", event.to_json().unwrap_or_default());
        }
    });

    install_signed(&device, path, Some(tx)).await
}

pub async fn list() -> Result<()> {
    let mut mux = Usbmux::connect().await?;
    let devices = mux.devices().await?;

    if devices.is_empty() {
        println!("no device found");
    }
    for d in &devices {
        println!(
            "{} ({}), id {}",
            d.properties.serial_number, d.properties.connection_type, d.device_id
        );

        let mut lockdown = open_lockdown(d).await?;
        let info = lockdown.get_values().await?;
        println!(
            "  {}, {}, iOS {}",
            info.device_name, info.product_type, info.product_version
        );

        let mut session = open_session(d).await?;
        let info = session.get_values().await?;
        println!("  secure session ok, {}", info.device_name);
    }

    Ok(())
}
