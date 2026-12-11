//! The file format of a kept pipeline blob (`larp_gpu`'s `pipeline::blobs`):
//! [`TAG`], the blob's length (u64, little-endian) and the first 16 bytes of
//! its BLAKE3 hash, then the blob. Here so the runtime that writes and reads
//! entries and `chocolate cache validate` check them the same way.

/// The first 8 bytes of every entry.
pub const TAG: &[u8; 8] = b"VICBLOB1";
/// The header's length: tag, length, hash prefix.
pub const HEADER: usize = 8 + 8 + 16;

/// The header an entry holding `blob` starts with.
pub fn header(blob: &[u8]) -> [u8; HEADER] {
    let mut header = [0u8; HEADER];
    header[..8].copy_from_slice(TAG);
    header[8..16].copy_from_slice(&(blob.len() as u64).to_le_bytes());
    header[16..].copy_from_slice(&blake3::hash(blob).as_bytes()[..16]);
    header
}

/// The blob of a whole entry `bytes`: its tag, length and hash agree.
/// `None` for a torn, cut or altered one.
pub fn whole(bytes: &[u8]) -> Option<&[u8]> {
    let ok = bytes.len() > HEADER
        && &bytes[..8] == TAG
        && u64::from_le_bytes(bytes[8..16].try_into().ok()?) == (bytes.len() - HEADER) as u64
        && bytes[16..HEADER] == blake3::hash(&bytes[HEADER..]).as_bytes()[..16];
    ok.then(|| &bytes[HEADER..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_reads_back_whole_and_a_changed_one_does_not() {
        let blob = b"pipeline state bytes";
        let mut entry = header(blob).to_vec();
        entry.extend_from_slice(blob);
        assert_eq!(whole(&entry), Some(&blob[..]));
        // Cut short, a byte changed, the wrong tag, only a header: damaged.
        assert_eq!(whole(&entry[..entry.len() - 1]), None);
        let mut changed = entry.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert_eq!(whole(&changed), None);
        let mut tagged = entry.clone();
        tagged[0] = b'X';
        assert_eq!(whole(&tagged), None);
        assert_eq!(whole(&header(b"")), None);
        assert_eq!(whole(&[]), None);
    }
}
