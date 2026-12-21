use base64::{Engine, engine::general_purpose::STANDARD};
use cpal::{
    Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    io::Cursor,
    sync::{Arc, Mutex},
};

const RATE: u32 = 16_000;
const MAX: usize = RATE as usize * Recording::LIMIT_SECONDS;
#[derive(Default)]
struct Capture {
    samples: Vec<i16>,
    fault: Option<String>,
}
pub struct Recording {
    stream: Stream,
    data: Arc<Mutex<Capture>>,
}

impl Recording {
    pub const LIMIT_SECONDS: usize = 10 * 60;
    pub fn start() -> Result<Self, String> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or("没有找到麦克风")?;
        let format = device.default_input_config().map_err(|e| e.to_string())?;
        let config = format.config();
        let data = Arc::new(Mutex::new(Capture::default()));
        let stream = match format.sample_format() {
            SampleFormat::F32 => stream::<f32>(&device, &config, data.clone()),
            SampleFormat::I16 => stream::<i16>(&device, &config, data.clone()),
            SampleFormat::U16 => stream::<u16>(&device, &config, data.clone()),
            SampleFormat::I32 => stream::<i32>(&device, &config, data.clone()),
            _ => return Err("麦克风采样格式暂不支持".into()),
        }
        .map_err(|e| format!("无法打开麦克风，请检查系统录音权限。{e}"))?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self { stream, data })
    }
    pub fn seconds(&self) -> usize {
        self.data
            .lock()
            .map(|data| data.samples.len() / RATE as usize)
            .unwrap_or(0)
    }
    pub fn finish(self) -> Result<String, String> {
        drop(self.stream);
        let data = self.data.lock().map_err(|_| "无法读取录音")?;
        if let Some(e) = &data.fault {
            return Err(e.to_string());
        }
        if data.samples.is_empty() {
            return Err("没有录到声音，请检查麦克风权限".into());
        }
        encode_wav(&data.samples)
    }
}

fn encode_wav(samples: &[i16]) -> Result<String, String> {
    let mut buf = Cursor::new(Vec::new());
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::new(&mut buf, spec).map_err(|e| e.to_string())?;
    for &s in samples {
        writer.write_sample(s).map_err(|e| e.to_string())?;
    }
    writer.finalize().map_err(|e| e.to_string())?;
    Ok(STANDARD.encode(buf.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recording_payload_round_trips_as_mono_pcm() {
        let samples = [0, 1200, -1550, i16::MAX, i16::MIN];
        let encoded = encode_wav(&samples).unwrap();
        let mut wave =
            hound::WavReader::new(Cursor::new(STANDARD.decode(encoded).unwrap())).unwrap();
        assert_eq!(wave.spec().channels, 1);
        assert_eq!(wave.spec().sample_rate, 16000);
        assert_eq!(
            wave.samples::<i16>()
                .collect::<Result<Vec<_>, _>>()
                .unwrap(),
            samples
        );
    }
}

fn stream<T: SizedSample + Sample>(
    device: &Device,
    cfg: &StreamConfig,
    data: Arc<Mutex<Capture>>,
) -> Result<Stream, cpal::BuildStreamError>
where
    f32: FromSample<T>,
{
    let channels = usize::from(cfg.channels);
    let rate = cfg.sample_rate.0;
    let fault = data.clone();
    let mut phase = 0u64;
    device.build_input_stream(
        cfg,
        move |frames: &[T], _| {
            let Ok(mut buffer) = data.lock() else { return };
            if buffer.samples.len() >= MAX {
                return;
            }
            for frame in frames.chunks_exact(channels) {
                let mean =
                    frame.iter().map(|&s| s.to_sample::<f32>()).sum::<f32>() / channels as f32;
                phase += u64::from(RATE);
                while phase >= u64::from(rate) {
                    phase -= u64::from(rate);
                    if buffer.samples.len() >= MAX {
                        return;
                    }
                    buffer.samples.push((mean.clamp(-1., 1.) * 32767.) as i16);
                }
            }
        },
        move |error| {
            if let Ok(mut s) = fault.lock() {
                s.fault = Some(error.to_string());
            }
        },
        None,
    )
}

pub struct Playback {
    _output: rodio::OutputStream,
    _sink: rodio::Sink,
}

impl Playback {
    pub fn start(encoded: &str, start: f64, seconds: f64) -> Result<Self, String> {
        use rodio::Source;
        use std::time::Duration;
        let frames = STANDARD.decode(encoded).map_err(|e| e.to_string())?;
        let source = rodio::Decoder::new(Cursor::new(frames)).map_err(|e| e.to_string())?;
        let (output, handle) = rodio::OutputStream::try_default().map_err(|e| e.to_string())?;
        let sink = rodio::Sink::try_new(&handle).map_err(|e| e.to_string())?;
        sink.append(
            source
                .skip_duration(Duration::from_secs_f64(start.clamp(0., 86400.)))
                .take_duration(Duration::from_secs_f64(seconds.clamp(0.5, 86400.))),
        );
        Ok(Self {
            _output: output,
            _sink: sink,
        })
    }
}
