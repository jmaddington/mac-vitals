//! Finds the hottest temperature sensor on the machine.

use macmon::sources::SMC;
use std::collections::HashMap;

/// Remembers each sensor's first value, so values that never move can be ignored.
// AIDEV-NOTE: some T* keys are fixed limits, not readings (Tf06..Tf46 sit at 102-105C on M4 Max). Never drop the moved test.
#[derive(Default)]
pub struct Moving {
    first: HashMap<String, f32>,
    moved: HashMap<String, bool>,
}

impl Moving {
    pub fn hottest(&mut self, readings: impl IntoIterator<Item = (String, f32)>) -> Option<(String, f32)> {
        let mut best: Option<(String, f32)> = None;
        for (key, value) in readings {
            // Outside this range is an unused sensor or a different kind of value.
            if !(1.0..130.0).contains(&value) {
                continue;
            }
            let first = *self.first.entry(key.clone()).or_insert(value);
            let moved = self.moved.entry(key.clone()).or_insert(false);
            *moved |= (value - first).abs() > 0.05;
            if *moved && best.as_ref().is_none_or(|(_, b)| value > *b) {
                best = Some((key, value));
            }
        }
        best
    }
}

pub struct Sensors {
    smc: SMC,
    keys: Vec<String>,
    battery: Vec<String>,
    moving: Moving,
}

impl Sensors {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let mut smc = SMC::new()?;
        let mut keys = smc.read_all_keys()?;
        keys.retain(|k| k.starts_with('T'));
        keys.retain(|k| smc.read_float_val(k).is_ok());
        let battery = keys.iter().filter(|k| matches!(k.as_str(), "TB0T" | "TB1T" | "TB2T")).cloned().collect();
        Ok(Self { smc, keys, battery, moving: Moving::default() })
    }

    pub fn count(&self) -> usize {
        self.keys.len()
    }

    pub fn hottest(&mut self) -> Option<(String, f32)> {
        let smc = &mut self.smc;
        let readings: Vec<_> =
            self.keys.iter().filter_map(|k| Some((k.clone(), smc.read_float_val(k).ok()?))).collect();
        self.moving.hottest(readings)
    }

    pub fn battery(&mut self) -> Option<f32> {
        let smc = &mut self.smc;
        self.battery.iter().filter_map(|k| smc.read_float_val(k).ok()).reduce(f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pairs: &[(&str, f32)]) -> Vec<(String, f32)> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn a_fixed_limit_never_wins() {
        let mut m = Moving::default();
        assert_eq!(m.hottest(read(&[("Tf26", 104.5), ("TVXX", 79.6)])), None);
        assert_eq!(m.hottest(read(&[("Tf26", 104.5), ("TVXX", 79.9)])), Some(("TVXX".into(), 79.9)));
        // Still counted after going back to its first value.
        assert_eq!(m.hottest(read(&[("Tf26", 104.5), ("TVXX", 79.6)])), Some(("TVXX".into(), 79.6)));
    }

    #[test]
    fn ignores_values_that_cannot_be_temperatures() {
        let mut m = Moving::default();
        m.hottest(read(&[("Tx", 0.0), ("Ty", 500.0)]));
        assert_eq!(m.hottest(read(&[("Tx", -3.0), ("Ty", 900.0)])), None);
    }
}
