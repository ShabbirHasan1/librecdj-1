#[derive(Debug, PartialEq, Eq, Clone, Copy, Default)]
pub struct RelativeSampleTime(pub usize);

impl RelativeSampleTime {
    pub fn saturating_sub<RHS: Into<Self>>(&self, rhs: RHS) -> Self {
        let rhs: Self = rhs.into();
        self.0.saturating_sub(rhs.0).into()
    }
    pub fn saturating_sub_assign<RHS: Into<Self>>(&mut self, rhs: RHS) {
        *self = self.saturating_sub(rhs);
    }
}

impl std::fmt::Display for RelativeSampleTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<usize> for RelativeSampleTime {
    fn from(value: usize) -> Self {
        Self(value)
    }
}
impl From<u32> for RelativeSampleTime {
    fn from(value: u32) -> Self {
        Self(value as usize)
    }
}

impl From<i32> for RelativeSampleTime {
    fn from(value: i32) -> Self {
        Self(value.try_into().unwrap())
    }
}
impl From<i64> for RelativeSampleTime {
    fn from(value: i64) -> Self {
        Self(value.try_into().unwrap())
    }
}

impl Into<f32> for RelativeSampleTime {
    fn into(self) -> f32 {
        self.0 as f32
    }
}

impl Into<usize> for RelativeSampleTime {
    fn into(self) -> usize {
        self.0
    }
}

impl Into<i32> for RelativeSampleTime {
    fn into(self) -> i32 {
        self.0 as i32
    }
}
impl Into<u32> for RelativeSampleTime {
    fn into(self) -> u32 {
        self.0 as u32
    }
}

impl Into<i64> for RelativeSampleTime {
    fn into(self) -> i64 {
        self.0 as i64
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
        #![allow(clippy::panic)]
        if rhs.0 > self.0 {
            panic!(
                "Tried to subtract with overflow!! rhs={} self={}",
                rhs.0, self.0
            );
        }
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

impl std::ops::Add for RelativeSampleTime {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        std::ops::Add::add(self.0, rhs.0).into()
    }
}

impl std::ops::AddAssign for RelativeSampleTime {
    fn add_assign(&mut self, rhs: Self) {
        self.0 += rhs.0
    }
}

impl std::ops::SubAssign for RelativeSampleTime {
    fn sub_assign(&mut self, rhs: Self) {
        self.0 -= rhs.0
    }
}

impl std::cmp::Ord for RelativeSampleTime {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}
