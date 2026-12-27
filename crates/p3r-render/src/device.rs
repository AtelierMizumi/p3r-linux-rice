use crate::RenderError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    Integrated,
    Discrete,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub name: String,
    pub vendor_id: u32,
    pub device_type: DeviceKind,
    pub api_version: (u32, u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    pub vendor_id: u32,
    pub min_api: (u32, u32),
}

impl Policy {
    /// Intel (0x8086), Vulkan 1.3 or newer.
    pub fn intel_igpu() -> Policy {
        Policy { vendor_id: 0x8086, min_api: (1, 3) }
    }

    /// The card the desktop draws on. `P3R_GPU` (intel, amd, nvidia or software) decides if it is set, otherwise the
    /// hardware does: an Intel card before an AMD one before an NVIDIA one, so a hybrid laptop's NVIDIA card can sleep.
    pub fn for_this_machine() -> Policy {
        let asked = std::env::var("P3R_GPU").unwrap_or_default();
        Policy { vendor_id: vendor_named(&asked).unwrap_or_else(|| preferred_vendor(&drm_vendors("/sys/class/drm".as_ref()))), min_api: (1, 3) }
    }
}

const INTEL: u32 = 0x8086;
const AMD: u32 = 0x1002;
const NVIDIA: u32 = 0x10de;
/// `VK_VENDOR_ID_MESA`: lavapipe, which draws on the processor.
const SOFTWARE: u32 = 0x10005;

fn vendor_named(name: &str) -> Option<u32> {
    match name {
        "intel" => Some(INTEL),
        "amd" => Some(AMD),
        "nvidia" => Some(NVIDIA),
        "software" => Some(SOFTWARE),
        _ => None,
    }
}

/// Intel when nothing is known, so that the error names the card this was made for.
fn preferred_vendor(present: &[u32]) -> u32 {
    [INTEL, AMD, NVIDIA].into_iter().find(|v| present.contains(v)).unwrap_or(INTEL)
}

/// PCI vendors of the graphics cards, read without opening any of them.
fn drm_vendors(dir: &std::path::Path) -> Vec<u32> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    rd.flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("device/vendor")).ok())
        .filter_map(|v| u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).ok())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SelectError {
    #[error("no device with vendor 0x{wanted:04x}; found vendors {found:04x?}")]
    NoMatchingVendor { wanted: u32, found: Vec<u32> },
    #[error("{name} supports Vulkan {have:?} but {need:?} is required")]
    ApiTooOld { name: String, have: (u32, u32), need: (u32, u32) },
}

/// Index of the device to use. Never falls back to a different vendor.
pub fn select_device(devices: &[DeviceInfo], policy: Policy) -> Result<usize, SelectError> {
    let same_vendor: Vec<usize> = (0..devices.len()).filter(|&i| devices[i].vendor_id == policy.vendor_id).collect();
    if same_vendor.is_empty() {
        return Err(SelectError::NoMatchingVendor {
            wanted: policy.vendor_id,
            found: devices.iter().map(|d| d.vendor_id).collect(),
        });
    }
    let usable: Vec<usize> = same_vendor.iter().copied().filter(|&i| devices[i].api_version >= policy.min_api).collect();
    if usable.is_empty() {
        let d = &devices[same_vendor[0]];
        return Err(SelectError::ApiTooOld { name: d.name.clone(), have: d.api_version, need: policy.min_api });
    }
    Ok(usable
        .iter()
        .copied()
        .find(|&i| devices[i].device_type == DeviceKind::Integrated)
        .unwrap_or(usable[0]))
}

/// Vulkan driver (ICD) files whose name starts with `prefix`, searched in `dirs` in order.
pub fn find_icd_files(prefix: &str, dirs: &[std::path::PathBuf]) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        let mut here: Vec<_> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json") && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix)))
            .collect();
        here.sort();
        found.extend(here);
    }
    found
}

