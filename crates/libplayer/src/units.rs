use std::ops::{Deref, DerefMut};

#[derive(Clone, Debug, Copy)]
pub struct Bpm(pub f32);

impl Bpm {
    pub fn per_second(&self) -> f32 {
        self.0 / 60.0
    }

    pub fn calculate_beat_length_from_duration(&self, duration_secs: f32) -> f32 {
        (duration_secs * self.per_second()).round_ties_even()
    }
}

impl Default for Bpm {
    fn default() -> Self {
        Self(-1.0)
    }
}

impl Deref for Bpm {
    type Target = f32;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Bpm {
    fn deref_mut(&mut self) -> &mut f32 {
        &mut self.0
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Default)]
pub struct RelativeSampleTime(pub usize);

impl From<usize> for RelativeSampleTime {
    fn from(value: usize) -> Self {
        Self(value)
    }
}

impl Into<f32> for RelativeSampleTime {
    fn into(self) -> f32 {
        self.0 as f32
    }
}

impl PartialOrd for RelativeSampleTime {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        PartialOrd::partial_cmp(&self.0, &other.0)
    }
}
impl std::ops::Sub for RelativeSampleTime {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        std::ops::Sub::sub(self.0, rhs.0).into()
    }
}

impl std::ops::Div for RelativeSampleTime {
    type Output = Self;

    fn div(self, rhs: Self) -> Self::Output {
        std::ops::Div::div(self.0, rhs.0).into()
    }
}

impl std::ops::Mul for RelativeSampleTime {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self::Output {
        std::ops::Mul::mul(self.0, rhs.0).into()
    }
}
