use num_traits::{FromPrimitive, ToPrimitive};

pub trait FocusShift
where
    Self: FromPrimitive + ToPrimitive,
{
    fn shift(&self, shift: i64) -> Self {
        let self_number = self.to_i64().unwrap();
        let shift_number = self_number + shift as i64;

        Self::from_i64(shift_number).unwrap()
    }
}
