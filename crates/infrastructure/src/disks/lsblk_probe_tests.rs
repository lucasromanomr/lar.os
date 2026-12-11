//! Tests for the current and legacy lsblk output formats.

use super::*;

/// Raspberry Pi 5: NVMe boot disk, SD card, USB stick formatted without
/// partitions, plus zram and the eMMC-style areas that must be skipped.
const PI: &str = r#"{
   "blockdevices": [
  {"name":"zram0", "type":"disk", "size":2147483648, "model":null, "serial":null, "tran":null, "rota":false, "rm":false, "fstype":null, "label":null, "uuid":null, "mountpoint":"[SWAP]", "fssize":null, "fsused":null},
  {"name":"loop0", "type":"loop", "size":4096, "model":null, "serial":null, "tran":null, "rota":false, "rm":false, "fstype":"squashfs", "label":null, "uuid":null, "mountpoint":"/snap/core/1", "fssize":4096, "fsused":4096},
  {"name":"mmcblk0", "type":"disk", "size":31914983424, "model":null, "serial":"0x1234abcd", "tran":null, "rota":false, "rm":false, "fstype":null, "label":null, "uuid":null, "mountpoint":null, "fssize":null, "fsused":null,
     "children": [
        {"name":"mmcblk0p1", "type":"part", "size":536870912, "model":null, "serial":null, "tran":null, "rota":false, "rm":false, "fstype":"vfat", "label":"bootfs", "uuid":"4EF5-6F55", "mountpoint":null, "fssize":null, "fsused":null},
        {"name":"mmcblk0p2", "type":"part", "size":31373918208, "model":null, "serial":null, "tran":null, "rota":false, "rm":false, "fstype":"ext4", "label":"rootfs", "uuid":"ce208fd3-38a8-424a-87a2-cd44114eb820", "mountpoint":null, "fssize":null, "fsused":null}
     ]
  },
  {"name":"mmcblk0boot0", "type":"disk", "size":4194304, "model":null, "serial":null, "tran":null, "rota":false, "rm":false, "fstype":null, "label":null, "uuid":null, "mountpoint":null, "fssize":null, "fsused":null},
  {"name":"nvme0n1", "type":"disk", "size":512110190592, "model":"Samsung SSD 980 PRO 500GB              ", "serial":"S5GXNF0R123456", "tran":"nvme", "rota":false, "rm":false, "fstype":null, "label":null, "uuid":null, "mountpoint":null, "fssize":null, "fsused":null,
     "children": [
        {"name":"nvme0n1p1", "type":"part", "size":536870912, "model":null, "serial":null, "tran":"nvme", "rota":false, "rm":false, "fstype":"vfat", "label":"bootfs", "uuid":"91FE-7499", "mountpoint":"/boot/firmware", "fssize":535805952, "fsused":66158592},
        {"name":"nvme0n1p2", "type":"part", "size":511573319680, "model":null, "serial":null, "tran":"nvme", "rota":false, "rm":false, "fstype":"ext4", "label":"rootfs", "uuid":"56f80fa2-e005-4cca-86e6-19da1069914d", "mountpoint":"/", "fssize":502931951616, "fsused":21474836480}
     ]
  },
  {"name":"sda", "type":"disk", "size":61530439680, "model":"Ultra Fit", "serial":"4C530001230819104402", "tran":"usb", "rota":false, "rm":true, "fstype":"exfat", "label":"PENDRIVE", "uuid":"64A8-1F2B", "mountpoint":"/DATA/Volumes/PENDRIVE", "fssize":61513662464, "fsused":1048576},
  {"name":"sdb", "type":"disk", "size":0, "model":"Card Reader", "serial":null, "tran":"usb", "rota":false, "rm":true, "fstype":null, "label":null, "uuid":null, "mountpoint":null, "fssize":null, "fsused":null}
   ]
}"#;

