use super::Metric;

/// The readings `Above` triggers compare against, taken once a minute.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Readings {
    pub cpu: f32,
    pub memory: f32,
    /// `None` without a sensor: a temperature trigger then never fires.
    pub temperature: Option<f32>,
    pub disk: f32,
}

impl Readings {
    /// The value of `metric`, if there is one.
    pub fn of(&self, metric: Metric) -> Option<f32> {
        match metric {
            Metric::Cpu => Some(self.cpu),
            Metric::Memory => Some(self.memory),
            Metric::Temperature => self.temperature,
            Metric::Disk => Some(self.disk),
        }
    }
}
