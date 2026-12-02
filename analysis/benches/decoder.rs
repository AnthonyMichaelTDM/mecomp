//! Benchmarks to compare different:
//! 1. Downmixing techniques
//! 2. Resampling techniques
//! 3. Parallelism as a percent of available CPU cores

use criterion::{Criterion, criterion_group, criterion_main};
use mecomp_analysis::{
    SAMPLE_RATE,
    decoder::{Decoder as DecoderTrait, MecompDecoder as Decoder, SymphoniaSource},
};
use rubato::{FastFixedIn, FftFixedIn, PolynomialDegree, Resampler};
use std::{fs::File, hint::black_box, num::NonZeroUsize, path::Path};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};

fn bench_different_resampling_techniques(c: &mut Criterion) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join("s32_stereo_44_1_kHz.flac")
        .canonicalize()
        .unwrap();
    let mss = MediaSourceStream::new(
        Box::new(File::open(&path).unwrap()),
        MediaSourceStreamOptions::default(),
    );
    let source = SymphoniaSource::new(mss).unwrap();
    let sample_rate = source.sample_rate();
    assert!(sample_rate == 44100);
    let samples: Vec<f32> = source.collect();

    let resample_ratio = f64::from(SAMPLE_RATE) / f64::from(sample_rate);

    let mut group = c.benchmark_group("mecomp-analysis: resampling");

    group.bench_function("one-shot FastFixedIn", |b| {
        b.iter(|| {
            let mut resampler = FastFixedIn::new(
                resample_ratio,
                1.0,
                PolynomialDegree::Cubic,
                samples.len(),
                1,
            )
            .unwrap();
            black_box(resampler.process(&[&samples], None).unwrap());
        });
    });

    group.bench_function("chunked FastFixedIn", |b| {
        const CHUNK_SIZE: usize = 4096;

        b.iter(|| {
            let mut resampler =
                FastFixedIn::new(resample_ratio, 1.0, PolynomialDegree::Cubic, CHUNK_SIZE, 1)
                    .unwrap();

            let resample_ratio = f64::from(SAMPLE_RATE) / f64::from(sample_rate);
            let mut resampled_frames = Vec::with_capacity(
                (samples.len() as f64 * resample_ratio) as usize + SAMPLE_RATE as usize, // add an extra second as a buffer
            );
            let delay = resampler.output_delay();

            let new_length = samples.len() * SAMPLE_RATE as usize / sample_rate as usize;
            let mut output_buffer = resampler.output_buffer_allocate(true);

            // chunks of frames, each being CHUNKSIZE long.
            let sample_chunks = samples.chunks_exact(CHUNK_SIZE);
            let remainder = sample_chunks.remainder();

            for chunk in sample_chunks {
                let (_, output_written) = resampler
                    .process_into_buffer(&[chunk], output_buffer.as_mut_slice(), None)
                    .unwrap();
                resampled_frames.extend_from_slice(&output_buffer[0][..output_written]);
            }

            // process the remainder
            if !remainder.is_empty() {
                let (_, output_written) = resampler
                    .process_partial_into_buffer(
                        Some(&[remainder]),
                        output_buffer.as_mut_slice(),
                        None,
                    )
                    .unwrap();
                resampled_frames.extend_from_slice(&output_buffer[0][..output_written]);
            }

            // flush final samples from resampler
            if resampled_frames.len() < new_length + delay {
                let (_, output_written) = resampler
                    .process_partial_into_buffer(
                        Option::<&[&[f32]]>::None,
                        output_buffer.as_mut_slice(),
                        None,
                    )
                    .unwrap();
                resampled_frames.extend_from_slice(&output_buffer[0][..output_written]);
            }

            black_box(resampled_frames[delay..new_length + delay].to_vec());
        });
    });

    group.bench_function("chunked FftFixedIn", |b| {
        const CHUNK_SIZE: usize = 4096;

        b.iter(|| {
            let mut resampler =
                FftFixedIn::new(sample_rate as usize, SAMPLE_RATE as usize, CHUNK_SIZE, 4, 1)
                    .unwrap();

            let resample_ratio = f64::from(SAMPLE_RATE) / f64::from(sample_rate);
            let mut resampled_frames = Vec::with_capacity(
                (samples.len() as f64 * resample_ratio) as usize + SAMPLE_RATE as usize, // add an extra second as a buffer
            );
            let delay = resampler.output_delay();

            let new_length = samples.len() * SAMPLE_RATE as usize / sample_rate as usize;
            let mut output_buffer = resampler.output_buffer_allocate(true);

            // chunks of frames, each being CHUNKSIZE long.
            let sample_chunks = samples.chunks_exact(CHUNK_SIZE);
            let remainder = sample_chunks.remainder();

            for chunk in sample_chunks {
                let (_, output_written) = resampler
                    .process_into_buffer(&[chunk], output_buffer.as_mut_slice(), None)
                    .unwrap();
                resampled_frames.extend_from_slice(&output_buffer[0][..output_written]);
            }

            // process the remainder
            if !remainder.is_empty() {
                let (_, output_written) = resampler
                    .process_partial_into_buffer(
                        Some(&[remainder]),
                        output_buffer.as_mut_slice(),
                        None,
                    )
                    .unwrap();
                resampled_frames.extend_from_slice(&output_buffer[0][..output_written]);
            }

            // flush final samples from resampler
            if resampled_frames.len() < new_length + delay {
                let (_, output_written) = resampler
                    .process_partial_into_buffer(
                        Option::<&[&[f32]]>::None,
                        output_buffer.as_mut_slice(),
                        None,
                    )
                    .unwrap();
                resampled_frames.extend_from_slice(&output_buffer[0][..output_written]);
            }

            black_box(resampled_frames[delay..new_length + delay].to_vec());
        });
    });
}

