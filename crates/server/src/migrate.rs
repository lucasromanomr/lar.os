//! `lar migrate homeio [--apply --backup <dir>]`: shows what moving from Home io
//! would do and, with `--apply`, does it. Runs on the server as root, before anyone
//! can sign in. Applying needs a verified backup made by `scripts/backup-homeio.sh`.

use std::path::Path;
use std::sync::Arc;

use anyhow::bail;
use lar_application::migration::{AdoptApp, PreviewMigration, RunMigration};
use lar_domain::migration::{Action, MigrationPlan};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::apps::SqliteAppRepository;
use lar_infrastructure::auth::SqliteUserRepository;
use lar_infrastructure::migration::{DockerLegacyStacks, HomeioSource};
use tokio_util::sync::CancellationToken;

use crate::config::Config;
use crate::migration_installer::JobInstaller;
use crate::{apps_wiring, backup_check, store_wiring};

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
    let users = Arc::new(SqliteUserRepository::new(db.clone()));
    let apps = Arc::new(SqliteAppRepository::new(db.clone()));
    let plan = if apply {
        // Apps are installed through the same jobs the web interface uses.
        let shutdown = CancellationToken::new();
        let (_, catalog) = store_wiring::build(&config.data_dir, &config.store_url)?;
        let wired = apps_wiring::build(config, db, catalog, &shutdown)?;
        let installer = JobInstaller::new(wired.jobs.custom, wired.jobs.jobs);
        let adopt = AdoptApp::new(Arc::new(DockerLegacyStacks::connect()), Arc::new(installer));
        let plan = RunMigration::new(source, users, apps, adopt).execute().await;
        shutdown.cancel();
        plan?
    } else {
        PreviewMigration::new(source, users, apps).execute().await?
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
