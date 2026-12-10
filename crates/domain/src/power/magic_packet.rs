use super::MacAddress;

/// Size of a Wake-on-LAN magic packet: 6 sync bytes plus 16 copies of the MAC.
pub const MAGIC_PACKET_LEN: usize = 6 + 16 * 6;

/// Builds the magic packet that wakes `mac`: six `0xFF` bytes, then the
/// address repeated sixteen times.
pub fn magic_packet(mac: &MacAddress) -> [u8; MAGIC_PACKET_LEN] {
    let mut packet = [0xFF; MAGIC_PACKET_LEN];
    let octets = mac.octets();
    for copy in packet[6..].as_chunks_mut::<6>().0 {
        copy.copy_from_slice(&octets);
    }
    packet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_sync_stream_and_sixteen_copies() {
        let mac = MacAddress::parse("12:34:56:78:9A:BC").unwrap_or_else(|e| panic!("{e}"));
        let packet = magic_packet(&mac);
        assert_eq!(packet.len(), 102);
        assert_eq!(packet[..6], [0xFF; 6]);
        let copies: Vec<&[u8]> = packet[6..].chunks(6).collect();
        assert_eq!(copies.len(), 16);
        assert!(copies.iter().all(|c| *c == [0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC]));
    }
}
