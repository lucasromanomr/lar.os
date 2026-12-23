//! In-memory approval store for tests that use the real approval middleware.

use async_trait::async_trait;
use lar_api::approvals::ApprovalsState;
use lar_application::approvals::{DecideApproval, HoldAction, ListApprovals, UseApproval};
use lar_domain::DomainError;
use lar_domain::approvals::{Approval, ApprovalStatus, ApprovalStore, HeldAction, UseOutcome};
use lar_domain::auth::Clock;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

#[derive(Default)]
struct Memory(Mutex<Vec<Approval>>);

#[async_trait]
impl ApprovalStore for Memory {
    async fn hold(
        &self,
        user_id: i64,
        token_id: i64,
        action: &HeldAction,
        now: SystemTime,
    ) -> Result<(Approval, bool), DomainError> {
        let mut all = self.0.lock().unwrap();
        let same = |a: &&Approval| {
            a.token_id == token_id
                && a.action.digest() == action.digest()
                && a.status_at(now) == ApprovalStatus::Pending
        };
        if let Some(open) = all.iter().find(same) {
            return Ok((open.clone(), false));
        }
        let approval = Approval {
            id: i64::try_from(all.len()).unwrap() + 1,
            user_id,
            token_id,
            token_name: "Test token".into(),
            action: action.clone(),
            status: ApprovalStatus::Pending,
            created_at: now,
            decided_at: None,
        };
        all.push(approval.clone());
        Ok((approval, true))
    }
    async fn use_approval(
        &self,
        id: i64,
        token_id: i64,
        action: &HeldAction,
        now: SystemTime,
    ) -> Result<UseOutcome, DomainError> {
        let mut all = self.0.lock().unwrap();
        let fits =
            |a: &&mut Approval| a.id == id && a.token_id == token_id && a.action.digest() == action.digest();
        let Some(a) = all.iter_mut().find(fits) else {
            return Ok(UseOutcome::Invalid);
        };
        Ok(match a.status_at(now) {
            ApprovalStatus::Approved => {
                a.status = ApprovalStatus::Used;
                UseOutcome::Go
            }
            ApprovalStatus::Pending => UseOutcome::Pending,
            ApprovalStatus::Denied => UseOutcome::Denied,
            _ => UseOutcome::Invalid,
        })
    }
    async fn list(&self, user_id: i64, limit: usize) -> Result<Vec<Approval>, DomainError> {
        let all = self.0.lock().unwrap();
        Ok(all
            .iter()
            .rev()
            .filter(|a| a.user_id == user_id)
            .take(limit)
            .cloned()
            .collect())
    }
    async fn decide(
        &self,
        user_id: i64,
        id: i64,
        allow: bool,
        now: SystemTime,
    ) -> Result<Approval, DomainError> {
        let mut all = self.0.lock().unwrap();
        let a = all
            .iter_mut()
            .find(|a| a.id == id && a.user_id == user_id && a.status_at(now) == ApprovalStatus::Pending)
            .ok_or_else(|| DomainError::NotFound("approval".into()))?;
        a.status = if allow {
            ApprovalStatus::Approved
        } else {
            ApprovalStatus::Denied
        };
        a.decided_at = Some(now);
        Ok(a.clone())
    }
}

struct Fixed;

impl Clock for Fixed {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }
}

pub fn state() -> ApprovalsState {
    let store = Arc::new(Memory::default());
    let clock: Arc<dyn Clock> = Arc::new(Fixed);
    ApprovalsState {
        hold: HoldAction::new(store.clone(), clock.clone()),
        use_approval: UseApproval::new(store.clone(), clock.clone()),
        list: ListApprovals::new(store.clone(), clock.clone()),
        decide: DecideApproval::new(store, clock),
    }
}