fn icd_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Some(h) = std::env::var_os("HOME") {
        dirs.push(std::path::PathBuf::from(h).join(".local/share/vulkan/icd.d"));
    }
    dirs.push("/etc/vulkan/icd.d".into());
    if let Some(x) = std::env::var_os("XDG_DATA_DIRS") {
        dirs.extend(std::env::split_paths(&x).map(|p| p.join("vulkan/icd.d")));
    }
    dirs.push("/usr/local/share/vulkan/icd.d".into());
    dirs.push("/usr/share/vulkan/icd.d".into());
    dirs
}

static ICD_RESULT: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();

/// Keeps the Vulkan loader away from other vendors' drivers: loading the NVIDIA driver opens its device and wakes
/// the discrete GPU even when it is never used. Sets `VK_DRIVER_FILES` to the policy vendor's driver files unless
/// the caller already chose drivers (their choice, their responsibility). A missing driver file is an error, and
/// the error is remembered: every later call fails the same way instead of letting the loader scan all drivers.
pub(crate) fn restrict_loader_to(policy: Policy) -> Result<(), RenderError> {
    let prefixes: &[&str] = match policy.vendor_id {
        INTEL => &["intel_icd"],
        AMD => &["radeon_icd"],
        NVIDIA => &["nvidia_icd", "nouveau_icd"],
        SOFTWARE => &["lvp_icd"],
        _ => return Ok(()),
    };
    if std::env::var_os("VK_DRIVER_FILES").is_some() || std::env::var_os("VK_ICD_FILENAMES").is_some() {
        return Ok(());
    }
    ICD_RESULT
        .get_or_init(|| {
            let dirs = icd_dirs();
            let files = prefixes.iter().map(|p| find_icd_files(p, &dirs)).find(|f| !f.is_empty()).unwrap_or_default();
            if files.is_empty() {
                return Err(format!("no Vulkan driver file {}*.json found for vendor 0x{:04x}; refusing to enumerate other GPUs", prefixes[0], policy.vendor_id));
            }
            let joined = std::env::join_paths(&files).expect("paths without ':'");
            // Once per process, before the first Vulkan call (edition 2021: a plain call).
            // The marker lets `p3r-actions::launch` strip exactly this restriction from launched apps.
            std::env::set_var("P3R_DRIVER_RESTRICTED", &joined);
            std::env::set_var("VK_DRIVER_FILES", joined);
            Ok(())
        })
        .clone()
        .map_err(RenderError::NoLoader)
}

pub(crate) fn describe(instance: &ash::Instance, d: ash::vk::PhysicalDevice) -> DeviceInfo {
    use ash::vk;
    let p = unsafe { instance.get_physical_device_properties(d) };
    let name = p.device_name_as_c_str().map(|c| c.to_string_lossy().into_owned()).unwrap_or_default();
    DeviceInfo {
        name,
        vendor_id: p.vendor_id,
        device_type: match p.device_type {
            vk::PhysicalDeviceType::INTEGRATED_GPU => DeviceKind::Integrated,
            vk::PhysicalDeviceType::DISCRETE_GPU => DeviceKind::Discrete,
            _ => DeviceKind::Other,
        },
        api_version: (vk::api_version_major(p.api_version), vk::api_version_minor(p.api_version)),
    }
}

