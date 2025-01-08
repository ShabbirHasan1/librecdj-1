use std::ops::Neg;

#[derive(Clone, Copy, Debug)]
pub enum Ramping {
    Up,
    Down,
}

impl Ramping {
    pub fn apply(&self, buffer: &mut [f32]) {
        match self {
            Self::Up => ramp(0.0, 1.0, buffer),
            Self::Down => ramp(1.0, 0.0, buffer),
        };
    }
}

pub fn ramp(start: f32, end: f32, buffer: &mut [f32]) {
    let step = (start - end).neg() / (buffer.len() as f32 - 1.0);
    buffer
        .iter_mut()
        .enumerate()
        .for_each(|(pos, value)| *value *= start + pos as f32 * step);
}

#[cfg(test)]
mod test {
    use pretty_assertions::assert_eq;

    use crate::ramping::Ramping;

    use super::ramp;
    use test_log::test;

    #[test]
    fn check_ramp() {
        let mut buffer = vec![1.0; 8];
        ramp(0.0, 1.0, &mut buffer);

        assert_eq!(
            buffer,
            [0.0, 0.14285715, 0.2857143, 0.42857146, 0.5714286, 0.71428573, 0.8571429, 1.0,]
        );

        let mut buffer = vec![1.0; 8];
        ramp(1.0, 0.0, &mut buffer);
        assert_eq!(
            buffer,
            [1.0, 0.85714287, 0.71428573, 0.57142854, 0.4285714, 0.28571427, 0.14285707, 0.0]
        );

        let mut buffer = vec![1.0; 8];
        ramp(1.0, 0.5, &mut buffer);
        assert_eq!(
            buffer,
            [1.0, 0.9285714, 0.85714287, 0.78571427, 0.71428573, 0.64285713, 0.57142854, 0.5,]
        );
    }

    #[test]
    fn check_ramping() {
        let mut buffer = vec![1.0; 8];
        Ramping::Up.apply(&mut buffer);

        assert_eq!(
            buffer,
            [0.0, 0.14285715, 0.2857143, 0.42857146, 0.5714286, 0.71428573, 0.8571429, 1.0,]
        );

        let mut buffer = vec![1.0; 8];
        Ramping::Down.apply(&mut buffer);
        assert_eq!(
            buffer,
            [1.0, 0.85714287, 0.71428573, 0.57142854, 0.4285714, 0.28571427, 0.14285707, 0.0]
        );
    }
}
