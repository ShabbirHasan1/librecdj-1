use std::ops::Neg;

#[derive(Clone, Copy, Debug)]
pub enum Ramping {
    Up,
    Down,
}

impl Ramping {
    pub fn apply(&self, buffer: &mut [f32]) {
        let buffer_len_minus_one_f32 = (buffer.len() - 1) as f32;

        let (mut i, a) = match self {
            Self::Up => (0.0, 1.0),
            Self::Down => (buffer_len_minus_one_f32, -1.0),
        };

        let step = 1.0 / buffer_len_minus_one_f32;
        for val in buffer.iter_mut() {
            *val *= i * step;
            i += a;
        }
    }
}

pub fn ramp(mut start: f32, end: f32, buffer: &mut [f32]) {
    let buffer_len = buffer.len();
    let buffer_len_minus_one_f32 = (buffer.len() - 1) as f32;
    trace!("buffer_len_minus_one_f32={buffer_len_minus_one_f32}");

    let step = (start - end).neg() / buffer_len_minus_one_f32;
    trace!("step={step}");
    for (pos, val) in buffer.iter_mut().enumerate() {
        let mul = start + (pos as f32) * step;
        *val *= mul;
    }
}
#[cfg(test)]
mod test {
    use pretty_assertions::assert_eq;

    use super::ramp;
    use test_log::test;

    #[test]
    fn check_ramping_up() {
        let mut buffer = vec![1.0; 8];
        ramp(0.0, 1.0, &mut buffer);
        assert_eq!(
            buffer,
            [0.0, 0.14285715, 0.2857143, 0.42857146, 0.5714286, 0.71428573, 0.8571429, 1.0,]
        );
    }

    #[test]
    fn check_ramping_down() {
        let mut buffer = vec![1.0; 8];
        ramp(1.0, 0.0, &mut buffer);
        assert_eq!(
            buffer,
            [1.0, 0.8571429, 0.71428573, 0.5714286, 0.42857146, 0.2857143, 0.14285715, 0.0]
        );
    }
}
