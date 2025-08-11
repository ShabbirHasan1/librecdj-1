pub mod shadowbuffer;

use biquad::{Biquad, Coefficients, DirectForm2Transposed, Q_BUTTERWORTH_F32, ToHertz, Type};
use libplayer::resampler::{MonoResampler, Resampler};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct Waveform {
    pub sample_rate: usize,
    pub window_size: usize,
    pub bands: Arc<Vec<[f32; 3]>>,
}

// TODO: Proper resampling
pub fn calculate_waveform(
    resampler: &mut MonoResampler,
    tmp_buffer_resampler_in: &mut Vec<f32>,
    tmp_buffer_resampler_out: &mut Vec<f32>,
    stereo_audio_samples: Arc<Vec<Vec<f32>>>,
    sample_rate_in: usize,
    window_size: usize,
) -> Waveform {
    let len_samples = stereo_audio_samples[0].len();

    // Initialize 3band crossover
    //let mut crossover = Crossover::new(sample_rate);
    let mut crossover = BiquadCrossover::new(sample_rate_in as f32, 100.0, 4000.0);

    // Iterate over all stereo samples

    let sample_rate_out = 44_100.0;
    resampler
        .set_sample_rate(sample_rate_in as f64, sample_rate_out)
        .expect("Resampler: Failed setting sample rate");
    resampler
        .set_chunk_size(window_size)
        .expect("Resampler: Failed setting chunk size");

    // Reset buffers for resampler
    let resampler_buffer_sizes = resampler.frames_next();
    tmp_buffer_resampler_in.fill(0.0);
    tmp_buffer_resampler_out.fill(0.0);
    tmp_buffer_resampler_in.resize(resampler_buffer_sizes.0, 0.0);
    tmp_buffer_resampler_out.resize(resampler_buffer_sizes.1, 0.0);
    assert_eq!(resampler_buffer_sizes.1, window_size);

    let mut window_sums = Vec::with_capacity(
        (len_samples as f64 * resampler.resample_ratio() / window_size as f64) as usize,
    );
    let mut max_sum_window_lo: f32 = -70.0;
    let mut max_sum_window_mi: f32 = -70.0;
    let mut max_sum_window_hi: f32 = -70.0;
    let mut sample_pos = 0;
    while sample_pos < len_samples {
        // First fill tmp_buffer_resampler_in with mono samples
        for i in 0..window_size {
            let real_i = sample_pos + i;
            let (sample_l, sample_r) = if real_i >= len_samples {
                (0., 0.)
            } else {
                (
                    stereo_audio_samples[0][real_i],
                    stereo_audio_samples[1][real_i],
                )
            };
            tmp_buffer_resampler_in[i] = (sample_l + sample_r) / 2.;
        }
        sample_pos += window_size;

        // Resample into tmp_buffer_resampler_out
        resampler
            .process_into_buffer_mono(
                tmp_buffer_resampler_in.as_slice(),
                tmp_buffer_resampler_out.as_mut_slice(),
            )
            .expect("Resampling failed");

        let mut sum_window_lo = 0.0;
        let mut sum_window_mi = 0.0;
        let mut sum_window_hi = 0.0;

        for i in 0..window_size {
            let mono_sample = tmp_buffer_resampler_out[i];
            let [mono_lo, mono_mi, mono_hi] = crossover.run(mono_sample);
            // Calculate the square value of each band. Square = to the power of 2
            let (mono_lo_sqr, mono_mi_sqr, mono_hi_sqr) =
                (mono_lo.powf(2.0), mono_mi.powf(2.0), mono_hi.powf(2.0));

            // Add each band to the sum for this window
            sum_window_lo += mono_lo_sqr;
            sum_window_mi += mono_mi_sqr;
            sum_window_hi += mono_hi_sqr;
        }
        // Calculate the average of each band
        let sum_window_lo_average = sum_window_lo / window_size as f32;
        let sum_window_mi_average = sum_window_mi / window_size as f32;
        let sum_window_hi_average = sum_window_hi / window_size as f32;

        // Now take the square root for each band. Now we have a proper RMS value
        // for each band.
        let sum_window_lo_average_sqrt = sum_window_lo_average.sqrt();
        let sum_window_mi_average_sqrt = sum_window_mi_average.sqrt();
        let sum_window_hi_average_sqrt = sum_window_hi_average.sqrt();

        // Next we turn the RMS value for each band into dB
        let sum_window_lo_average_db = sum_window_lo_average_sqrt.log(10.0) * 20.0;
        let sum_window_mi_average_db = sum_window_mi_average_sqrt.log(10.0) * 20.0;
        let sum_window_hi_average_db = sum_window_hi_average_sqrt.log(10.0) * 20.0;

        // Check if we found a new max sum
        max_sum_window_lo = max_sum_window_lo.max(sum_window_lo_average_db);
        max_sum_window_mi = max_sum_window_mi.max(sum_window_mi_average_db);
        max_sum_window_hi = max_sum_window_hi.max(sum_window_hi_average_db);
        // Add the sums to our window_sums vector
        window_sums.push([
            sum_window_lo_average_db,
            sum_window_mi_average_db,
            sum_window_hi_average_db,
        ]);
    }

    // We want to gain stage all bands
    let gain_hi = if max_sum_window_hi > -140.0 { 8.0 } else { 0.0 };
    window_sums.iter_mut().for_each(|[_lo, _mi, hi]| {
        // *lo += gain_lo;
        // *mi += gain_mi;
        *hi += gain_hi;
    });

    Waveform {
        sample_rate: sample_rate_out as usize,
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
