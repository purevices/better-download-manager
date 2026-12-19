use crate::engine::WifiInfo;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{Foundation::HANDLE, NetworkManagement::WiFi::*},
    core::GUID,
};

struct Client(HANDLE);
impl Drop for Client {
    fn drop(&mut self) {
        // SAFETY: the client owns a successful WlanOpenHandle result.
        unsafe {
            WlanCloseHandle(self.0, null());
        }
    }
}

struct Buffer(*mut c_void, usize);
impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: WlanQueryInterface and WlanEnumInterfaces allocate via WLAN.
        unsafe {
            WlanFreeMemory(self.0);
        }
    }
}

impl Client {
    fn query(&self, guid: &GUID, opcode: WLAN_INTF_OPCODE) -> Option<Buffer> {
        let (mut data, mut bytes) = (null_mut(), 0);
        // SAFETY: data and bytes are valid out pointers, the GUID is borrowed.
        let code = unsafe {
            WlanQueryInterface(
                self.0,
                guid,
                opcode,
                null(),
                &mut bytes,
                &mut data,
                null_mut(),
            )
        };
        (code == 0 && !data.is_null()).then(|| Buffer(data, bytes as usize))
    }
}

// Windows SDK 10.0.26100 wlanapi.h. windows-sys does not yet expose opcode
// 19 or the two associated structures. Read the variable-length tail only
// after checking the byte count returned by WlanQueryInterface.
const REALTIME_QUALITY: WLAN_INTF_OPCODE = 19;

#[repr(C)]
#[derive(Clone, Copy)]
struct Quality {
    phy: DOT11_PHY_TYPE,
    quality: u32,
    rx: u32,
    tx: u32,
    multi_link: i32,
    link_count: u32,
}

#[repr(C)]
struct Link {
    id: u8,
    center_mhz: u32,
    bandwidth: u32,
    rssi: i32,
    rates: WLAN_RATE_SET,
}

fn realtime(client: &Client, guid: &GUID) -> Option<(Quality, Option<u32>)> {
    let data = client.query(guid, REALTIME_QUALITY)?;
    if data.1 < size_of::<Quality>() {
        return None;
    }
    // SAFETY: WLAN returns an aligned Quality header followed by link_count
    // links. Both the header and the slice are checked against the allocation.
    unsafe {
        let q = data.0.cast::<Quality>().read();
        let available = (data.1 - size_of::<Quality>()) / size_of::<Link>();
        let count = (q.link_count as usize).min(available);
        let links =
            std::slice::from_raw_parts(data.0.cast::<Quality>().add(1).cast::<Link>(), count);
        Some((
            q,
            links
                .iter()
                .max_by_key(|link| link.rssi)
                .map(|link| link.center_mhz),
        ))
    }
}

fn band(frequency: Option<u32>, channel: Option<u32>) -> Option<&'static str> {
    match frequency {
        Some(2400..=2500) => Some("2.4"),
        Some(4900..=5924) => Some("5"),
        Some(5925..=7125) => Some("6"),
        _ => match channel {
            Some(1..=14) => Some("2.4"),
            Some(32..=177) => Some("5"),
            Some(181..=233) => Some("6"),
            _ => None,
        },
    }
}

#[allow(non_upper_case_globals)]
fn phy_name(phy: DOT11_PHY_TYPE, band: Option<&str>) -> Option<&'static str> {
    match phy {
        dot11_phy_type_ht => Some("Wi-Fi 4"),
        dot11_phy_type_vht => Some("Wi-Fi 5"),
        dot11_phy_type_he if band == Some("6") => Some("Wi-Fi 6E"),
        dot11_phy_type_he => Some("Wi-Fi 6"),
        dot11_phy_type_eht => Some("Wi-Fi 7"),
        _ => None,
    }
}

fn connection(client: &Client, guid: &GUID) -> Option<WifiInfo> {
    let modern = realtime(client, guid);
    // Current connection can be denied under Windows location privacy
    // settings. Real-time quality still works there, with a null SSID.
    let attrs = client
        .query(guid, wlan_intf_opcode_current_connection)
        .and_then(|data| {
            if data.1 < size_of::<WLAN_CONNECTION_ATTRIBUTES>() {
                return None;
            }
            // SAFETY: the opcode fixes the type and the buffer is large enough.
            Some(
                unsafe { data.0.cast::<WLAN_CONNECTION_ATTRIBUTES>().read() }
                    .wlanAssociationAttributes,
            )
        });
    let ssid = attrs.and_then(|a| {
        let bytes = a.dot11Ssid.ucSSID.get(..a.dot11Ssid.uSSIDLength as usize)?;
        (!bytes.is_empty()).then(|| String::from_utf8_lossy(bytes).into_owned())
    });
    let (phy, quality, rx, tx, frequency) = if let Some((q, mhz)) = modern {
        (q.phy, q.quality, q.rx, q.tx, mhz)
    } else {
        let a = attrs?;
        (
            a.dot11PhyType,
            a.wlanSignalQuality,
            a.ulRxRate,
            a.ulTxRate,
            None,
        )
    };
    let channel = if frequency.is_none() {
        client
            .query(guid, wlan_intf_opcode_channel_number)
            .and_then(|data| {
                // SAFETY: channel_number is returned as a DWORD.
                (data.1 >= size_of::<u32>()).then(|| unsafe { data.0.cast::<u32>().read() })
            })
    } else {
        None
    };
    let band = band(frequency, channel);
    let quality = quality.min(100);
    Some(WifiInfo {
        connected: true,
        ssid,
        phy: phy_name(phy, band).map(str::to_string),
        band: band.map(str::to_string),
        signal_quality: Some(quality),
        rssi_dbm: Some(quality as i32 / 2 - 100),
        rx_rate_mbps: (rx != 0).then_some(rx as f64 / 1000.0),
        tx_rate_mbps: (tx != 0).then_some(tx as f64 / 1000.0),
    })
}

pub fn wifi_info() -> Option<WifiInfo> {
    let (mut handle, mut version, mut list) = (null_mut(), 0, null_mut());
    // SAFETY: the SDK supplies an array of dwNumberOfItems interface records.
    // Its allocation and the handle stay alive throughout iteration.
    unsafe {
        if WlanOpenHandle(WLAN_API_VERSION_2_0, null(), &mut version, &mut handle) != 0 {
            return None;
        }
        let client = Client(handle);
        if WlanEnumInterfaces(handle, null(), &mut list) != 0 || list.is_null() {
            return None;
        }
        let _owner = Buffer(list.cast(), 0);
        let first = (&raw const (*list).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>();
        let interfaces = std::slice::from_raw_parts(first, (*list).dwNumberOfItems as usize);
        interfaces
            .iter()
            .filter(|i| i.isState == wlan_interface_state_connected)
            .find_map(|interface| connection(&client, &interface.InterfaceGuid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequency_disambiguates_overlapping_channels() {
        assert_eq!(band(Some(5975), Some(5)), Some("6"));
        assert_eq!(band(Some(2432), Some(5)), Some("2.4"));
        assert_eq!(band(None, Some(44)), Some("5"));
        assert_eq!(phy_name(dot11_phy_type_he, Some("6")), Some("Wi-Fi 6E"));
        assert_eq!(phy_name(dot11_phy_type_eht, None), Some("Wi-Fi 7"));
    }
}