/// Lists Vulkan physical devices (no surface needed).
pub fn enumerate() -> Result<Vec<DeviceInfo>, RenderError> {
    use ash::vk;
    let entry = unsafe { ash::Entry::load() }.map_err(|e| RenderError::NoLoader(e.to_string()))?;
    let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
    let info = vk::InstanceCreateInfo::default().application_info(&app);
    let instance = unsafe { entry.create_instance(&info, None) }.map_err(|e| RenderError::NoLoader(e.to_string()))?;
    let result = unsafe { instance.enumerate_physical_devices() }.map_err(|e| RenderError::Vulkan(e.to_string())).map(|ds| {
        ds.into_iter()
            .map(|d| describe(&instance, d))
            .collect()
    });
    unsafe { instance.destroy_instance(None) };
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_is_intel_before_amd_before_nvidia() {
        assert_eq!(preferred_vendor(&[NVIDIA, INTEL]), INTEL);
        assert_eq!(preferred_vendor(&[NVIDIA, AMD]), AMD);
        assert_eq!(preferred_vendor(&[NVIDIA]), NVIDIA);
        assert_eq!(preferred_vendor(&[]), INTEL);
        assert_eq!((vendor_named("amd"), vendor_named("software"), vendor_named("")), (Some(AMD), Some(SOFTWARE), None));
    }

    #[test]
    fn cards_are_read_from_their_vendor_files() {
        let d = tempfile::tempdir().unwrap();
        for (card, vendor) in [("card0", Some("0x1002\n")), ("card0-DP-1", None), ("card1", Some("0x10de\n"))] {
            std::fs::create_dir_all(d.path().join(card).join("device")).unwrap();
            if let Some(v) = vendor {
                std::fs::write(d.path().join(card).join("device/vendor"), v).unwrap();
            }
        }
        let mut got = drm_vendors(d.path());
        got.sort_unstable();
        assert_eq!(got, [AMD, NVIDIA]);
        assert!(drm_vendors("/nonexistent".as_ref()).is_empty());
    }

    #[test]
    fn icd_files_are_matched_by_prefix_and_extension_in_directory_order() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        for (d, n) in [(&a, "intel_icd.json"), (&a, "nvidia_icd.json"), (&a, "intel_icd.txt"), (&b, "intel_icd.x86_64.json"), (&b, "intel_hasvk_icd.json")] {
            std::fs::write(d.path().join(n), "{}").unwrap();
        }
        let got = find_icd_files("intel_icd", &[a.path().to_path_buf(), b.path().to_path_buf(), "/nonexistent".into()]);
        assert_eq!(got, vec![a.path().join("intel_icd.json"), b.path().join("intel_icd.x86_64.json")]);
    }

    fn dev(name: &str, vendor: u32, kind: DeviceKind, api: (u32, u32)) -> DeviceInfo {
        DeviceInfo { name: name.into(), vendor_id: vendor, device_type: kind, api_version: api }
    }

    #[test]
    fn picks_intel_when_both_present() {
        let d = [dev("nv", 0x10de, DeviceKind::Discrete, (1, 3)), dev("xe", 0x8086, DeviceKind::Integrated, (1, 3))];
        assert_eq!(select_device(&d, Policy::intel_igpu()), Ok(1));
    }
    #[test]
    fn only_nvidia_is_an_error_not_a_fallback() {
        let d = [dev("nv", 0x10de, DeviceKind::Discrete, (1, 3))];
        assert_eq!(
            select_device(&d, Policy::intel_igpu()),
            Err(SelectError::NoMatchingVendor { wanted: 0x8086, found: vec![0x10de] })
        );
    }
    #[test]
    fn intel_below_1_3_is_api_too_old() {
        let d = [dev("old", 0x8086, DeviceKind::Integrated, (1, 2)), dev("nv", 0x10de, DeviceKind::Discrete, (1, 3))];
        assert_eq!(
            select_device(&d, Policy::intel_igpu()),
            Err(SelectError::ApiTooOld { name: "old".into(), have: (1, 2), need: (1, 3) })
        );
    }
    #[test]
    fn two_intel_devices_prefers_integrated() {
        let d = [dev("arc", 0x8086, DeviceKind::Discrete, (1, 3)), dev("xe", 0x8086, DeviceKind::Integrated, (1, 3))];
        assert_eq!(select_device(&d, Policy::intel_igpu()), Ok(1));
    }
    #[test]
    fn empty_list_is_error() {
        assert_eq!(
            select_device(&[], Policy::intel_igpu()),
            Err(SelectError::NoMatchingVendor { wanted: 0x8086, found: vec![] })
        );
    }
    #[test]
    fn enumerate_lists_this_machine() {
        match enumerate() {
            Ok(v) => assert!(!v.is_empty()),
            Err(e) => eprintln!("SKIPPED: {e}"),
        }
    }
}
