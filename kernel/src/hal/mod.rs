//! HOLA OS Hardware Abstraction Layer, Device Manager & ACPI/APIC Discovery (Phase 6 & HOLA 3.0)

#![allow(dead_code)]

extern crate alloc;
pub mod acpi;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use spin::Mutex;
use crate::arch::x86_64::pci::{enumerate_all_devices, PciDevice};
use crate::serial_println;
pub use acpi::{parse_acpi_tables, read_lapic_id_and_version, AcpiPlatformInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriverState {
    Unregistered,
    Discovered,
    Matched,
    Initialized,
    Active,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceClass {
    Display,
    Storage,
    Network,
    Input,
    Timer,
    Serial,
    Bridge,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct DeviceEntry {
    pub id: u32,
    pub name: String,
    pub class: DeviceClass,
    pub vendor_id: u16,
    pub device_id: u16,
    pub driver: String,
    pub state: DriverState,
    pub resource: String,
}

pub struct DeviceManager {
    pub devices: Vec<DeviceEntry>,
    pub acpi: AcpiPlatformInfo,
    pub lapic_id: u32,
    pub lapic_ver: u32,
    next_id: u32,
}

impl DeviceManager {
    pub const fn new() -> Self {
        Self {
            devices: Vec::new(),
            acpi: AcpiPlatformInfo::empty(),
            lapic_id: 0,
            lapic_ver: 0,
            next_id: 1,
        }
    }

    pub fn register(&mut self, name: &str, class: DeviceClass, vendor_id: u16, device_id: u16, driver: &str, state: DriverState, resource: &str) {
        let id = self.next_id;
        self.next_id += 1;
        self.devices.push(DeviceEntry {
            id,
            name: String::from(name),
            class,
            vendor_id,
            device_id,
            driver: String::from(driver),
            state,
            resource: String::from(resource),
        });
    }

    pub fn init(&mut self) {
        self.acpi = parse_acpi_tables();
        let (lid, lver) = read_lapic_id_and_version(self.acpi.lapic_addr);
        self.lapic_id = lid;
        self.lapic_ver = lver;

        // Register core platform devices
        self.register("uart0", DeviceClass::Serial, 0x0000, 0x1655, "16550a_uart", DriverState::Active, "IO 0x03F8 IRQ4");
        self.register("pit0", DeviceClass::Timer, 0x0000, 0x8254, "intel_8254_pit", DriverState::Active, "IO 0x0040 IRQ0 100Hz");
        self.register("kbd0", DeviceClass::Input, 0x0000, 0x8042, "ps2_keyboard", DriverState::Active, "IO 0x0060 IRQ1");
        self.register("mouse0", DeviceClass::Input, 0x0000, 0x8042, "ps2_mouse", DriverState::Active, "IO 0x0060 IRQ12");
        self.register("spk0", DeviceClass::Unknown, 0x0000, 0x0061, "pit_ch2_speaker", DriverState::Active, "IO 0x0042/0x0061");

        // Enumerate PCI bus
        let pci_devs: Vec<PciDevice> = enumerate_all_devices();
        for p in pci_devs {
            let (name, class, driver, state) = match (p.vendor_id, p.device_id, p.class_code, p.subclass) {
                (0x1AF4, 0x1001, _, _) => ("virtio-blk0", DeviceClass::Storage, "virtio_blk", DriverState::Active),
                (0x1AF4, 0x1000, _, _) => ("virtio-net0", DeviceClass::Network, "virtio_net", DriverState::Active),
                (0x1234, 0x1111, _, _) | (_, _, 0x03, _) => ("bga-vga0", DeviceClass::Display, "bochs_bga", DriverState::Active),
                (_, _, 0x01, 0x06) => ("ahci-sata0", DeviceClass::Storage, "ahci_probe", DriverState::Discovered),
                (_, _, 0x01, 0x08) => ("nvme0", DeviceClass::Storage, "nvme_probe", DriverState::Discovered),
                (_, _, 0x0C, 0x03) => ("usb-hci0", DeviceClass::Unknown, "usb_hci_probe", DriverState::Discovered),
                (0x8086, 0x1237, _, _) => ("host-bridge0", DeviceClass::Bridge, "i440fx_host", DriverState::Active),
                (0x8086, 0x7000, _, _) => ("isa-bridge0", DeviceClass::Bridge, "piix3_isa", DriverState::Active),
                _ => ("pci-dev", DeviceClass::Unknown, "unmatched", DriverState::Discovered),
            };
            self.register(
                name,
                class,
                p.vendor_id,
                p.device_id,
                driver,
                state,
                &format!("PCI {:02X}:{:02X}.{} BAR0=0x{:08X}", p.bus, p.slot, p.func, p.bar0),
            );
        }
    }
}

pub static DEVICE_MGR: Mutex<DeviceManager> = Mutex::new(DeviceManager::new());

pub fn init_hal() {
    let mut mgr = DEVICE_MGR.lock();
    mgr.init();
    let count = mgr.devices.len();
    let rsdp_found = mgr.acpi.rsdp_found;
    let rsdp_addr = mgr.acpi.rsdp_addr;
    let oem_id = mgr.acpi.oem_id;
    let cpus = mgr.acpi.cpu_apic_ids.len();
    let lapic_addr = mgr.acpi.lapic_addr;
    let lapic_ver = mgr.lapic_ver;
    if rsdp_found {
        let oem = core::str::from_utf8(&oem_id).unwrap_or("OEM");
        serial_println!(
            "[    0.000000] acpi: RSDP 0x{:08X} (OEM '{}', CPUs: {}, LAPIC 0x{:08X} v0x{:02X})",
            rsdp_addr,
            oem.trim(),
            cpus,
            lapic_addr,
            lapic_ver
        );
    } else {
        serial_println!("[    0.000000] acpi: RSDP not present; using PIC/PIT + LAPIC 0x{:08X}", lapic_addr);
    }
    serial_println!("[    0.000000] hal: DeviceManager registered {} hardware devices", count);
}
