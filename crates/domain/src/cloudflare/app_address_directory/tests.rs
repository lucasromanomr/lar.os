//! Collision and scope rules shared by every directory consumer.

use super::*;
use crate::apps::AppSource;
use std::time::SystemTime;

fn host(name: &str) -> Hostname {
    Hostname::parse(name).unwrap()
}

fn app(id: &str) -> InstalledApp {
    InstalledApp {
        id: AppId::parse(id).unwrap(),
        name: id.to_owned(),
        icon: None,
        web_port: Some(8080),
        web_path: "/".into(),
        web_scheme: WebScheme::Http,
        source: AppSource::Custom,
        version: None,
        installed_at: SystemTime::UNIX_EPOCH,
        notes: Default::default(),
    }
}

fn preference(label: &str, enabled: bool) -> AppAddressPreference {
    AppAddressPreference {
        label: Some(label.into()),
        enabled,
    }
}

fn scope(laros: &str, zone: &str) -> AppAddressScope {
    AppAddressScope::new(host(laros), host(zone)).unwrap()
}

#[test]
fn a_later_install_uses_the_hashed_name_even_when_the_custom_owner_is_off() {
    let scope = scope("home.example.com", "example.com");
    let owner = app("player");
    let notes = app("notes");
    let custom = host("notes-home.example.com");
    let hashed = scope.hashed_hostname("notes").unwrap();
    for enabled in [true, false] {
        let names = BTreeMap::from([(owner.id.clone(), preference("notes-home", enabled))]);
        let first = app_address_directory(Some(&scope), std::slice::from_ref(&owner), &[], &[], &names, 3000)
            .unwrap();
        assert_eq!(first.hosts.contains_key(&custom), enabled);
        let next = app_address_directory(
            Some(&scope),
            &[owner.clone(), notes.clone()],
            &[],
            &[],
            &names,
            3000,
        )
        .unwrap();
        assert_eq!(
            next.hosts.get(&custom).map(|x| &x.app_id),
            enabled.then_some(&owner.id)
        );
        assert_eq!(next.hosts[&hashed].app_id, notes.id);
        assert_eq!(next.entries[&notes.id].automatic_hostname, Some(hashed.clone()));
    }
}

#[test]
fn a_colliding_hashed_fallback_fails_closed_in_both_app_orders() {
    let scope = scope("home.example.com", "example.com");
    let owner = app("player");
    let notes = app("notes");
    let custom = scope.app_hostname("notes").unwrap();
    let fallback = scope.hashed_hostname("notes").unwrap();
    let label = |name: &Hostname| name.as_str().split('.').next().unwrap().to_owned();
    let fallback_id = fallback.as_str().strip_suffix("-home.example.com").unwrap();
    for custom_fallback in [true, false] {
        let other = app(if custom_fallback { "radio" } else { fallback_id });
        let mut names = BTreeMap::from([(owner.id.clone(), preference(&label(&custom), true))]);
        if custom_fallback {
            names.insert(other.id.clone(), preference(&label(&fallback), true));
        }
        let mut apps = vec![notes.clone(), owner.clone(), other.clone()];
        for _ in 0..2 {
            let result = app_address_directory(Some(&scope), &apps, &[], &[], &names, 3000).unwrap();
            assert_eq!(result.hosts[&custom].app_id, owner.id);
            assert_eq!(
                result.hosts.get(&fallback).map(|a| &a.app_id),
                custom_fallback.then_some(&other.id)
            );
            assert_eq!(result.entries[&notes.id].reason, Some(AppAddressReason::Conflict));
            assert_eq!(result.entries[&notes.id].hostname, None);
            apps.reverse();
        }
    }
}

#[test]
fn a_scope_change_ignores_a_reserved_or_oversize_label_without_deleting_it() {
    let notes = app("notes");
    let label = "t".repeat(63);
    let names = BTreeMap::from([(notes.id.clone(), preference(&label, true))]);
    let apps = std::slice::from_ref(&notes);
    let normal = scope("home.example.com", "example.com");
    let laros = scope(&format!("{label}.example.com"), "example.com");
    let part = "a".repeat(63);
    let long = format!("{part}.{part}.{part}.example.com");
    let zone = scope(&long, &long);
    for scope in [&laros, &zone] {
        let directory = app_address_directory(Some(scope), apps, &[], &[], &names, 3000).unwrap();
        let entry = &directory.entries[&notes.id];
        assert_eq!(entry.ignored_label.as_deref(), Some(label.as_str()));
        assert_eq!(entry.hostname, Some(scope.app_hostname("notes").unwrap()));
        assert!(!entry.custom);
    }
    let directory = app_address_directory(Some(&normal), apps, &[], &[], &names, 3000).unwrap();
    assert!(directory.entries[&notes.id].custom);
}

#[test]
fn duplicate_custom_claims_never_return_two_active_rows_for_one_name() {
    let scope = scope("home.example.com", "example.com");
    let notes = app("notes");
    let player = app("player");
    let prefs = BTreeMap::from([
        (notes.id.clone(), preference("tv", true)),
        (player.id.clone(), preference("TV", true)),
    ]);
    for apps in [[notes.clone(), player.clone()], [player, notes]] {
        let directory = app_address_directory(Some(&scope), &apps, &[], &[], &prefs, 3000).unwrap();
        assert!(!directory.hosts.contains_key(&host("tv.example.com")));
        for app in apps {
            assert!(!directory.entries[&app.id].custom);
        }
    }
}
