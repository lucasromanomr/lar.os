#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::disks::{Disk, DiskName, Partition, Transport};
use lar_domain::remote_mounts::{RemoteMount, RemoteMountId, RemoteMountInput, RemoteMountSpec};
use lar_domain::volumes::SpaceUsage;

use super::*;

struct Disks;
#[async_trait]
impl BlockDeviceProbe for Disks {
    async fn disks(&self) -> Result<Vec<Disk>, DomainError> {
        let part = |name: &str, at: Option<&str>| Partition {
            name: DiskName::parse(name).unwrap(),
            fs_type: Some("exfat".into()),
            label: None,
            uuid: None,
            size_bytes: 100,
            mount_point: at.map(PathBuf::from),
            other_mounts: Vec::new(),
            total_bytes: at.map(|_| 100),
            used_bytes: at.map(|_| 40),
        };
        Ok(vec![Disk {
            name: DiskName::parse("sda").unwrap(),
            model: None,
            serial: None,
            size_bytes: 300,
            transport: Transport::Usb,
            rotational: false,
            removable: true,
            partitions: vec![
                part("sda1", Some("/DATA/Volumes/Card")),
                part("sda2", Some("/boot")),
                part("sda3", None),
            ],
        }])
    }
}

struct Remotes;
#[async_trait]
impl RemoteMountRepository for Remotes {
    async fn list(&self) -> Result<Vec<RemoteMount>, DomainError> {
        let mount = |id, name: &str, kind, at: Option<&str>| RemoteMount {
            id,
            spec: RemoteMountSpec::parse(RemoteMountInput {
                name: name.into(),
                kind,
                host: "nas".into(),
                share: if kind == ShareKind::Nfs {
                    "/srv".into()
                } else {
                    "media".into()
                },
                username: None,
                password: None,
                version: None,
                read_only: false,
                auto_mount: false,
            })
            .unwrap(),
            mount_point: at.map(PathBuf::from),
        };
        Ok(vec![
            mount(1, "nas", ShareKind::Smb, Some("/DATA/Volumes/nas")),
            mount(2, "Backup", ShareKind::Nfs, Some("/DATA/Volumes/Backup")), // stale after reboot
        ])
    }
    async fn get(&self, _: RemoteMountId) -> Result<RemoteMount, DomainError> {
        unreachable!()
    }
    async fn insert(&self, _: &RemoteMountSpec) -> Result<RemoteMount, DomainError> {
        unreachable!()
    }
    async fn update(&self, _: RemoteMountId, _: &RemoteMountSpec) -> Result<RemoteMount, DomainError> {
        unreachable!()
    }
    async fn set_mount_point(&self, _: RemoteMountId, _: Option<&Path>) -> Result<(), DomainError> {
        unreachable!()
    }
    async fn delete(&self, _: RemoteMountId) -> Result<(), DomainError> {
        unreachable!()
    }
}

struct Table;
#[async_trait]
impl MountTable for Table {
    async fn mounted(&self, kind: ShareKind) -> Result<Vec<PathBuf>, DomainError> {
        Ok(match kind {
            ShareKind::Smb => vec!["/DATA/Volumes/nas".into()],
            ShareKind::Nfs => vec![],
        })
    }
}

struct Space;
#[async_trait]
impl SpaceProbe for Space {
    async fn usage(&self, _: &Path) -> Result<Option<SpaceUsage>, DomainError> {
        Ok(Some(SpaceUsage {
            total_bytes: 1000,
            used_bytes: 10,
        }))
    }
}