/// x86 box with an older lsblk: numbers and flags as strings, a SATA HDD
/// with an LVM member whose children must be skipped.
const X86: &str = r#"{
   "blockdevices": [
  {"name": "sda", "type": "disk", "size": "4000787030016", "model": "WDC WD40EFRX-68N32N0", "serial": "WD-WCC7K1234567", "tran": "sata", "rota": "1", "rm": "0", "fstype": null, "label": null, "uuid": null, "mountpoint": null, "fssize": null, "fsused": null,
     "children": [
        {"name": "sda1", "type": "part", "size": "4000785104896", "model": null, "serial": null, "tran": null, "rota": "1", "rm": "0", "fstype": "LVM2_member", "label": null, "uuid": "abc", "mountpoint": null, "fssize": null, "fsused": null,
           "children": [
              {"name": "vg0-data", "type": "lvm", "size": "4000783007744", "model": null, "serial": null, "tran": null, "rota": "1", "rm": "0", "fstype": "ext4", "label": null, "uuid": "def", "mountpoint": "/srv", "fssize": "3936818806784", "fsused": "1000000000"}
           ]
        }
     ]
  },
  {"name": "sr0", "type": "rom", "size": "1073741312", "model": "DVD-RAM", "serial": null, "tran": "sata", "rota": "1", "rm": "1", "fstype": null, "label": null, "uuid": null, "mountpoint": null, "fssize": null, "fsused": null}
   ]
}"#;

#[test]
fn parses_a_pi_with_nvme_sd_and_usb() {
    let disks = parse(PI.as_bytes(), &[]).unwrap();
    let names: Vec<_> = disks.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["mmcblk0", "nvme0n1", "sda"]);

    let card = &disks[0];
    assert_eq!(card.transport, Transport::Sd);
    assert!(!card.has_smart());
    assert_eq!(card.partitions.len(), 2);

    let nvme = &disks[1];
    assert_eq!(nvme.transport, Transport::Nvme);
    assert_eq!(nvme.model.as_deref(), Some("Samsung SSD 980 PRO 500GB"));
    assert_eq!(nvme.size_bytes, 512_110_190_592);
    let root = &nvme.partitions[1];
    assert_eq!(root.mount_point.as_deref(), Some(std::path::Path::new("/")));
    assert_eq!(root.total_bytes, Some(502_931_951_616));
    assert_eq!(root.used_bytes, Some(21_474_836_480));
    assert!(nvme.holds_any(&["/var/lib/lar".into()]));

    let stick = &disks[2];
    assert_eq!(stick.transport, Transport::Usb);
    assert!(stick.removable && stick.is_external());
    assert_eq!(
        stick.partitions.len(),
        1,
        "whole-disk filesystem becomes its own partition"
    );
    let p = &stick.partitions[0];
    assert_eq!(p.name.as_str(), "sda");
    assert_eq!(p.label.as_deref(), Some("PENDRIVE"));
    assert_eq!(p.size_bytes, 61_530_439_680);
    assert_eq!(p.used_bytes, Some(1_048_576));
}

#[test]
fn parses_old_lsblk_text_values() {
    let disks = parse(X86.as_bytes(), &[]).unwrap();
    assert_eq!(disks.len(), 1, "the DVD drive is not a disk");
    let hdd = &disks[0];
    assert_eq!(hdd.transport, Transport::Sata);
    assert!(hdd.rotational);
    assert!(!hdd.removable);
    assert_eq!(hdd.size_bytes, 4_000_787_030_016);
    assert_eq!(hdd.partitions.len(), 1);
    assert_eq!(hdd.partitions[0].fs_type.as_deref(), Some("LVM2_member"));
    assert!(hdd.partitions[0].filesystem().is_none());
    assert_eq!(hdd.partitions[0].other_mounts, vec![PathBuf::from("/srv")]);
    assert!(hdd.holds_any(&["/srv/data".into()]));
}

