//! A short synchronous critical section. Cancellation drops the slot and its byte charge.
use std::sync::{Arc, Mutex};

use lar_domain::{DomainError, file_requests::FileRequest};

#[derive(Clone, Default)]
pub(super) struct Reservations(Arc<Mutex<Vec<(i64, i64)>>>);

pub(super) struct Slot {
    reservations: Reservations,
    charge: (i64, i64),
}

impl Reservations {
    pub(super) fn reserve(&self, inbox: &FileRequest, size: i64) -> Result<Slot, DomainError> {
        let mut active = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let (count, pending) = active
            .iter()
            .filter(|(id, _)| *id == inbox.id)
            .fold((0, 0), |(count, bytes), (_, charge)| (count + 1, bytes + charge));
        if active.len() >= 8 || count >= 3 {
            return Err(DomainError::RateLimited);
        }
        inbox.check(size, pending, count)?;
        let charge = (inbox.id, size);
        active.push(charge);
        Ok(Slot {
            reservations: self.clone(),
            charge,
        })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut active = self
            .reservations
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(index) = active.iter().position(|v| *v == self.charge) {
            active.swap_remove(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lar_domain::files::FileName;
    #[test]
    fn concurrent_sends_share_capacity_and_cancelled_transfers_release_it() {
        let inbox = FileRequest {
            id: 1,
            folder: FileName::parse("Inbox").unwrap(),
            identity: String::new(),
            expires_at: 19,
            total: 100,
            per_file: 70,
            used: 10,
            received: 1,
        };
        let slots = Reservations::default();
        let a = slots.reserve(&inbox, 60).unwrap();
        assert!(slots.reserve(&inbox, 31).is_err());
        let b = slots.reserve(&inbox, 30).unwrap();
        drop(a);
        let c = slots.reserve(&inbox, 30).unwrap();
        let d = slots.reserve(&inbox, 1).unwrap();
        assert!(matches!(slots.reserve(&inbox, 1), Err(DomainError::RateLimited)));
        drop((b, c, d));
        assert!(slots.reserve(&inbox, 70).is_ok());
    }
}
