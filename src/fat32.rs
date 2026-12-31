//! Zikriyon Kernel — K6: minimal FAT32 reader (root dir list + file read).
use crate::ata;
use crate::serial_write;

pub struct Fat {
    pub bytes_per_sec: u32,
    pub sec_per_cluster: u32,
    pub data_start: u32,
    pub root_cluster: u32,
    pub fat_start: u32,
}

fn rd16(b: *const u8, o: usize) -> u16 {
    unsafe { (*(b.add(o)) as u16) | ((*(b.add(o + 1)) as u16) << 8) }
}
fn rd32(b: *const u8, o: usize) -> u32 {
    unsafe {
        (*(b.add(o)) as u32)
            | ((*(b.add(o + 1)) as u32) << 8)
            | ((*(b.add(o + 2)) as u32) << 16)
            | ((*(b.add(o + 3)) as u32) << 24)
    }
}

pub static mut FAT_INFO: Option<Fat> = None;
pub static mut FAT_SEC: [u8; 512] = [0; 512];

pub unsafe fn mount(sec: *mut u8) -> Option<Fat> {
    if !ata::read_sector48(0, sec) {
        return None;
    }
    let bps = rd16(sec, 0x0B) as u32;
    let spc = *(sec.add(0x0D)) as u32;
    let reserved = rd16(sec, 0x0E) as u32;
    let nfats = *(sec.add(0x10)) as u32;
    let fatsz = rd32(sec, 0x24);
    let root = rd32(sec, 0x2C);
    if bps != 512 || spc == 0 || root == 0 {
        return None;
    }
    Some(Fat {
        bytes_per_sec: bps,
        sec_per_cluster: spc,
        data_start: reserved + nfats * fatsz,
        root_cluster: root,
        fat_start: reserved,
    })
}

pub unsafe fn cluster_sector(f: &Fat, cluster: u32) -> u32 {
    f.data_start + (cluster - 2) * f.sec_per_cluster
}

/// List root directory: prints 8.3 names (first 16 entries).
pub unsafe fn list_root(f: &Fat, sec: *mut u8) -> u32 {
    let mut count = 0u32;
    if !ata::read_sector48(cluster_sector(f, f.root_cluster) as u64, sec) {
        return 0;
    }
    let mut i = 0usize;
    while i < 16 {
        let e = sec.add(i * 32);
        let first = *e;
        if first == 0 {
            break;
        }
        if first == 0xE5 {
            i += 1;
            continue;
        }
        let attr = *e.add(11);
        if attr & 0x0F == 0x0F {
            i += 1;
            continue;
        }
        let mut nb = [0u8; 13];
        let mut k = 0usize;
        while k < 8 {
            let c = *e.add(k);
            if c != b' ' && c != 0 {
                nb[k] = c;
                k += 1;
            } else {
                break;
            }
        }
        if attr & 0x10 == 0 && *e.add(8) != b' ' {
            nb[k] = b'.';
            k += 1;
            let mut j = 0usize;
            while j < 3 {
                let c = *e.add(8 + j);
                if c == b' ' || c == 0 {
                    break;
                }
                nb[k] = c;
                k += 1;
                j += 1;
            }
        }
        serial_write("  ");
        let mut q = 0usize;
        while q < k {
            if nb[q] < 0x20 || nb[q] > 0x7E {
                nb[q] = b'?';
            }
            q += 1;
        }
        serial_write(core::str::from_utf8_unchecked(&nb[..k]));
        serial_write(" (cluster ");
        let cl = (rd16(e, 20) as u32) << 16 | rd16(e, 26) as u32;
        crate::serial_hex(cl as u64);
        serial_write(", ");
        crate::serial_hex(rd32(e, 28) as u64);
        serial_write(" bytes)\r\n");
        count += 1;
        i += 1;
    }
    count
}

/// Read a file (8.3 name) from the root dir into dest; returns size (0 if not found).
pub unsafe fn read_file(f: &Fat, sec: *mut u8, name: &str, dest: *mut u8) -> u32 {
    if !ata::read_sector48(cluster_sector(f, f.root_cluster) as u64, sec) {
        return 0;
    }
    let mut i = 0usize;
    while i < 16 {
        let e = sec.add(i * 32);
        if *e == 0 { break; }
        if *e == 0xE5 { i += 1; continue; }
        // build 8.3 name
        let mut nb = [0u8; 13];
        let mut k = 0usize;
        let mut j = 0usize;
        while j < 8 { let c = *e.add(j); if c != b' ' && c != 0 { nb[k] = c; k += 1; } j += 1; }
        nb[k] = b'.'; k += 1;
        let mut j = 0usize;
        while j < 3 { let c = *e.add(8 + j); if c == b' ' || c == 0 { break; } nb[k] = c; k += 1; j += 1; }
        let nm = core::str::from_utf8_unchecked(&nb[..k]);
        if nm == name {
            let cl = (rd16(e, 20) as u32) << 16 | rd16(e, 26) as u32;
            let size = rd32(e, 28);
            if !ata::read_sector48(cluster_sector(f, cl) as u64, sec) { return 0; }
            let mut n = 0usize;
            while n < size as usize && n < 4096 {
                *dest.add(n) = *sec.add(n);
                n += 1;
            }
            return size;
        }
        i += 1;
    }
    0
}

/// FAT me cluster ka next entry (chain follow karne ke liye).
pub unsafe fn fat_next(f: &Fat, cluster: u32, sec: *mut u8) -> u32 {
    let fat_sec = f.fat_start + (cluster * 4) / 512;
    let off = ((cluster * 4) % 512) as usize;
    if !ata::read_sector48(fat_sec as u64, sec) {
        return 0;
    }
    let v = rd32(sec, off) & 0x0FFF_FFFF;
    if v >= 0x0FFF_FFF8 { 0 } else { v }
}

/// Multi-cluster file read (cluster chain follow) into dest; returns size.
pub unsafe fn read_file_chain(f: &Fat, sec: *mut u8, name: &str, dest: *mut u8, max: usize) -> u32 {
    if !ata::read_sector48(cluster_sector(f, f.root_cluster) as u64, sec) {
        return 0;
    }
    let mut i = 0usize;
    while i < 16 {
        let e = sec.add(i * 32);
        if *e == 0 { break; }
        if *e == 0xE5 { i += 1; continue; }
        let mut nb = [0u8; 13];
        let mut k = 0usize;
        let mut j = 0usize;
        while j < 8 { let c = *e.add(j); if c != b' ' && c != 0 { nb[k] = c; k += 1; } j += 1; }
        nb[k] = b'.'; k += 1;
        let mut j = 0usize;
        while j < 3 { let c = *e.add(8 + j); if c == b' ' || c == 0 { break; } nb[k] = c; k += 1; j += 1; }
        if core::str::from_utf8_unchecked(&nb[..k]) == name {
            let mut cl = (rd16(e, 20) as u32) << 16 | rd16(e, 26) as u32;
            let size = rd32(e, 28) as usize;
            let mut written = 0usize;
            while cl >= 2 && written < size && written < max {
                if !ata::read_sector48(cluster_sector(f, cl) as u64, sec) { break; }
                let mut n = 0usize;
                while n < 512 && written < size && written < max {
                    *dest.add(written) = *sec.add(n);
                    written += 1;
                    n += 1;
                }
                cl = fat_next(f, cl, sec);
            }
            return written as u32;
        }
        i += 1;
    }
    0
}
