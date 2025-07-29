use rtrb::{Consumer, PopError, Producer, RingBuffer};
use thiserror::Error;

pub type ShadowFrame<T> = (usize, Vec<T>);

pub trait ShadowFrameTrait<T> {
    fn position_start(&self) -> usize;
    fn position_end(&self) -> usize {
        self.position_start() + self.len()
    }
    fn items(&self) -> &[T];
    fn len(&self) -> usize {
        self.items().len()
    }
    fn get(&self, pos: usize) -> Option<&T> {
        self.items().get(pos)
    }
}

impl<T> ShadowFrameTrait<T> for ShadowFrame<T> {
    fn position_start(&self) -> usize {
        self.0
    }

    fn items(&self) -> &[T] {
        self.1.as_slice()
    }
}

pub struct ShadowBuffer<const FRAME_SIZE: usize, T> {
    data: Vec<ShadowFrame<T>>,
    len: usize,
}

impl<const FRAME_SIZE: usize, T> ShadowBuffer<FRAME_SIZE, T> {
    pub fn new() -> Self {
        Self {
            data: vec![],
            len: 0,
        }
    }
    pub fn last_frame(&self) -> Option<&ShadowFrame<T>> {
        self.data.last()
    }
    pub fn push(&mut self, shadow_frame: ShadowFrame<T>) -> Result<(), ShadowBufferError<T>> {
        assert!(shadow_frame.len() <= FRAME_SIZE);
        if let Some(last_frame) = self.last_frame() {
            if last_frame.position_end() > shadow_frame.position_start() {
                return Err(ShadowBufferError::ReceivedFrameOlderThenLastKnownFrame(
                    format!(
                        "last_frame.position_end() = {}, shadow_frame.position_start() = {}",
                        last_frame.position_end(),
                        shadow_frame.position_start()
                    ),
                ));
            } else if last_frame.position_end() < shadow_frame.position_start() {
                return Err(ShadowBufferError::ReceivedFrameNotSubsequent(format!(
                    "last_frame.position_end() = {}, shadow_frame.position_start() = {}",
                    last_frame.position_end(),
                    shadow_frame.position_start()
                )));
            }
        }
        self.len = shadow_frame.position_end();
        self.data.push(shadow_frame);

        Ok(())
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn get(&self, pos: usize) -> Option<&T> {
        if pos >= self.len() {
            return None;
        }

        let index_0 = pos / FRAME_SIZE;
        let index_1 = pos.div_euclid(FRAME_SIZE);
        Some(&self.data[index_0].items()[index_1])
    }

    pub fn iter<'a>(&'a self) -> ShadowBufferIterator<'a, FRAME_SIZE, T> {
        ShadowBufferIterator {
            buffer: self,
            next_index: (0, 0),
        }
    }
}

pub struct ShadowBufferIterator<'a, const FRAME_SIZE: usize, T> {
    buffer: &'a ShadowBuffer<FRAME_SIZE, T>,
    next_index: (usize, usize),
}

impl<'a, const FRAME_SIZE: usize, T> Iterator for ShadowBufferIterator<'a, FRAME_SIZE, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next_index.0 >= self.buffer.data.len() {
            return None;
        }
        if self.next_index.1 >= self.buffer.data[self.next_index.0].items().len() {
            return None;
        }
        let next_item = &self.buffer.data[self.next_index.0].1[self.next_index.1];

        if self.next_index.1 + 1 >= 1024 {
            self.next_index = (self.next_index.0, 0);
        } else {
            self.next_index.1 += 1;
        }
        Some(next_item)
    }
}
pub struct ShadowBufferProducer<const FRAME_SIZE: usize, T> {
    producer: Producer<ShadowFrame<T>>,
    position_end: usize,
}

impl<const FRAME_SIZE: usize, T> ShadowBufferProducer<FRAME_SIZE, T> {
    pub fn new(producer: Producer<ShadowFrame<T>>) -> Self {
        Self {
            producer,
            position_end: 0,
        }
    }
    pub fn push(&mut self, shadow_frame: ShadowFrame<T>) -> Result<usize, ShadowBufferError<T>> {
        if self.position_end > shadow_frame.position_start() {
            return Err(ShadowBufferError::ReceivedFrameOlderThenLastKnownFrame(
                format!(
                    "self.position_end = {}, shadow_frame.position_start() = {}",
                    self.position_end,
                    shadow_frame.position_start()
                ),
            ));
        } else if self.position_end < shadow_frame.position_start() {
            return Err(ShadowBufferError::ReceivedFrameNotSubsequent(format!(
                "self.position_end = {}, shadow_frame.position_start() = {}",
                self.position_end,
                shadow_frame.position_start()
            )));
        }
        self.position_end = shadow_frame.position_end();
        self.producer.push(shadow_frame)?;
        Ok(self.position_end)
    }
}

pub struct ShadowBufferConsumer<const FRAME_SIZE: usize, T> {
    buffer: ShadowBuffer<FRAME_SIZE, T>,
    consumer: Consumer<ShadowFrame<T>>,
}

