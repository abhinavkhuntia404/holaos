//! HOLA OS AHCI (SATA) Controller Driver (HOLA 3.0: Phase 3.2)
//! Real MMIO AHCI HBA initialization, port probing, IDENTIFY DEVICE, and DMA sector R/W.

#![allow(dead_code, non_upper_case_globals)]

use core::ptr::{read_volatile, write_volatile};
use spin::Mutex;
use crate::fs::block::{BlockDevice, SECTOR_SIZE};
use crate::memory::PMM;

const HBA_GHC: usize = 0x04;
const HBA_PI: usize  = 0x0C;

const PORT_BASE: usize = 0x100;
const PORT_STRIDE: usize = 0x80;

const PxCLB: usize  = 0x00;
const PxCLBU: usize = 0x04;
const PxFB: usize   = 0x08;
const PxFBU: usize  = 0x0C;
const PxIS: usize   = 0x10;
const PxCMD: usize  = 0x18;
const PxTFD: usize  = 0x20;
const PxSIG: usize  = 0x24;
const PxSSTS: usize = 0x28;
const PxCI: usize   = 0x38;

const PxCMD_ST: u32  = 1 << 0;
const PxCMD_FRE: u32 = 1 << 4;
const PxCMD_FR: u32  = 1 << 14;
const PxCMD_CR: u32  = 1 << 15;

