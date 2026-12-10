use base64::Engine;
use base64::engine::general_purpose::STANDARD;

/// A configuration profile (`.mobileconfig`) that installs the local authority on
/// iPhone and iPad. UUIDs come from the certificate fingerprint, so downloading
/// twice gives the same profile and iOS replaces instead of duplicating it.
pub fn apple_profile(ca_der: &[u8], fingerprint: &[u8; 32], server_name: &str) -> String {
    let name = xml_escape(server_name);
    let outer = uuid(fingerprint, 0);
    let inner = uuid(fingerprint, 16);
    let data = STANDARD.encode(ca_der);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>PayloadContent</key>
  <array>
    <dict>
      <key>PayloadCertificateFileName</key><string>lar-local-ca.cer</string>
      <key>PayloadContent</key><data>{data}</data>
      <key>PayloadDisplayName</key><string>LarOS {name} (local)</string>
      <key>PayloadIdentifier</key><string>app.lar.local-ca.{inner}</string>
      <key>PayloadType</key><string>com.apple.security.root</string>
      <key>PayloadUUID</key><string>{inner}</string>
      <key>PayloadVersion</key><integer>1</integer>
    </dict>
  </array>
  <key>PayloadDisplayName</key><string>LarOS {name}: HTTPS at home</string>
  <key>PayloadIdentifier</key><string>app.lar.profile.{outer}</string>
  <key>PayloadRemovalDisallowed</key><false/>
  <key>PayloadType</key><string>Configuration</string>
  <key>PayloadUUID</key><string>{outer}</string>
  <key>PayloadVersion</key><integer>1</integer>
</dict>
</plist>
"#
    )
}

/// 16 bytes of the fingerprint from `offset`, shaped as a version-4-style UUID.
fn uuid(fp: &[u8; 32], offset: usize) -> String {
    let mut b = [0u8; 16];
    b.copy_from_slice(&fp[offset..offset + 16]);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02X}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embeds_the_certificate_and_stable_uuids() {
        let fp = [0xAB; 32];
        let a = apple_profile(&[1, 2, 3], &fp, "lar<1>");
        assert!(a.contains("<data>AQID</data>"));
        assert!(a.contains("com.apple.security.root"));
        assert!(a.contains("LarOS lar&lt;1&gt; (local)"));
        assert!(a.contains("ABABABAB-ABAB-4BAB-ABAB-ABABABABABAB"));
        assert_eq!(a, apple_profile(&[1, 2, 3], &fp, "lar<1>"));
    }
}
