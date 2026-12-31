use fframes::{AudioMixOptions, CombinedMediaProvider, EncoderOptions, MediaDirectory, MediaProvider, RenderOptions, StaticMediaProvider, cli};
use fframes_skia_renderer::{
    SkiaFFramesRenderer, SkiaPipelineConcurrencyPolicy, SkiaPipelineConfig,
    vulkan::SkiaVulkanCtx,
};
use veincast_video::{ VeincastMedia, VeincastVideo, HEIGHT, WIDTH };
use std::process::ExitCode;

fn main() -> ExitCode {
    let pictures = VeincastMedia::prepare().expect("media");
    // The embedded folder decodes audio to mono, so the sound loads at run time to stay stereo.
    let folder = MediaDirectory::read_folder(concat!(env!("CARGO_MANIFEST_DIR"), "/audio")).expect("audio folder");
    let sound = folder.process_media_source().expect("audio");
    let media = CombinedMediaProvider::from([&pictures as &dyn MediaProvider, &sound]);
    let video = VeincastVideo::new();
    let gpu = SkiaVulkanCtx::new(WIDTH, HEIGHT).expect("GPU context");

    cli::new(
        &video,
        RenderOptions {
            media: Some(&media),
            audio_mix: AudioMixOptions { master_gain_db: 2.4, ..Default::default() },
            video_encoder_options: EncoderOptions {
                preferred_encoder: Some("libx264"),
                codec_params: Some(&[("crf", "23"), ("preset", "medium"), ("aq-mode", "3")]),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .backend(
        SkiaFFramesRenderer::new_vulkan(
            &gpu,
            SkiaPipelineConfig {
                concurrency_policy: SkiaPipelineConcurrencyPolicy::MaxPerformance,
                ..Default::default()
            },
        )
        .expect("skia renderer"),
    )
    .preview(fframes_native_player::cli_preview)
    .run()
}
