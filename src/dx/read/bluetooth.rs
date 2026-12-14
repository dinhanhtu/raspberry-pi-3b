// The Bluetooth panel's wire shapes: the adapter, its known devices, and the
// volume of every speaker that is playing.

use super::BluetoothRead;

#[cfg(feature = "server")]
use super::audio::BtControl;

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Controller {
    pub available: bool,
    pub name: String,
    pub powered: bool,
    pub discoverable: bool,
    pub discovering: bool,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Device {
    pub mac: String,
    pub name: String,
    pub paired: bool,
    pub connected: bool,
    pub trusted: bool,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BluetoothStatus {
    pub controller: Controller,
    pub devices: Vec<Device>,
}

impl BluetoothRead {
    #[cfg(feature = "server")]
    pub fn new(
        status: crate::host::bluetooth::BtStatus,
        levels: Vec<crate::host::audio::BtControl>,
    ) -> BluetoothRead {
        BluetoothRead {
            status: BluetoothStatus::from(status),
            levels: levels.into_iter().map(BtControl::from).collect(),
        }
    }
}

#[cfg(feature = "server")]
mod from_host {
    use super::*;

    impl From<crate::host::bluetooth::Controller> for Controller {
        fn from(controller: crate::host::bluetooth::Controller) -> Controller {
            Controller {
                available: controller.available,
                name: controller.name,
                powered: controller.powered,
                discoverable: controller.discoverable,
                discovering: controller.discovering,
            }
        }
    }

    impl From<crate::host::bluetooth::Device> for Device {
        fn from(device: crate::host::bluetooth::Device) -> Device {
            Device {
                mac: device.mac,
                name: device.name,
                paired: device.paired,
                connected: device.connected,
                trusted: device.trusted,
            }
        }
    }

    impl From<crate::host::bluetooth::BtStatus> for BluetoothStatus {
        fn from(status: crate::host::bluetooth::BtStatus) -> BluetoothStatus {
            BluetoothStatus {
                controller: Controller::from(status.controller),
                devices: status.devices.into_iter().map(Device::from).collect(),
            }
        }
    }
}