#[test]
fn legacy_columns_keep_missing_usage_unknown_and_recover_other_mounts() {
    let json = br#"{"blockdevices":[{"name":"sda","type":"disk","size":"10","tran":"usb","rota":"0","rm":"1",
        "children":[{"name":"sda1","type":"part","size":"9","fstype":"btrfs","mountpoint":"/media/bind",
                     "maj:min":"8:1","path":"/dev/sda1"}]}]}"#;
    let found: MountTable = serde_json::from_slice(
        br#"{"filesystems":[
        {"maj:min":"0:44","source":"/dev/sda1","target":"/"},
        {"maj:min":"8:1","source":"/dev/root","target":"/srv"},
        {"maj:min":"0:55","source":"tmpfs","target":"/run"}
    ]}"#,
    )
    .unwrap();
    let disks = parse(json, &found.filesystems).unwrap();
    let p = &disks[0].partitions[0];
    assert_eq!(
        p.mount_point.as_deref(),
        Some(std::path::Path::new("/media/bind"))
    );
    assert_eq!(p.other_mounts, [PathBuf::from("/"), PathBuf::from("/srv")]);
    assert!(disks[0].holds_any(&["/var/lib/lar".into()]));
    assert_eq!((p.total_bytes, p.used_bytes), (None, None));
}

#[test]
fn retries_only_a_column_error() {
    let mut out = Finished {
        code: Some(1),
        stdout: Vec::new(),
        stderr: "lsblk: unknown column: MOUNTPOINTS,FSSIZE,FSUSED".into(),
    };
    assert!(unknown_column(&out));
    out.code = None;
    assert!(!unknown_column(&out));
    out.code = Some(1);
    out.stderr = "lsblk: failed to access sysfs".into();
    assert!(!unknown_column(&out));
}

#[test]
fn whole_disk_luks_keeps_the_mount_above_it() {
    let json = r#"{"blockdevices":[{"name":"sda","type":"disk","size":10,"tran":"usb","rota":false,"rm":true,
        "fstype":"crypto_LUKS","mountpoint":null,
        "children":[{"name":"root_crypt","type":"crypt","size":9,"fstype":"ext4","mountpoint":"/"}]}]}"#;
    let disks = parse(json.as_bytes(), &[]).unwrap();
    assert_eq!(disks[0].partitions[0].other_mounts, vec![PathBuf::from("/")]);
}

#[test]
fn keeps_every_mount_of_a_partition() {
    let json = r#"{"blockdevices":[{"name":"sda","type":"disk","size":10,"tran":"usb","rota":false,"rm":true,
        "children":[{"name":"sda1","type":"part","size":9,"fstype":"btrfs","mountpoint":"/home",
            "mountpoints":["/home","/"],"fssize":9,"fsused":1}]}]}"#;
    let disks = parse(json.as_bytes(), &[]).unwrap();
    let p = &disks[0].partitions[0];
    assert_eq!(p.mount_point.as_deref(), Some(std::path::Path::new("/home")));
    assert_eq!(p.other_mounts, vec![PathBuf::from("/")]);
    assert!(disks[0].holds_any(&["/var/lib/lar".into()]));
}

#[test]
fn unmounted_partitions_have_no_usage() {
    let json = r#"{"blockdevices":[{"name":"sdc","type":"disk","size":10,"tran":"usb","rota":false,"rm":true,
        "children":[{"name":"sdc1","type":"part","size":9,"fstype":"ext4","mountpoint":null,"fssize":9,"fsused":1}]}]}"#;
    let disks = parse(json.as_bytes(), &[]).unwrap();
    let p = &disks[0].partitions[0];
    assert_eq!(
        (p.mount_point.as_ref(), p.total_bytes, p.used_bytes),
        (None, None, None)
    );
}

#[test]
fn garbage_is_an_error() {
    assert!(parse(b"lsblk: unknown column", &[]).is_err());
}