impl<const FRAME_SIZE: usize, T> ShadowBufferConsumer<FRAME_SIZE, T> {
    pub fn new(consumer: Consumer<ShadowFrame<T>>) -> Self {
        let buffer = ShadowBuffer::new();
        Self { buffer, consumer }
    }
    pub fn buffer(&self) -> &ShadowBuffer<FRAME_SIZE, T> {
        &self.buffer
    }

    pub fn buffer_mut(&mut self) -> &mut ShadowBuffer<FRAME_SIZE, T> {
        &mut self.buffer
    }

    pub fn receive(&mut self, max: Option<usize>) -> Result<usize, ShadowBufferError<T>> {
        let mut count_received = 0;

        loop {
            if let Some(max) = max
                && count_received >= max
            {
                break;
            }
            match self.consumer.pop() {
                Ok(shadow_frame) => {
                    self.buffer.push(shadow_frame)?;
                    count_received += 1;
                }
                Err(PopError::Empty) => break,
            }
        }
        Ok(count_received)
    }
}

#[derive(Error, Debug)]
pub enum ShadowBufferError<T> {
    #[error("Received Frame is older then last known frame")]
    ReceivedFrameOlderThenLastKnownFrame(String),
    #[error("Position of received Frame is not subsequent")]
    ReceivedFrameNotSubsequent(String),
    #[error("Producer failed pushing")]
    ProducerPush(#[from] rtrb::PushError<ShadowFrame<T>>),
}

pub fn shadow_buffer<const FRAME_SIZE: usize, T>(
    capacity: usize,
) -> (
    ShadowBufferProducer<FRAME_SIZE, T>,
    ShadowBufferConsumer<FRAME_SIZE, T>,
) {
    let (producer, consumer) = RingBuffer::new(capacity);
    let producer = ShadowBufferProducer::new(producer);
    let consumer = ShadowBufferConsumer::new(consumer);
    (producer, consumer)
}

#[cfg(test)]
mod tests {
    use crate::shadowbuffer::{ShadowBufferError, shadow_buffer};

    #[test]
    fn test_basics() {
        let (mut shadow_producer, mut shadow_consumer) = shadow_buffer::<1024, f32>(12);

        assert!(matches!(shadow_consumer.receive(Some(12)), Ok(0)));

        assert!(matches!(
            shadow_producer.push((0, vec![0.1; 1024])),
            Ok(1024)
        ));
        assert!(matches!(
            shadow_producer.push((1024, vec![0.3; 1024])),
            Ok(2048)
        ));
        assert!(matches!(
            shadow_producer.push((1024, vec![0.3; 1024])),
            Err(ShadowBufferError::ReceivedFrameOlderThenLastKnownFrame(_))
        ));

        assert!(matches!(
            shadow_producer.push((2048 + 1, vec![0.3; 1024])),
            Err(ShadowBufferError::ReceivedFrameNotSubsequent(_))
        ));

        assert!(matches!(shadow_consumer.receive(Some(12)), Ok(2)));
        assert!(matches!(shadow_consumer.buffer().get(0), Some(0.1)));
        assert!(matches!(shadow_consumer.buffer().get(1), Some(0.1)));
        assert!(matches!(shadow_consumer.buffer().get(700), Some(0.1)));
        assert!(matches!(shadow_consumer.buffer().get(1023), Some(0.1)));
        assert!(matches!(shadow_consumer.buffer().get(1024), Some(0.3)));
        assert!(matches!(shadow_consumer.buffer().get(1900), Some(0.3)));
        assert!(matches!(shadow_consumer.buffer().get(2047), Some(0.3)));
        assert!(matches!(shadow_consumer.buffer().get(2048), None));

        assert!(matches!(shadow_consumer.receive(Some(12)), Ok(0)));

        assert!(matches!(
            shadow_producer.push((2048, vec![0.1; 1024])),
            Ok(3072)
        ));

        assert!(matches!(shadow_consumer.receive(Some(12)), Ok(1)));
        assert!(matches!(shadow_consumer.receive(Some(12)), Ok(0)));

        assert!(matches!(shadow_consumer.buffer().get(0), Some(0.1)));
        assert!(matches!(shadow_consumer.buffer().get(1), Some(0.1)));
        assert!(matches!(shadow_consumer.buffer().get(700), Some(0.1)));
        assert!(matches!(shadow_consumer.buffer().get(1023), Some(0.1)));
        assert!(matches!(shadow_consumer.buffer().get(1024), Some(0.3)));
        assert!(matches!(shadow_consumer.buffer().get(1900), Some(0.3)));
        assert!(matches!(shadow_consumer.buffer().get(2047), Some(0.3)));
        assert!(matches!(shadow_consumer.buffer().get(2048), Some(0.1)));
        assert!(matches!(shadow_consumer.buffer().get(3071), Some(0.1)));
        assert!(matches!(shadow_consumer.buffer().get(3072), None));

        assert_eq!(
            shadow_consumer
                .buffer
                .iter()
                .take(10)
                .map(|x| x.to_owned())
                .collect::<Vec<f32>>(),
            vec![0.1; 10]
        );
    }
}
