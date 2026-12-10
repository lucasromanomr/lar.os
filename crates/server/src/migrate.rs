//! `lar migrate homeio [--apply]`: shows what moving from Home io would do and,
//! with `--apply`, does it. Runs on the server as root, before anyone can sign in.

use std::sync::Arc;

use anyhow::bail;
use lar_application::migration::{PreviewMigration, RunMigration};
use lar_domain::migration::{Action, MigrationPlan};
use lar_infrastructure::auth::SqliteUserRepository;
use lar_infrastructure::migration::HomeioSource;

use crate::config::Config;

pub async fn run(args: &[String], config: &Config, users: SqliteUserRepository) -> anyhow::Result<()> {
    let (source, apply) = match args {
        [source] => (source.as_str(), false),
        [source, flag] if flag == "--apply" => (source.as_str(), true),
        _ => bail!("usage: lar migrate homeio [--apply]"),
    };
    if source != "homeio" {
        bail!("unknown source {source:?}; supported: homeio");
    }
    let source = Arc::new(HomeioSource::new(&config.homeio_env));
    let users = Arc::new(users);
    let plan = if apply {
        RunMigration::new(source, users).execute().await?
    } else {
        PreviewMigration::new(source, users).execute().await?
    };
    print!("{}", render(&plan));
    if !apply && plan.items.iter().any(|i| i.action == Action::Import) {
        println!("\nNothing was changed. Run again with --apply to bring over the items marked import.");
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
        out.push_str(&line);
        out.push('\n');
    }
    out
}
