use crate::shared::audio::dsp::TpdfDither;
use crate::shared::audio::dsp::quantize;
use crate::shared::audio::{AudioSpec, SampleFormat};
use crate::shared::wav::WavWriter;

pub(super) fn write_output_f32_interleaved(
    writer: &mut WavWriter,
    out_spec: AudioSpec,
    tmp_pcm16: &mut Vec<i16>,
    dither: &mut Option<TpdfDither>,
    samples: &[f32],
) -> Result<(), String> {
    match out_spec.sample_format {
        SampleFormat::Float32 => writer
            .write_f32_interleaved(samples)
            .map_err(|e| format!("wav write failed: {e:?}")),
        SampleFormat::Pcm16 => {
            tmp_pcm16.clear();
            tmp_pcm16.reserve(samples.len());
            // The capture keeps its own level: nothing shapes it below full
            // scale, and the dither goes in last, before the rounding.
            for &v in samples {
                let v = if let Some(d) = dither.as_mut() {
                    v + d.next_tpdf_1_lsb()
                } else {
                    v
                };
                tmp_pcm16.push(quantize::f32_to_pcm16(v));
            }
            writer
                .write_pcm16_interleaved(tmp_pcm16)
                .map_err(|e| format!("wav write failed: {e:?}"))
        }
    }
}