const SATA_SIG_ATA: u32 = 0x0000_0101;
const ATA_CMD_READ_DMA_EXT: u8  = 0x25;
const ATA_CMD_WRITE_DMA_EXT: u8 = 0x35;
const ATA_CMD_IDENTIFY: u8      = 0xEC;

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct HbaCmdHeader {
    flags: u16,
    prdtl: u16,
    prdbc: u32,
    ctba: u32,
    ctbau: u32,
    rsv: [u32; 4],
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct HbaPrdtEntry {
    dba: u32,
    dbau: u32,
    rsv0: u32,
    dbc: u32,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct FisRegH2D {
    fis_type: u8,
    pmport_c: u8,
    command: u8,
    featurel: u8,
    lba0: u8,
    lba1: u8,
    lba2: u8,
    device: u8,
    lba3: u8,
    lba4: u8,
    lba5: u8,
    featureh: u8,
    countl: u8,
    counth: u8,
    icc: u8,
    control: u8,
    rsv1: [u8; 4],
}

pub struct AhciBlockDevice {
    abar: usize,
    port: usize,
    cmd_list_phys: usize,
    fis_phys: usize,
    cmd_tbl_phys: usize,
    dma_buf_phys: usize,
    sectors: u64,
    io_lock: Mutex<()>,
}

unsafe impl Send for AhciBlockDevice {}
unsafe impl Sync for AhciBlockDevice {}

impl AhciBlockDevice {
    #[inline]
    fn hba_read(&self, off: usize) -> u32 {
        unsafe { read_volatile((self.abar + off) as *const u32) }
    }

    #[inline]
    fn port_read(&self, off: usize) -> u32 {
        unsafe { read_volatile((self.abar + PORT_BASE + self.port * PORT_STRIDE + off) as *const u32) }
    }

    #[inline]
    fn port_write(&self, off: usize, val: u32) {
        unsafe { write_volatile((self.abar + PORT_BASE + self.port * PORT_STRIDE + off) as *mut u32, val) }
    }

    fn stop_cmd(&self) {
        let mut cmd = self.port_read(PxCMD);
        cmd &= !(PxCMD_ST | PxCMD_FRE);
        self.port_write(PxCMD, cmd);
        for _ in 0..100_000 {
            let c = self.port_read(PxCMD);
            if (c & (PxCMD_FR | PxCMD_CR)) == 0 {
                break;
            }
            core::hint::spin_loop();
        }
    }

    fn start_cmd(&self) {
        for _ in 0..100_000 {
            if (self.port_read(PxCMD) & PxCMD_CR) == 0 {
                break;
            }
            core::hint::spin_loop();
        }
        let mut cmd = self.port_read(PxCMD);
        cmd |= PxCMD_FRE | PxCMD_ST;
        self.port_write(PxCMD, cmd);
    }

    fn issue_ata_cmd(&self, cmd: u8, lba: u64, count: u16, write: bool) -> Result<(), &'static str> {
        for _ in 0..200_000 {
            if (self.port_read(PxTFD) & 0x88) == 0 {
                break;
            }
            core::hint::spin_loop();
        }

        self.port_write(PxIS, 0xFFFF_FFFF);

        unsafe {
            let hdr = &mut *(self.cmd_list_phys as *mut HbaCmdHeader);
            let w_flag = if write { 1u16 << 6 } else { 0 };
            hdr.flags = 5 | w_flag; // 5 dwords FIS
            hdr.prdtl = 1;
            hdr.prdbc = 0;
            hdr.ctba = self.cmd_tbl_phys as u32;
            hdr.ctbau = (self.cmd_tbl_phys >> 32) as u32;

            core::ptr::write_bytes(self.cmd_tbl_phys as *mut u8, 0, 256);

            let fis = &mut *(self.cmd_tbl_phys as *mut FisRegH2D);
            fis.fis_type = 0x27; // RegH2D
            fis.pmport_c = 0x80; // Command
            fis.command = cmd;
            fis.device = if cmd == ATA_CMD_IDENTIFY { 0 } else { 1 << 6 }; // LBA mode
            fis.lba0 = (lba & 0xFF) as u8;
            fis.lba1 = ((lba >> 8) & 0xFF) as u8;
            fis.lba2 = ((lba >> 16) & 0xFF) as u8;
            fis.lba3 = ((lba >> 24) & 0xFF) as u8;
            fis.lba4 = ((lba >> 32) & 0xFF) as u8;
            fis.lba5 = ((lba >> 40) & 0xFF) as u8;
            fis.countl = (count & 0xFF) as u8;
            fis.counth = ((count >> 8) & 0xFF) as u8;

            let prdt = &mut *((self.cmd_tbl_phys + 0x80) as *mut HbaPrdtEntry);
            prdt.dba = self.dma_buf_phys as u32;
            prdt.dbau = (self.dma_buf_phys >> 32) as u32;
            prdt.rsv0 = 0;
            prdt.dbc = ((count as u32 * SECTOR_SIZE as u32) - 1) | (1 << 31);
        }

        self.port_write(PxCI, 1);

        for _ in 0..2_000_000 {
            if (self.port_read(PxCI) & 1) == 0 {
                let tfd = self.port_read(PxTFD);
                if (tfd & 0x01) != 0 {
                    return Err("ahci: ATA task file error");
                }
                return Ok(());
            }
            if (self.port_read(PxIS) & (1 << 30)) != 0 {
                return Err("ahci: fatal task file error");
            }
            core::hint::spin_loop();
        }
        Err("ahci: command timeout")
    }

    pub fn probe_and_init(abar: usize) -> Option<(Self, usize)> {
        if abar == 0 {
            return None;
        }
        unsafe {
            let ghc = read_volatile((abar + HBA_GHC) as *const u32);
            write_volatile((abar + HBA_GHC) as *mut u32, ghc | (1 << 31));
        }

        let pi = unsafe { read_volatile((abar + HBA_PI) as *const u32) };
        let mut active_port = None;
        for p in 0..32 {
            if (pi & (1 << p)) == 0 {
                continue;
            }
            let base = abar + PORT_BASE + p * PORT_STRIDE;
            let ssts = unsafe { read_volatile((base + PxSSTS) as *const u32) };
            let det = ssts & 0x0F;
            let ipm = (ssts >> 8) & 0x0F;
            if det == 3 && ipm == 1 {
                let sig = unsafe { read_volatile((base + PxSIG) as *const u32) };
                if sig == SATA_SIG_ATA {
                    active_port = Some(p);
                    break;
                }
            }
        }

        let port = active_port?;
        let mut pmm = PMM.lock();
        let cmd_list_phys = pmm.allocate_frame()?;
        let fis_phys = pmm.allocate_frame()?;
        let cmd_tbl_phys = pmm.allocate_frame()?;
        let dma_buf_phys = pmm.allocate_frame()?;
        drop(pmm);

        unsafe {
            core::ptr::write_bytes(cmd_list_phys as *mut u8, 0, 4096);
            core::ptr::write_bytes(fis_phys as *mut u8, 0, 4096);
            core::ptr::write_bytes(cmd_tbl_phys as *mut u8, 0, 4096);
            core::ptr::write_bytes(dma_buf_phys as *mut u8, 0, 4096);
        }

        let mut dev = Self {
            abar,
            port,
            cmd_list_phys,
            fis_phys,
            cmd_tbl_phys,
            dma_buf_phys,
            sectors: 0,
            io_lock: Mutex::new(()),
        };

        dev.stop_cmd();
        dev.port_write(PxCLB, cmd_list_phys as u32);
        dev.port_write(PxCLBU, (cmd_list_phys >> 32) as u32);
        dev.port_write(PxFB, fis_phys as u32);
        dev.port_write(PxFBU, (fis_phys >> 32) as u32);
        dev.start_cmd();

        if dev.issue_ata_cmd(ATA_CMD_IDENTIFY, 0, 1, false).is_ok() {
            let id_words = unsafe { core::slice::from_raw_parts(dev.dma_buf_phys as *const u16, 256) };
            let lba48 = (id_words[100] as u64)
                | ((id_words[101] as u64) << 16)
                | ((id_words[102] as u64) << 32)
                | ((id_words[103] as u64) << 48);
            let lba28 = (id_words[60] as u64) | ((id_words[61] as u64) << 16);
            dev.sectors = if lba48 > 0 { lba48 } else { lba28 };
        }

        if dev.sectors == 0 {
            return None;
        }
        Some((dev, port))
    }
}

impl BlockDevice for AhciBlockDevice {
    fn read_sector(&self, sector: u64, buf: &mut [u8]) -> Result<(), &'static str> {
        if sector >= self.sectors {
            return Err("ahci: sector out of bounds");
        }
        if buf.len() < SECTOR_SIZE {
            return Err("ahci: buffer too small");
        }
        let _g = self.io_lock.lock();
        self.issue_ata_cmd(ATA_CMD_READ_DMA_EXT, sector, 1, false)?;
        unsafe {
            core::ptr::copy_nonoverlapping(self.dma_buf_phys as *const u8, buf.as_mut_ptr(), SECTOR_SIZE);
        }
        Ok(())
    }

    fn write_sector(&self, sector: u64, buf: &[u8]) -> Result<(), &'static str> {
        if sector >= self.sectors {
            return Err("ahci: sector out of bounds");
        }
        if buf.len() < SECTOR_SIZE {
            return Err("ahci: buffer too small");
        }
        let _g = self.io_lock.lock();
        unsafe {
            core::ptr::copy_nonoverlapping(buf.as_ptr(), self.dma_buf_phys as *mut u8, SECTOR_SIZE);
        }
        self.issue_ata_cmd(ATA_CMD_WRITE_DMA_EXT, sector, 1, true)
    }

    fn sector_count(&self) -> u64 {
        self.sectors
    }
}
