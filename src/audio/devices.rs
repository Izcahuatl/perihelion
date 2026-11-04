use cpal::traits::{DeviceTrait, HostTrait};

#[derive(Debug, Clone)]
pub struct InputDevice {
    pub label: String,

    pub id: Option<String>,
}

pub fn capture_device_label(device: &cpal::Device) -> String {
    device
        .description()
        .map(|description| {
            description
                .extended()
                .first()
                .cloned()
                .unwrap_or_else(|| description.name().to_string())
        })
        .unwrap_or_else(|_| "Unknown microphone".to_string())
}

pub fn get_available_devices() -> Vec<InputDevice> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .map(|d| capture_device_label(&d))
        .unwrap_or_else(|| "no microphone available".to_string());
    let mut devices = vec![InputDevice {
        label: format!("System default: {default_name}"),
        id: None,
    }];
    if let Ok(inputs) = host.input_devices() {
        for device in inputs {
            if let Ok(id) = device.id() {
                devices.push(InputDevice {
                    label: capture_device_label(&device),
                    id: Some(id.to_string()),
                });
            }
        }
    }
    devices
}

pub fn restore_selection(devices: &mut Vec<InputDevice>, saved_id: &str) -> usize {
    if saved_id.is_empty() {
        return 0;
    }
    if let Some(index) = devices
        .iter()
        .position(|d| d.id.as_deref() == Some(saved_id))
    {
        return index;
    }

    devices.push(InputDevice {
        label: "Unavailable microphone (refresh or choose another)".into(),
        id: Some(saved_id.into()),
    });
    devices.len() - 1
}

pub fn resolve_input_device(
    host: &cpal::Host,
    selected: &InputDevice,
) -> Result<cpal::Device, String> {
    match &selected.id {
        None => host
            .default_input_device()
            .ok_or_else(|| "No default microphone is available".to_string()),
        Some(id) => {
            let id = id
                .parse::<cpal::DeviceId>()
                .map_err(|e| format!("Invalid microphone ID: {e}"))?;
            host.device_by_id(&id)
                .filter(|d| d.supports_input())
                .ok_or_else(|| {
                    "Selected microphone is unavailable. Refresh or choose another input."
                        .to_string()
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn inventory() -> Vec<InputDevice> {
        vec![
            InputDevice {
                label: "System default: Microphone".into(),
                id: None,
            },
            InputDevice {
                label: "CABLE Output".into(),
                id: Some("cable".into()),
            },
            InputDevice {
                label: "Microphone".into(),
                id: Some("usb".into()),
            },
            InputDevice {
                label: "Microphone".into(),
                id: Some("headset".into()),
            },
        ]
    }
    #[test]
    fn default_selection_does_not_use_raw_enumeration_index_zero() {
        let mut devices = inventory();
        let index = restore_selection(&mut devices, "");
        assert_eq!(index, 0);
        assert_eq!(devices[index].id, None);
        assert_eq!(devices[1].id.as_deref(), Some("cable"));
    }
    #[test]
    fn named_selection_survives_reordering_and_duplicate_labels() {
        let mut devices = inventory();
        devices.swap(1, 3);
        let index = restore_selection(&mut devices, "headset");
        assert_eq!(index, 1);
        assert_eq!(devices[index].id.as_deref(), Some("headset"));
        assert_eq!(devices.len(), 4);
    }
    #[test]
    fn disconnected_selection_does_not_fall_back_to_a_different_input() {
        let mut devices = inventory();
        let index = restore_selection(&mut devices, "missing");
        assert_eq!(devices[index].id.as_deref(), Some("missing"));
        assert_eq!(restore_selection(&mut devices, "missing"), index);
        assert_eq!(devices.len(), 5);
    }
}
