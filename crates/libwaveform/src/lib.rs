use biquad::{Biquad, Coefficients, DirectForm2Transposed, Q_BUTTERWORTH_F32, ToHertz, Type};
use std::{ops::Range, sync::Arc};

#[derive(Debug, Clone)]
pub struct Waveform {
    pub sample_rate: usize,
    pub window_size: usize,
    pub bands: Arc<Vec<[f32; 3]>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockConfig {
    pub length_seconds: f32,
}

impl std::hash::Hash for BlockConfig {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.length_seconds.to_bits().hash(state);
    }
}

impl BlockConfig {
    pub fn length_samples(&self, sample_rate: usize) -> usize {
        (self.length_seconds * sample_rate as f32) as usize
    }
}

impl Waveform {
    pub fn count_samples(&self) -> usize {
        self.bands.len()
    }

    pub fn count_beats(&self, initial_bpm: f32) -> f32 {
        self.duration_seconds() / 60. * initial_bpm
    }

    pub fn duration_seconds(&self) -> f32 {
        self.count_samples() as f32 / self.sample_rate as f32
    }

    pub fn block_count(&self, config: &BlockConfig) -> usize {
        self.count_samples() / config.length_samples(self.sample_rate)
    }

    pub fn block_index_range(&self, config: &BlockConfig, block_index: usize) -> Range<i32> {
        let block_length_samples = config.length_samples(self.sample_rate);
        let start_pos_samples = (block_index * block_length_samples) as i32;
        let end_pos_samples =
            ((block_index + 1) * block_length_samples).min(self.count_samples()) as i32;
        start_pos_samples..end_pos_samples
    }

    // Averaged rms with window size of 1024 samples
    pub fn block_bands_rms(&self, config: &BlockConfig, block_index: usize) -> [f32; 3] {
        let mut low_sum: f32 = 0.;
        let mut mid_sum: f32 = 0.;
        let mut high_sum: f32 = 0.;

        let block_index_range = self.block_index_range(config, block_index);
        let block_count = block_index_range.clone().count() as f32;

        let mut low_window_sum = 0.;
        let mut mid_window_sum = 0.;
        let mut high_window_sum = 0.;
        let mut window_i = 0;
        const WINDOW_SIZE: usize = 1024;
        const WINDOW_SIZE_F32: f32 = WINDOW_SIZE as f32;
        for i in block_index_range.clone() {
            if i < 0 {
                // noop
            } else {
                let i = i as usize;
                low_window_sum += self.bands[i][0].powf(2.0);
                mid_window_sum += self.bands[i][1].powf(2.0);
                high_window_sum += self.bands[i][2].powf(2.0);
            }
            if window_i == 1024 {
                low_sum += (low_window_sum / WINDOW_SIZE_F32).sqrt().log(10.0) * 20.;
                mid_sum += (mid_window_sum / WINDOW_SIZE_F32).sqrt().log(10.0) * 20.;
                high_sum += (high_window_sum / WINDOW_SIZE_F32).sqrt().log(10.0) * 20.;
                window_i = 0;
                low_window_sum = 0.;
                mid_window_sum = 0.;
                high_window_sum = 0.;
            } else {
                window_i += 1;
            }
        }
        let count_windows = block_count / WINDOW_SIZE as f32;
        low_sum = low_sum / count_windows;
        mid_sum = mid_sum / count_windows;
        high_sum = high_sum / count_windows;
        [low_sum, mid_sum, high_sum]
    }
}

