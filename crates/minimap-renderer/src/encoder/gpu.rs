//! GPU video encoder via gpu-video (Vulkan Video).
//!
//! Supports H.264 and H.265 encode. AV1 GPU encode is not yet shipped upstream
//! (see https://docs.rs/gpu-video — compatibility matrix shows AV1 as planned).

use std::num::NonZeroU32;
use std::sync::mpsc;

use gpu_video::BytesEncoderH264;
use gpu_video::BytesEncoderH265;
use gpu_video::EncodedOutputChunk;
use gpu_video::InputFrame;
use gpu_video::RawFrameRef;
use gpu_video::VideoDevice;
use gpu_video::VideoInstance;
use gpu_video::parameters::EncoderParametersH264;
use gpu_video::parameters::EncoderParametersH265;
use gpu_video::parameters::RateControl;
use gpu_video::parameters::Rational;
use gpu_video::parameters::VideoAdapterDescriptor;
use gpu_video::parameters::VideoDeviceDescriptor;
use gpu_video::parameters::VideoInstanceDescriptor;
use gpu_video::parameters::VideoParameters;
use rootcause::prelude::*;
use yuvutils_rs::BufferStoreMut;
use yuvutils_rs::YuvBiPlanarImageMut;
use yuvutils_rs::YuvConversionMode;
use yuvutils_rs::YuvRange;
use yuvutils_rs::YuvStandardMatrix;

use crate::codec::VideoCodec;
use crate::encoder::CodecSupport;
use crate::encoder::EncoderConfig;
use crate::encoder::EncoderStatus;
use crate::error::VideoError;
use crate::timing::FPS;

enum CodecEncoder {
    H264(BytesEncoderH264),
    H265(BytesEncoderH265),
}

pub struct GpuEncoder {
    inner: CodecEncoder,
    /// What the encoder has finished, sent from the thread it calls back on.
    chunks: mpsc::Receiver<EncodedOutputChunk<Vec<u8>>>,
    nv12_buf: Vec<u8>,
    frame_count: u64,
}

fn open_device() -> Result<(VideoInstance, VideoDevice, String), VulkanInitError> {
    let instance = VideoInstance::new(&VideoInstanceDescriptor::default())
        .map_err(|e| VulkanInitError::Instance(format!("{e:?}")))?;
    let adapter = instance
        .create_adapter(&VideoAdapterDescriptor { supports_encoding: true, ..Default::default() })
        .map_err(|e| VulkanInitError::Adapter(format!("{e:?}")))?;
    if !adapter.supports_encoding() {
        return Err(VulkanInitError::NoEncodeSupport(adapter.info().name.clone()));
    }
    let name = adapter.info().name.clone();
    let device = adapter
        .create_device(&VideoDeviceDescriptor::default())
        .map_err(|e| VulkanInitError::Device(format!("{e:?}")))?;
    Ok((instance, device, name))
}

#[derive(Debug)]
enum VulkanInitError {
    Instance(String),
    Adapter(String),
    Device(String),
    NoEncodeSupport(String),
}

impl std::fmt::Display for VulkanInitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Instance(e) => write!(f, "Vulkan init failed: {e}"),
            Self::Adapter(e) => write!(f, "no Vulkan adapter: {e}"),
            Self::Device(e) => write!(f, "Vulkan device creation failed: {e}"),
            Self::NoEncodeSupport(name) => write!(f, "adapter '{name}' lacks encode support"),
        }
    }
}

impl std::error::Error for VulkanInitError {}

/// Populate `status.gpu_*` fields by trying each codec encoder against this host's Vulkan device.
pub fn probe_status(status: &mut EncoderStatus) {
    let (_instance, device, name) = match open_device() {
        Ok(v) => v,
        Err(e) => {
            status.gpu_error = Some(e.to_string());
            for codec in VideoCodec::ALL {
                status.gpu_codecs.insert(codec, CodecSupport::Unsupported("Vulkan device unavailable".into()));
            }
            return;
        }
    };
    status.gpu_adapter_name = Some(name);

    let probe_config = EncoderConfig::default();
    status.gpu_codecs.insert(
        VideoCodec::H264,
        match device.encoder_output_parameters_h264_high_quality(rate_control_for_h264(probe_config)) {
            Ok(_) => CodecSupport::Supported,
            Err(e) => CodecSupport::Unsupported(format!("{e:?}")),
        },
    );
    status.gpu_codecs.insert(
        VideoCodec::H265,
        match device.encoder_output_parameters_h265_high_quality(rate_control_for_h265(probe_config)) {
            Ok(_) => CodecSupport::Supported,
            Err(e) => CodecSupport::Unsupported(format!("{e:?}")),
        },
    );
    status
        .gpu_codecs
        .insert(VideoCodec::Av1, CodecSupport::Unsupported("gpu-video does not yet support AV1 encode".into()));
}

