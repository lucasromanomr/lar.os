//! `lar migrate homeio [--apply --backup <dir>]`: shows what moving from Home io
//! would do and, with `--apply`, does it. Runs on the server as root, before anyone
//! can sign in. Applying needs a verified backup made by `scripts/backup-homeio.sh`.

use lar_infrastructure::files::LocalTrash;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context as _, bail};
use lar_application::migration::{AdoptApp, LarSide, PreviewMigration, RunMigration};
use lar_application::shares::CreateShare;
use lar_domain::migration::{Action, MigrationPlan};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::apps::SqliteAppRepository;
use lar_infrastructure::auth::SqliteUserRepository;
use lar_infrastructure::migration::{DockerLegacyStacks, HomeioSource};
use lar_infrastructure::shares::SqliteShareStore;
use tokio_util::sync::CancellationToken;

use crate::config::Config;
use crate::migration_installer::JobInstaller;
use crate::{apps_wiring, backup_check, shares_wiring, store_wiring};

pub async fn run(args: &[String], config: &Config, db: SqlitePool) -> anyhow::Result<()> {
    let (source, apply) = match args {
        [source] => (source.as_str(), false),
        [source, apply, flag, dir] if apply == "--apply" && flag == "--backup" => {
            backup_check::verify(Path::new(dir))?;
            (source.as_str(), true)
        }
        _ => bail!("usage: lar migrate homeio [--apply --backup <dir made by scripts/backup-homeio.sh>]"),
    };
    if source != "homeio" {
        bail!("unknown source {source:?}; supported: homeio");
    }
    let source = Arc::new(HomeioSource::new(&config.homeio_env));
    let files_root = std::fs::canonicalize(&config.files_root)
        .with_context(|| format!("resolve {}", config.files_root.display()))?;
    let lar = LarSide {
        users: Arc::new(SqliteUserRepository::new(db.clone())),
        apps: Arc::new(SqliteAppRepository::new(db.clone())),
        shares: Arc::new(SqliteShareStore::new(db.clone())),
        files_root: files_root.to_string_lossy().into_owned(),
    };
    let legacy = Arc::new(DockerLegacyStacks::connect());
    let plan = if apply {
        // Apps are installed through the same jobs the web interface uses.
        let shutdown = CancellationToken::new();
        let (_, catalog) = store_wiring::build(&config.data_dir, db.clone(), &config.store_url)?;
        let shares = shares_wiring::coordinator(config, db.clone(), &files_root)?;
        let create_share = CreateShare::new(shares, lar.users.clone());
        let trash = Arc::new(LocalTrash::open(
            &files_root,
            config.data_dir.join("trash"),
            db.clone(),
        )?);
        // The migration never shows app pages, but the apps feature wants its frame listeners.
        let frames = Arc::new(crate::frame_listeners::LanFrameListeners::new(
            config.addr.ip(),
            None,
            lar_api::gateway::LarOrigin::default(),
            shutdown.clone(),
        ));
        let wired = apps_wiring::build(config, db, catalog, trash, frames, &shutdown)?;
        let installer = JobInstaller::new(wired.jobs.custom, wired.jobs.jobs);
        let adopt = AdoptApp::new(legacy, Arc::new(installer));
        let plan = RunMigration::new(source, lar, adopt, create_share)
            .execute()
            .await;
        shutdown.cancel();
        plan?
    } else {
        PreviewMigration::new(source, lar, legacy).execute().await?
    };
    print!("{}", render(&plan));
    if !apply && plan.items.iter().any(|i| i.action == Action::Import) {
        println!(
            "\nNothing was changed. Back up Home io with scripts/backup-homeio.sh, then run again with --apply --backup <dir>."
        );
    }
    Ok(())
}

fn render(plan: &MigrationPlan) -> String {
    let mut out = format!("Migration from {:?}\n", plan.source);
    for item in &plan.items {
        let mut line = format!(
            "  {:<7} {:?}",
            format!("{:?}", item.action).to_lowercase(),
            item.kind
        );
        if !item.name.is_empty() {
            line.push_str(&format!(" {:?}", item.name));
        }
        if let Some(count) = item.count {
            line.push_str(&format!(" ({count})"));
        }
        if let Some(note) = item.note {
            line.push_str(&format!(" — {note:?}"));
        }
        if let Some(reason) = &item.reason {
            line.push_str(&format!(": {reason}"));
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}