fn bench_mecomp_decoder_analyze_path(c: &mut Criterion) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../assets/music.mp3")
        .canonicalize()
        .unwrap();

    c.bench_function(
        "mecomp-analysis: decoder.rs: MecompDecoder::analyze_path",
        |b| {
            b.iter_with_setup(
                || Decoder::new().unwrap(),
                |decoder| decoder.analyze_path(black_box(&path)).unwrap(),
            );
        },
    );
}

fn bench_mecomp_decoder_analyze_paths(c: &mut Criterion) {
    // get the paths to every music file in the "data" directory
    let mut paths = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .read_dir()
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| {
            p.is_file()
                && (p.extension().unwrap() == "wav"
                    || p.extension().unwrap() == "flac"
                    || p.extension().unwrap() == "mp3")
        })
        .collect::<Vec<_>>();

    // quadruple the number of paths to analyze
    paths.extend(paths.clone());
    paths.extend(paths.clone());

    let mut group = c.benchmark_group("mecomp-analysis: decoder.rs: MecompDecoder::analyze_paths");

    group.bench_function("current default", |b| {
        b.iter_with_setup(
            || {
                let decoder = Decoder::new().unwrap();
                let (tx, rx) = std::sync::mpsc::channel();
                (decoder, tx, rx)
            },
            |(decoder, tx, rx)| {
                decoder.analyze_paths(black_box(&paths), tx).unwrap();

                for _ in rx {}
            },
        );
    });

    let cores = std::thread::available_parallelism().map_or(1usize, NonZeroUsize::get);
    let half = NonZeroUsize::new(cores / 2).unwrap();
    let quarter = NonZeroUsize::new(cores / 4).unwrap();
    let full = NonZeroUsize::new(cores).unwrap();

    group.bench_function("full parallelism", |b| {
        b.iter_with_setup(
            || {
                let decoder = Decoder::new().unwrap();
                let (tx, rx) = std::sync::mpsc::channel();
                (decoder, tx, rx)
            },
            |(decoder, tx, rx)| {
                decoder
                    .analyze_paths_with_cores(black_box(&paths), full, tx)
                    .unwrap();

                // drain the channel
                for _ in rx {}
            },
        );
    });

    group.bench_function("half parallelism", |b| {
        b.iter_with_setup(
            || {
                let decoder = Decoder::new().unwrap();
                let (tx, rx) = std::sync::mpsc::channel();
                (decoder, tx, rx)
            },
            |(decoder, tx, rx)| {
                decoder
                    .analyze_paths_with_cores(black_box(&paths), half, tx)
                    .unwrap();
                for _ in rx {}
            },
        );
    });

    group.bench_function("quarter parallelism", |b| {
        b.iter_with_setup(
            || {
                let decoder = Decoder::new().unwrap();
                let (tx, rx) = std::sync::mpsc::channel();
                (decoder, tx, rx)
            },
            |(decoder, tx, rx)| {
                decoder
                    .analyze_paths_with_cores(black_box(&paths), quarter, tx)
                    .unwrap();
                for _ in rx {}
            },
        );
    });

    group.finish();
}

criterion_group!(decoder_stages, bench_different_resampling_techniques,);
criterion_group!(
    name = benches;
    config = Criterion::default().measurement_time(std::time::Duration::from_secs(20));
    targets = bench_mecomp_decoder_analyze_path,
);
criterion_group!(
    name = analyze_paths;
    config = Criterion::default().measurement_time(std::time::Duration::from_secs(20)).sample_size(30);
    targets = bench_mecomp_decoder_analyze_paths
);
criterion_main!(decoder_stages, benches, analyze_paths);