#[tokio::test]
async fn joins_usb_and_network_volumes() {
    let list = ListVolumes::new(
        Arc::new(Disks),
        Arc::new(Remotes),
        Arc::new(Table),
        Arc::new(Space),
        "/DATA".into(),
        "/DATA/Volumes".into(),
    );
    let got: Vec<_> = list
        .execute()
        .await
        .unwrap()
        .into_iter()
        .map(|v| {
            (
                v.name,
                v.path.to_string(),
                v.kind,
                v.mounted,
                v.total_bytes,
                v.used_bytes,
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                "Backup".into(),
                "Volumes/Backup".into(),
                VolumeKind::Nfs,
                false,
                None,
                None
            ),
            (
                "Card".into(),
                "Volumes/Card".into(),
                VolumeKind::Usb,
                true,
                Some(100),
                Some(40)
            ),
            (
                "nas".into(),
                "Volumes/nas".into(),
                VolumeKind::Smb,
                true,
                Some(1000),
                Some(10)
            ),
        ]
    );
}

mod cloud {
    use lar_domain::cloud_drives::{
        CloudDrive, CloudDriveId, CloudDriveSpec, CloudMounter, CloudProvider, OAuthClient, ProcessState,
    };

    use super::*;

    struct Drives;
    #[async_trait]
    impl CloudDriveRepository for Drives {
        async fn list(&self) -> Result<Vec<CloudDrive>, DomainError> {
            let drive = |id, name: &str, at: &str| CloudDrive {
                id,
                spec: CloudDriveSpec::parse(
                    name,
                    CloudProvider::GoogleDrive,
                    Some(OAuthClient::parse("id", "secret").unwrap()),
                    false,
                    true,
                )
                .unwrap(),
                mount_point: Some(at.into()),
            };
            Ok(vec![
                drive(1, "Drive", "/DATA/Volumes/Drive"),
                // In the table, but its process died: not mounted.
                drive(2, "Dead", "/DATA/Volumes/Dead"),
            ])
        }
        async fn get(&self, _: CloudDriveId) -> Result<CloudDrive, DomainError> {
            unreachable!()
        }
        async fn insert(&self, _: &CloudDriveSpec) -> Result<CloudDrive, DomainError> {
            unreachable!()
        }
        async fn update(&self, _: CloudDriveId, _: &CloudDriveSpec) -> Result<CloudDrive, DomainError> {
            unreachable!()
        }
        async fn set_mount_point(&self, _: CloudDriveId, _: Option<&Path>) -> Result<(), DomainError> {
            unreachable!()
        }
        async fn delete(&self, _: CloudDriveId) -> Result<(), DomainError> {
            unreachable!()
        }
    }

    struct Rclone;
    #[async_trait]
    impl CloudMounter for Rclone {
        async fn missing_helpers(&self) -> Vec<&'static str> {
            vec![]
        }
        async fn live_mounts(&self) -> Result<Vec<PathBuf>, DomainError> {
            Ok(vec!["/DATA/Volumes/Drive".into(), "/DATA/Volumes/Dead".into()])
        }
        fn process_state(&self, id: CloudDriveId) -> ProcessState {
            if id == 1 {
                ProcessState::Running
            } else {
                ProcessState::Stopped
            }
        }
        async fn mount(&self, _: &CloudDrive, _: Option<&Path>) -> Result<PathBuf, DomainError> {
            unreachable!()
        }
        async fn unmount(&self, _: CloudDriveId, _: &Path, _: bool) -> Result<(), DomainError> {
            unreachable!()
        }
    }

    #[tokio::test]
    async fn adds_cloud_drives_when_wired() {
        let list = ListVolumes::new(
            Arc::new(Disks),
            Arc::new(Remotes),
            Arc::new(Table),
            Arc::new(Space),
            "/DATA".into(),
            "/DATA/Volumes".into(),
        )
        .with_cloud_drives(Arc::new(Drives), Arc::new(Rclone));
        let cloud: Vec<_> = list
            .execute()
            .await
            .unwrap()
            .into_iter()
            .filter(|v| v.kind == VolumeKind::Cloud)
            .map(|v| (v.name, v.mounted, v.total_bytes))
            .collect();
        assert_eq!(
            cloud,
            [("Dead".into(), false, None), ("Drive".into(), true, Some(1000))]
        );
    }
}