fn rate_control_for_h264(config: EncoderConfig) -> RateControl {
    let target = config.h264_bitrate_bps();
    let max = config.max_bitrate_for(target);
    RateControl::VariableBitrate {
        average_bitrate: target as u64,
        max_bitrate: max as u64,
        virtual_buffer_size: std::time::Duration::from_secs(2),
    }
}

fn rate_control_for_h265(config: EncoderConfig) -> RateControl {
    let target = config.h265_bitrate_bps();
    let max = config.max_bitrate_for(target);
    RateControl::VariableBitrate {
        average_bitrate: target as u64,
        max_bitrate: max as u64,
        virtual_buffer_size: std::time::Duration::from_secs(2),
    }
}

impl GpuEncoder {
    pub fn new(
        width: u32,
        height: u32,
        codec: VideoCodec,
        config: EncoderConfig,
    ) -> rootcause::Result<Self, VideoError> {
        let (_instance, device, _name) = open_device().context(VideoError::EncoderInit)?;

        let input_parameters = VideoParameters {
            width: NonZeroU32::new(width).expect("non-zero width"),
            height: NonZeroU32::new(height).expect("non-zero height"),
            target_framerate: Rational::from(FPS as u32),
        };

        let (sender, chunks) = mpsc::channel();
        // Fails only once this encoder is gone, and then nothing wants the chunk.
        let keep = move |chunk| drop(sender.send(chunk));

        let inner = match codec {
            VideoCodec::H264 => {
                let output_parameters = device
                    .encoder_output_parameters_h264_high_quality(rate_control_for_h264(config))
                    .context(VideoError::EncoderInit)
                    .attach("resolving H.264 encoder output parameters")?;
                let encoder = device
                    .create_bytes_encoder_h264(
                        EncoderParametersH264 { input_parameters, output_parameters, max_in_flight_submissions: None },
                        keep,
                    )
                    .context(VideoError::EncoderInit)
                    .attach("creating H.264 encoder")?;
                CodecEncoder::H264(encoder)
            }
            VideoCodec::H265 => {
                let output_parameters = device
                    .encoder_output_parameters_h265_high_quality(rate_control_for_h265(config))
                    .context(VideoError::EncoderInit)
                    .attach("resolving H.265 encoder output parameters")?;
                let encoder = device
                    .create_bytes_encoder_h265(
                        EncoderParametersH265 { input_parameters, output_parameters, max_in_flight_submissions: None },
                        keep,
                    )
                    .context(VideoError::EncoderInit)
                    .attach("creating H.265 encoder")?;
                CodecEncoder::H265(encoder)
            }
            VideoCodec::Av1 => {
                return Err(report!(VideoError::UnsupportedCodec {
                    codec: "av1",
                    backend: "gpu",
                    reason: "gpu-video does not yet support AV1 encode".into(),
                }));
            }
        };

        let nv12_size = (width as usize) * (height as usize) * 3 / 2;
        Ok(Self { inner, chunks, nv12_buf: vec![0u8; nv12_size], frame_count: 0 })
    }

    pub fn encode_frame(&mut self, rgb: &[u8], width: u32, height: u32) -> rootcause::Result<Vec<u8>, VideoError> {
        let y_len = (width * height) as usize;
        let uv_len = (width * height / 2) as usize;

        {
            let (y_plane, uv_plane) = self.nv12_buf[..y_len + uv_len].split_at_mut(y_len);
            let mut nv12_image = YuvBiPlanarImageMut {
                y_plane: BufferStoreMut::Borrowed(y_plane),
                y_stride: width,
                uv_plane: BufferStoreMut::Borrowed(uv_plane),
                uv_stride: width,
                width,
                height,
            };
            yuvutils_rs::rgb_to_yuv_nv12(
                &mut nv12_image,
                rgb,
                width * 3,
                YuvRange::Full,
                YuvStandardMatrix::Bt709,
                YuvConversionMode::Balanced,
            )
            .context(VideoError::EncodeFailed)
            .attach("RGB->NV12 conversion")?;
        }

        let force_keyframe = self.frame_count == 0;
        let frame =
            InputFrame { data: RawFrameRef { frame: &self.nv12_buf, width, height }, pts: Some(self.frame_count) };

        // Flushed after every frame: a sample's time is the index of the frame it was returned for.
        match &mut self.inner {
            CodecEncoder::H264(enc) => enc
                .encode(&frame, force_keyframe)
                .and_then(|()| enc.flush())
                .context(VideoError::EncodeFailed)
                .attach("H.264 encode")?,
            CodecEncoder::H265(enc) => enc
                .encode(&frame, force_keyframe)
                .and_then(|()| enc.flush())
                .context(VideoError::EncodeFailed)
                .attach("H.265 encode")?,
        }

        // The encoder reports a chunk it could not read back by never sending it.
        let chunk = self
            .chunks
            .try_recv()
            .context(VideoError::EncodeFailed)
            .attach("the GPU returned no data for the frame")?;

        self.frame_count += 1;
        Ok(chunk.data)
    }
}
