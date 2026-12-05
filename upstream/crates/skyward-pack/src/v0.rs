//! Boot images with header version 2, which vivo's recovery partitions still
//! use: a kernel, a ramdisk, an optional second stage, a recovery DTBO and a
//! device tree, each page aligned, and a SHA-1 over all of them that older
//! bootloaders may check.

use anyhow::{ensure, Context, Result};
use sha1::{Digest, Sha1};

/// Where the fields the packer changes sit in a version 2 header.
const HEADER_SIZE: usize = 1660;
const KERNEL_SIZE: usize = 8;
const RAMDISK_SIZE: usize = 16;
const SECOND_SIZE: usize = 24;
const PAGE_SIZE: usize = 36;
const VERSION: usize = 40;
const HASH: usize = 576;
const RECOVERY_DTBO_SIZE: usize = 1632;
const RECOVERY_DTBO_OFFSET: usize = 1636;
const DTB_SIZE: usize = 1648;

pub struct BootImageV0 {
    /// The header as the stock image holds it, with the fields the packer
    /// changes rewritten before it is written again.
    header: Vec<u8>,
    pub kernel: Vec<u8>,
    pub ramdisk: Vec<u8>,
    pub second: Vec<u8>,
    pub recovery_dtbo: Vec<u8>,
    pub dtb: Vec<u8>,
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn put_u32(bytes: &mut [u8], at: usize, value: usize) -> Result<()> {
    let value = u32::try_from(value).context("a section is larger than a boot image header can say")?;
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    Ok(())
}

fn pad(len: usize, page: usize) -> usize {
    len.div_ceil(page) * page
}

impl BootImageV0 {
    /// Whether `bytes` open with a version 2 boot image header.
    pub fn owns(bytes: &[u8]) -> bool {
        bytes.len() >= HEADER_SIZE && bytes.starts_with(b"ANDROID!") && u32_at(bytes, VERSION) == 2
    }

    /// The image, as the stock recovery partition holds it; the AVB footer
    /// and the zeroes that fill the partition after it are left out.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(Self::owns(bytes), "not a version 2 boot image");
        let header = bytes[..HEADER_SIZE].to_vec();
        let page = u32_at(&header, PAGE_SIZE) as usize;
        ensure!(page.is_power_of_two() && page >= 512, "page size {page} is not a power of two");
        let (kernel_size, ramdisk_size, second_size) =
            (u32_at(&header, KERNEL_SIZE) as usize, u32_at(&header, RAMDISK_SIZE) as usize, u32_at(&header, SECOND_SIZE) as usize);
        let recovery_dtbo_size = u32_at(&header, RECOVERY_DTBO_SIZE) as usize;
        let dtb_size = u32_at(&header, DTB_SIZE) as usize;
        let mut at = pad(HEADER_SIZE, page);
        let take = |at: &mut usize, len: usize, what: &str| -> Result<Vec<u8>> {
            let end = *at + len;
            let data = bytes.get(*at..end).with_context(|| format!("the {what} runs past the end of the image"))?.to_vec();
            *at = pad(end, page);
            Ok(data)
        };
        let kernel = take(&mut at, kernel_size, "kernel")?;
        let ramdisk = take(&mut at, ramdisk_size, "ramdisk")?;
        let second = take(&mut at, second_size, "second stage")?;
        let recovery_dtbo = take(&mut at, recovery_dtbo_size, "recovery DTBO")?;
        let dtb = take(&mut at, dtb_size, "device tree")?;
        Ok(BootImageV0 { header, kernel, ramdisk, second, recovery_dtbo, dtb })
    }

    pub fn set_ramdisk(&mut self, ramdisk: Vec<u8>) {
        self.ramdisk = ramdisk;
    }

    /// The image with sizes, the DTBO's offset and the header's SHA-1 taken
    /// from the sections as they are now, each section page aligned.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let page = u32_at(&self.header, PAGE_SIZE) as usize;
        let mut header = self.header.clone();
        put_u32(&mut header, KERNEL_SIZE, self.kernel.len())?;
        put_u32(&mut header, RAMDISK_SIZE, self.ramdisk.len())?;
        put_u32(&mut header, SECOND_SIZE, self.second.len())?;
        put_u32(&mut header, RECOVERY_DTBO_SIZE, self.recovery_dtbo.len())?;
        put_u32(&mut header, DTB_SIZE, self.dtb.len())?;
        let mut at = pad(HEADER_SIZE, page);
        at = pad(at + self.kernel.len(), page);
        at = pad(at + self.ramdisk.len(), page);
        at = pad(at + self.second.len(), page);
        let recovery_dtbo_offset = at;
        header[RECOVERY_DTBO_OFFSET..RECOVERY_DTBO_OFFSET + 8].copy_from_slice(&(recovery_dtbo_offset as u64).to_le_bytes());
        let mut hasher = Sha1::new();
        for section in [&self.kernel, &self.ramdisk, &self.second, &self.recovery_dtbo, &self.dtb] {
            hasher.update(section);
            hasher.update(u32::try_from(section.len()).context("a section is larger than a boot image header can say")?.to_le_bytes());
        }
        header[HASH..HASH + 32].fill(0);
        header[HASH..HASH + 20].copy_from_slice(&hasher.finalize());

        let mut out = Vec::new();
        out.extend_from_slice(&header);
        out.resize(pad(out.len(), page), 0);
        for section in [&self.kernel, &self.ramdisk, &self.second, &self.recovery_dtbo, &self.dtb] {
            out.extend_from_slice(section);
            out.resize(pad(out.len(), page), 0);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(ramdisk: &[u8]) -> Vec<u8> {
        let page = 4096usize;
        let mut header = vec![0u8; HEADER_SIZE];
        header[..8].copy_from_slice(b"ANDROID!");
        put_u32(&mut header, KERNEL_SIZE, 4).unwrap();
        put_u32(&mut header, RAMDISK_SIZE, ramdisk.len()).unwrap();
        put_u32(&mut header, PAGE_SIZE, page).unwrap();
        put_u32(&mut header, VERSION, 2).unwrap();
        put_u32(&mut header, DTB_SIZE, 3).unwrap();
        let mut out = header;
        out.resize(pad(out.len(), page), 0);
        out.extend_from_slice(b"ker!");
        out.resize(pad(out.len(), page), 0);
        out.extend_from_slice(ramdisk);
        out.resize(pad(out.len(), page), 0);
        out.extend_from_slice(b"dtb");
        out.resize(pad(out.len(), page), 0);
        out
    }

    #[test]
    fn reads_and_writes_with_its_sizes_and_hash() {
        let stock = image(b"old ramdisk");
        let mut parsed = BootImageV0::parse(&stock).unwrap();
        assert_eq!((parsed.kernel.as_slice(), parsed.ramdisk.as_slice(), parsed.dtb.as_slice()), (&b"ker!"[..], &b"old ramdisk"[..], &b"dtb"[..]));
        parsed.set_ramdisk(b"new ramdisk!".to_vec());
        let bytes = parsed.to_bytes().unwrap();
        let again = BootImageV0::parse(&bytes).unwrap();
        assert_eq!(again.ramdisk, b"new ramdisk!");
        let mut hasher = Sha1::new();
        for section in [&b"ker!"[..], &b"new ramdisk!"[..], &b""[..], &b""[..], &b"dtb"[..]] {
            hasher.update(section);
            hasher.update((section.len() as u32).to_le_bytes());
        }
        assert_eq!(&again.header[HASH..HASH + 20], &hasher.finalize()[..]);
    }
}