// TODO: Proper resampling
pub fn calculate_waveform(
    stereo_audio_samples: Arc<Vec<Vec<f32>>>,
    sample_rate: usize,
    window_size: usize,
) -> Waveform {
    let len_samples = stereo_audio_samples[0].len();

    // Initialize 3band crossover
    //let mut crossover = Crossover::new(sample_rate);
    let mut crossover = BiquadCrossover::new(sample_rate as f32, 100.0, 4000.0);

    let mut sum_window_lo = 0.0;
    let mut sum_window_mi = 0.0;
    let mut sum_window_hi = 0.0;

    let mut c_sum_window = 0;

    let mut max_sum_window_lo: f32 = -70.0;
    let mut max_sum_window_mi: f32 = -70.0;
    let mut max_sum_window_hi: f32 = -70.0;

    let window_size = 1;

    let mut window_sums = Vec::with_capacity(len_samples);
    // Iterate over all stereo samples

    for i in 0..stereo_audio_samples[0].len() {
        // Turn stereo signal into mono signal
        let (sample_l, sample_r) = (stereo_audio_samples[0][i], stereo_audio_samples[1][i]);
        let mono_sample = (sample_l + sample_r) / 2.0;

        // Split mono signal into the low/mid/high bands with the crossover
        let [mono_lo, mono_mi, mono_hi] = crossover.run(mono_sample);

        window_sums.push([mono_lo, mono_mi, mono_hi]);

        // // Calculate the square value of each band. Square = to the power of 2
        // let (mono_lo_sqr, mono_mi_sqr, mono_hi_sqr) =
        //     (mono_lo.powf(2.0), mono_mi.powf(2.0), mono_hi.powf(2.0));

        // // Add each band to the sum for this window
        // sum_window_lo += mono_lo_sqr;
        // sum_window_mi += mono_mi_sqr;
        // sum_window_hi += mono_hi_sqr;

        // c_sum_window += 1;
        // // Check if we reached the maximum samples we want to average per window
        // if c_sum_window == window_size {
        //     // Calculate the average of each band
        //     let sum_window_lo_average = sum_window_lo / window_size as f32;
        //     let sum_window_mi_average = sum_window_mi / window_size as f32;
        //     let sum_window_hi_average = sum_window_hi / window_size as f32;

        //     // Now take the square root for each band. Now we have a proper RMS value
        //     // for each band.
        //     let sum_window_lo_average_sqrt = sum_window_lo_average.sqrt();
        //     let sum_window_mi_average_sqrt = sum_window_mi_average.sqrt();
        //     let sum_window_hi_average_sqrt = sum_window_hi_average.sqrt();

        //     // Next we turn the RMS value for each band into dB
        //     let sum_window_lo_average_db = sum_window_lo_average_sqrt.log(10.0) * 20.0;
        //     let sum_window_mi_average_db = sum_window_mi_average_sqrt.log(10.0) * 20.0;
        //     let sum_window_hi_average_db = sum_window_hi_average_sqrt.log(10.0) * 20.0;

        //     // Check if we found a new max sum
        //     max_sum_window_lo = max_sum_window_lo.max(sum_window_lo_average_db);
        //     max_sum_window_mi = max_sum_window_mi.max(sum_window_mi_average_db);
        //     max_sum_window_hi = max_sum_window_hi.max(sum_window_hi_average_db);

        //     // Add the sums to our window_sums vector
        //     window_sums.push([
        //         sum_window_lo_average_db,
        //         sum_window_mi_average_db,
        //         sum_window_hi_average_db,
        //     ]);

        //     // Reset our state variables
        //     c_sum_window = 0;
        //     sum_window_lo = 0.0;
        //     sum_window_mi = 0.0;
        //     sum_window_hi = 0.0;
        // }
    }

    // // We want to gain stage all bands
    // let gain_lo = if max_sum_window_lo > -70.0 { -6.0 } else { 0.0 };
    // let gain_mi = if max_sum_window_mi > -140.0 {
    //     15.0 - max_sum_window_mi
    // } else {
    //     0.0
    // };
    // let gain_hi = if max_sum_window_hi > -140.0 { 8.0 } else { 0.0 };
    // let gain_mi = if max_sum_window_mi > -140.0 { 3.0 } else { 0.0 };
    // window_sums.iter_mut().for_each(|[lo, mi, hi]| {
    //     // *lo += gain_lo;
    //     // *mi += gain_mi;
    //     *hi += gain_hi;
    // });

    Waveform {
        sample_rate,
        window_size,
        bands: Arc::new(window_sums),
    }
}
struct BiquadCrossover {
    biquad_f0_lp: DirectForm2Transposed<f32>,
    biquad_f0_hp: DirectForm2Transposed<f32>,
    biquad_f1_lp: DirectForm2Transposed<f32>,
    biquad_f1_hp: DirectForm2Transposed<f32>,
}

impl BiquadCrossover {
    fn new(sample_rate: f32, f0: f32, f1: f32) -> Self {
        let coeffs_f0_lp = Coefficients::<f32>::from_params(
            Type::LowPass,
            sample_rate.hz(),
            f0.hz(),
            Q_BUTTERWORTH_F32,
        )
        .unwrap();
        let coeffs_f0_hp = Coefficients::<f32>::from_params(
            Type::HighPass,
            sample_rate.hz(),
            f0.hz(),
            Q_BUTTERWORTH_F32,
        )
        .unwrap();
        let coeffs_f1_lp = Coefficients::<f32>::from_params(
            Type::LowPass,
            sample_rate.hz(),
            f1.hz(),
            Q_BUTTERWORTH_F32,
        )
        .unwrap();
        let coeffs_f1_hp = Coefficients::<f32>::from_params(
            Type::HighPass,
            sample_rate.hz(),
            f1.hz(),
            Q_BUTTERWORTH_F32,
        )
        .unwrap();

        let biquad_f0_lp = DirectForm2Transposed::<f32>::new(coeffs_f0_lp);
        let biquad_f0_hp = DirectForm2Transposed::<f32>::new(coeffs_f0_hp);
        let biquad_f1_lp = DirectForm2Transposed::<f32>::new(coeffs_f1_lp);
        let biquad_f1_hp = DirectForm2Transposed::<f32>::new(coeffs_f1_hp);

        Self {
            biquad_f0_lp,
            biquad_f0_hp,
            biquad_f1_lp,
            biquad_f1_hp,
        }
    }
    fn run(&mut self, sample: f32) -> [f32; 3] {
        let lo = self.biquad_f0_lp.run(sample);
        let mi_and_hi = self.biquad_f0_hp.run(sample);
        let mi = self.biquad_f1_lp.run(mi_and_hi);
        let hi = self.biquad_f1_hp.run(mi_and_hi);

        [lo, mi, hi]
    }
}
