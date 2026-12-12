//! Startup constraints among independently managed installations.

use std::collections::{BTreeMap, BTreeSet};

use super::AppId;
use crate::DomainError;

const MAX_LINKS: usize = 16;
const MAX_APPS: usize = 32;

/// A saved relation. Optional integrations never grant permission to start an app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppDependency {
    pub id: AppId,
    pub required: bool,
    pub approved: bool,
}

/// A snapshot of the server's relations, keyed by the dependent app.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DependencyGraph(pub BTreeMap<AppId, Vec<AppDependency>>);

fn limit() -> DomainError {
    DomainError::invalid("app_dependency_limit", "too many app dependencies")
}

impl DependencyGraph {
    /// Validate a proposed edit before attempting to persist any links.
    pub fn check_links(owner: &AppId, links: &[AppDependency]) -> Result<(), DomainError> {
        if links.len() > MAX_LINKS {
            return Err(limit());
        }
        let mut seen = BTreeSet::new();
        for link in links {
            if &link.id == owner {
                return Err(cycle());
            }
            if !seen.insert(&link.id) || (link.approved && !link.required) {
                return Err(DomainError::invalid(
                    "app_dependency_invalid",
                    "invalid dependency",
                ));
            }
        }
        Ok(())
    }

    /// Check every root as an edit can make another app's chain too long.
    pub fn validate(&self) -> Result<(), DomainError> {
        for (owner, links) in &self.0 {
            Self::check_links(owner, links)?;
            self.order(owner, false)?;
        }
        Ok(())
    }

    /// Mandatory prerequisites in startup order. Refuse the entire operation
    /// before touching Docker when any required relation lacks consent.
    pub fn startup(&self, owner: &AppId) -> Result<Vec<AppId>, DomainError> {
        self.order(owner, true)
    }

    fn order(&self, owner: &AppId, starting: bool) -> Result<Vec<AppId>, DomainError> {
        let mut ordered = Vec::new();
        self.walk(owner, starting, &mut BTreeSet::new(), &mut ordered)?;
        ordered.pop();
        Ok(ordered)
    }

    fn walk(
        &self,
        app: &AppId,
        starting: bool,
        visiting: &mut BTreeSet<AppId>,
        ordered: &mut Vec<AppId>,
    ) -> Result<(), DomainError> {
        if ordered.contains(app) {
            return Ok(());
        }
        if !visiting.insert(app.clone()) {
            return Err(cycle());
        }
        if visiting.len() + ordered.len() > MAX_APPS {
            return Err(limit());
        }
        for link in self.0.get(app).into_iter().flatten() {
            if starting {
                if !link.required {
                    continue;
                }
                if !link.approved {
                    return Err(
                        DomainError::conflict("app_dependency_approval", "review this requirement")
                            .with("app", &link.id)
                            .with("owner", app),
                    );
                }
            }
            self.walk(&link.id, starting, visiting, ordered)?;
        }
        visiting.remove(app);
        ordered.push(app.clone());
        Ok(())
    }
}

fn cycle() -> DomainError {
    DomainError::invalid("app_dependency_cycle", "a dependency would create a cycle")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: &str) -> AppId {
        AppId::parse(raw).unwrap()
    }

    fn link(raw: &str, required: bool) -> AppDependency {
        AppDependency {
            id: id(raw),
            required,
            approved: required,
        }
    }

    #[test]
    fn skips_optional_links_and_starts_shared_dependencies_once() {
        let graph = DependencyGraph(BTreeMap::from([
            (
                id("web"),
                vec![link("api", true), link("metrics", false), link("worker", true)],
            ),
            (id("api"), vec![link("db", true)]),
            (id("worker"), vec![link("db", true)]),
        ]));
        graph.validate().unwrap();
        assert_eq!(
            graph.startup(&id("web")).unwrap(),
            [id("db"), id("api"), id("worker")]
        );
    }

    #[test]
    fn rejects_optional_cycles_duplicates_and_unapproved_starts() {
        let mut graph = DependencyGraph(BTreeMap::from([
            (id("web"), vec![link("db", true)]),
            (id("db"), vec![link("web", false)]),
        ]));
        assert!(graph.validate().is_err());
        graph.0.remove(&id("db"));
        graph.0.get_mut(&id("web")).unwrap()[0].approved = false;
        assert!(graph.startup(&id("web")).is_err());
        assert!(DependencyGraph::check_links(&id("web"), &[link("web", false)]).is_err());
        assert!(DependencyGraph::check_links(&id("web"), &[link("db", false), link("db", true)]).is_err());
    }

    #[test]
    fn bounds_the_depth_even_for_a_long_chain() {
        let graph = DependencyGraph(
            (0..MAX_APPS)
                .map(|i| (id(&i.to_string()), vec![link(&(i + 1).to_string(), true)]))
                .collect(),
        );
        assert!(graph.validate().is_err());
        assert!(graph.startup(&id("0")).is_err());
    }
}
